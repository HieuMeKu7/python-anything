//! C# record, build, diff and bench. The native driver uses P/Invoke to diff a Rust port.
//! Worker recording and replay use separate assemblies and explicit roles; only the
//! staged scalar wrapper is linked into worker replay.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::bridge::{Kind, Manifest};
use crate::codegen_csharp::Role;
use crate::harness::{BenchRow, CASES, DiffOutcome};
use crate::walk::Canonical;

const WORK_DIR: &str = ".python-anything";

fn quiet(cmd: &mut Command) -> &mut Command {
    cmd.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
}

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let _scratch = crate::harness::scratch_cwd(cmd)?;
    let output = quiet(cmd)
        .output()
        .with_context(|| format!("running {what} (is `dotnet` on PATH?)"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let tail: Vec<&str> = stderr
            .lines()
            .chain(stdout.lines())
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(30)
            .collect();
        bail!(
            "{what} failed ({}):\n{}",
            output.status,
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        );
    }
    Ok(())
}

/// `net<major>.0` of the installed SDK.
fn framework() -> Result<String> {
    static FRAMEWORK: OnceLock<Option<String>> = OnceLock::new();
    FRAMEWORK
        .get_or_init(|| {
            let out = quiet(&mut Command::new("dotnet"))
                .arg("--version")
                .output()
                .ok()?;
            let version = String::from_utf8_lossy(&out.stdout);
            let major = version.trim().split('.').next()?.parse::<u32>().ok()?;
            Some(format!("net{major}.0"))
        })
        .clone()
        .context("`dotnet --version` did not answer: the .NET SDK is needed to record and diff C#")
}

/// The non-test sources of the projects holding the unit's exports, and the first project file.
fn sources(m: &Manifest) -> Result<(Vec<PathBuf>, Option<String>)> {
    let ws = crate::lang::csharp::discover(&m.root)?;
    let mut packages: Vec<usize> = Vec::new();
    for f in m.exports.iter().map(|f| &f.file) {
        if let Some(file) = ws.files.iter().find(|s| &s.path == f)
            && !packages.contains(&file.package)
        {
            packages.push(file.package);
        }
    }
    let unit_files: Vec<String> = m.exports.iter().map(|f| f.file.clone()).collect();
    let mut files: Vec<PathBuf> = crate::lang::csharp::driver_source_files(&ws, &unit_files)
        .into_iter()
        .map(|file| m.root.join(file))
        .collect();
    files.sort();
    let project = packages.first().and_then(|&i| {
        let dir = m.root.join(&ws.packages[i].dir);
        std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "csproj"))
            .and_then(|p| std::fs::read_to_string(p).ok())
    });
    Ok((files, project))
}

/// The two worker roles use distinct assemblies, targets and explicit argv markers.
struct Driver {
    dll: PathBuf,
    role: Role,
}

/// The C# wrapper of the crate, or an error that names the file and the crate to refresh.
fn wrapper(crate_dir: &Path, m: &Manifest) -> Result<PathBuf> {
    let rel = crate::codegen_csharp::wrapper_path(m);
    let path = crate_dir.join(&rel);
    if !path.exists() {
        bail!(
            "the C# wrapper {rel} is missing (run `python-anything refresh {}`)",
            crate::app::cli_path(crate_dir)
        );
    }
    Ok(path.canonicalize()?)
}

/// Replay compiles only the verified adapter and driver, never the original
/// project, its package references, or the native Rust wrapper.
fn prepare(crate_dir: &Path, m: &Manifest, role: Role) -> Result<Driver> {
    let worker = matches!(role, Role::WorkerSource | Role::Worker);
    if worker && let Some(reason) = crate::codegen_csharp::py_manifest_reason(m) {
        bail!("unsupported C# worker: {reason}");
    }
    let dir = crate_dir.join(WORK_DIR).join(match role {
        Role::Original => "cs-original",
        Role::Rust => "cs-rust",
        Role::WorkerSource => "cs-worker-source",
        Role::Worker => "cs-worker",
    });
    std::fs::create_dir_all(&dir)?;
    let (mut files, project) = if role == Role::Worker {
        (
            vec![
                crate_dir
                    .join(crate::codegen_csharp::PY_WRAPPER)
                    .canonical()?,
            ],
            None,
        )
    } else {
        sources(m)?
    };
    if role == Role::Rust {
        files.push(wrapper(crate_dir, m)?);
    }
    if worker
        && let Some(text) = &project
        && !crate::codegen_csharp::package_references(text).is_empty()
    {
        bail!("the C# worker currently requires a dependency-free unit");
    }
    std::fs::write(
        dir.join("Driver.cs"),
        crate::codegen_csharp::role_driver(role),
    )?;
    std::fs::write(
        dir.join("Driver.csproj"),
        crate::codegen_csharp::project(&framework()?, &files, project.as_deref()),
    )?;
    let out = dir.join("bin");
    let mut build = Command::new("dotnet");
    build.arg("build");
    if worker {
        let config = dir.join("NuGet.Config");
        std::fs::write(
            &config,
            "<configuration><packageSources><clear /></packageSources></configuration>",
        )?;
        build
            .arg("--configfile")
            .arg(config)
            .arg("-p:UseSharedCompilation=false");
    }
    run(
        build
            .arg(dir.join("Driver.csproj"))
            .args([
                "-c",
                "Release",
                "--nologo",
                "-v",
                "q",
                "-clp:ErrorsOnly",
                "-o",
            ])
            .arg(&out),
        match role {
            Role::Worker => "dotnet build (isolated C# worker)",
            Role::Rust => "dotnet build (driver with the Rust wrapper)",
            _ => "dotnet build (driver with the original)",
        },
    )?;
    Ok(Driver {
        dll: out.join("PythonAnythingDriver.dll"),
        role,
    })
}

fn write_targets(crate_dir: &Path, m: &Manifest, role: Role) -> Result<PathBuf> {
    let work = crate_dir.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let targets = work.join("targets.json");
    std::fs::write(
        &targets,
        crate::codegen_csharp::role_targets(m, role).to_string(),
    )?;
    Ok(targets)
}

fn driver_command(
    crate_dir: &Path,
    m: &Manifest,
    driver: &Driver,
    mode: &str,
    cases: &Path,
    out: &Path,
    min_ms: u64,
) -> Result<Command> {
    let targets = write_targets(crate_dir, m, driver.role)?;
    let mut cmd = Command::new("dotnet");
    quiet(&mut cmd)
        .arg(&driver.dll)
        .arg(mode)
        .arg(&targets)
        .arg(cases)
        .arg(out)
        .arg(min_ms.to_string());
    if driver.role == Role::Worker {
        let selected = crate::harness_py::python()?;
        let python = if Path::new(&selected).is_absolute() {
            PathBuf::from(selected)
        } else {
            crate::process::find_on_path(
                &selected,
                &std::env::var_os("PATH").unwrap_or_default(),
                None,
            )
            .context("cannot find Python for the C# worker")?
        };
        cmd.arg("worker").env("PYTHON_ANYTHING_PYTHON", python).env(
            "PYTHON_ANYTHING_CSHARP_WORKER",
            crate_dir.join(crate::py_worker::WORKER).canonical()?,
        );
    } else if driver.role == Role::WorkerSource {
        cmd.arg("worker-source");
    } else if driver.role == Role::Rust {
        let lib = built_file(crate_dir, m).with_context(|| {
            format!(
                "no built library in {} (run `python-anything build {}` first)",
                crate_dir.join("cs").display(),
                crate::app::cli_path(crate_dir)
            )
        })?;
        cmd.arg(m.lib_name()).arg(lib.canonicalize()?);
    }
    Ok(cmd)
}

/// Validate the same scalar shape the reflection driver can bind. In
/// particular, missing or explicitly undefined is legal only with a default.
pub(crate) fn int32(value: &Value, ty: Option<&str>) -> bool {
    (ty == Some("int?") && value.is_null())
        || (matches!(ty, Some("int" | "int?"))
            && value.as_i64().is_some_and(|n| i32::try_from(n).is_ok()))
}

pub(crate) fn worker_inputs(params: &[crate::ts::exports::Param], args: &[Value]) -> bool {
    args.len() <= params.len()
        && params.iter().enumerate().all(|(i, p)| match args.get(i) {
            None => p.default.is_some(),
            Some(v) if v.is_object() => {
                p.default.is_some() && *v == serde_json::json!({"$undefined":true})
            }
            Some(v) => int32(v, p.native_type.as_deref()),
        })
}

/// Generate only signed words. The host, never Python or the generator,
/// supplies default values to an omitted argument.
pub(crate) fn worker_args(
    params: &[crate::ts::exports::Param],
    count: usize,
    salt: u64,
) -> Vec<Value> {
    let mut rng = crate::harness::Rng::new(0x4353_494E_5432 ^ salt.rotate_left(1));
    (0..count)
        .map(|_| {
            Value::Array(
                params
                    .iter()
                    .map(|p| {
                        if p.native_type.as_deref() == Some("int?") && rng.below(8) == 0 {
                            Value::Null
                        } else {
                            let bytes = std::array::from_fn(|_| rng.below(256) as u8);
                            Value::from(i32::from_le_bytes(bytes))
                        }
                    })
                    .collect(),
            )
        })
        .collect()
}

pub(crate) fn worker_edges(
    params: &[crate::ts::exports::Param],
    base: &[Value],
) -> Vec<Vec<Value>> {
    if base.len() != params.len() {
        return Vec::new();
    }
    let mut extra = Vec::new();
    for (i, p) in params.iter().enumerate() {
        let mut choices = vec![
            Value::from(i32::MIN),
            Value::from(i32::MAX),
            Value::from(-1),
            Value::from(0),
            Value::from(1),
        ];
        if p.native_type.as_deref() == Some("int?") {
            choices.push(Value::Null);
        }
        if p.default.is_some() {
            choices.push(serde_json::json!({"$undefined":true}));
            if params[i..].iter().all(|p| p.default.is_some()) {
                extra.push(base[..i].to_vec());
            }
        }
        for value in choices {
            let mut args = base.to_vec();
            args[i] = value;
            extra.push(args);
        }
    }
    extra
}

fn verify_worker_evidence(path: &Path, m: &Manifest) -> Result<()> {
    let text = std::fs::read_to_string(path)?;
    anyhow::ensure!(!text.trim().is_empty(), "C# worker requires fresh evidence");
    for line in text.lines() {
        let row: Value = serde_json::from_str(line)?;
        if let Some(problem) = crate::recording::field_problem(&row, Some(m)) {
            bail!("{problem}");
        }
    }
    Ok(())
}

pub fn record(
    crate_dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let role = if m.kind == Kind::PyWorker {
        Role::WorkerSource
    } else {
        Role::Original
    };
    let driver = prepare(crate_dir, m, role)?;
    let out = crate_dir.join(CASES);
    let pending = crate_dir.join(WORK_DIR).join("recording.jsonl");
    crate::harness::record_cases(
        cases,
        &crate_dir.join(WORK_DIR),
        &pending,
        "C# driver (record)",
        sandbox,
        |inputs, part| driver_command(crate_dir, m, &driver, "record", inputs, part, 0),
    )?;
    if role == Role::WorkerSource
        && (cases.is_empty() || std::fs::read_to_string(&pending)?.lines().count() != cases.len())
    {
        bail!(
            "not every C# input bound to the declared parameters; refused incomplete worker evidence"
        );
    }
    if role == Role::WorkerSource {
        verify_worker_evidence(&pending, m)?;
    }
    let recorded: std::collections::HashSet<String> = std::fs::read_to_string(&pending)?
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|c| c["fn"].as_str().map(str::to_string))
        .collect();
    let mut asked: Vec<&str> = cases.iter().filter_map(|c| c["fn"].as_str()).collect();
    asked.sort_unstable();
    asked.dedup();
    if let Some(name) = asked.into_iter().find(|name| !recorded.contains(*name)) {
        bail!(
            "no case of {name} was recorded: none of its inputs converts to the parameter types \
             (pass cases that fit with `--inputs`); kept the previous {CASES}"
        );
    }
    std::fs::rename(&pending, &out).with_context(|| format!("publishing {}", out.display()))?;
    Ok(out)
}

fn need_cases(crate_dir: &Path) -> Result<PathBuf> {
    let cases = crate_dir.join(CASES);
    if !cases.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    Ok(cases)
}

pub fn built_file(crate_dir: &Path, m: &Manifest) -> Option<PathBuf> {
    let lib = m.lib_name();
    [
        format!("lib{lib}.dylib"),
        format!("lib{lib}.so"),
        format!("{lib}.dll"),
    ]
    .into_iter()
    .map(|n| crate_dir.join("cs").join(n))
    .find(|p| p.exists())
}

pub fn diff(crate_dir: &Path, m: &Manifest) -> Result<DiffOutcome> {
    crate::harness::with_recording(crate_dir, |input| diff_from(crate_dir, m, input))
        .map(|(result, _)| result)
}

pub(crate) fn diff_from(
    crate_dir: &Path,
    m: &Manifest,
    cases: std::path::PathBuf,
) -> Result<DiffOutcome> {
    if !cases.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    if m.kind == Kind::PyWorker {
        let _lock = crate::harness_c::driver_lock(crate_dir)?;
        verify_worker_evidence(&cases, m)?;
        crate::py_worker::ensure_built(crate_dir, m)?;
        let out = crate::harness::fresh_result(crate_dir, "diff")?;
        let stage = crate::py_worker::stage(crate_dir, m)?;
        let replay = (|| -> Result<()> {
            let driver = prepare(&stage, m, Role::Worker)?;
            let mut cmd = driver_command(&stage, m, &driver, "diff", &cases, &out, 0)?;
            crate::harness::pass_error_text(&mut cmd, m);
            run(&mut cmd, "C# worker (diff)")
        })();
        let _ = std::fs::remove_dir_all(stage);
        replay?;
        return crate::harness::read_result(crate_dir, &out, "C# worker (diff)");
    }
    if built_file(crate_dir, m).is_none() {
        bail!(
            "no built library in {} (run `python-anything build {}` first)",
            crate_dir.join("cs").display(),
            crate::app::cli_path(crate_dir)
        );
    }
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let driver = prepare(crate_dir, m, Role::Rust)?;
    let out = crate::harness::fresh_result(crate_dir, "diff")?;
    let mut cmd = driver_command(crate_dir, m, &driver, "diff", &cases, &out, 0)?;
    crate::harness::pass_error_text(&mut cmd, m);
    run(&mut cmd, "C# driver (diff)")?;
    crate::harness::read_result(crate_dir, &out, "C# driver (diff)")
}

pub fn bench(crate_dir: &Path, m: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    if m.kind == Kind::PyWorker {
        bail!("the C# worker does not support bench");
    }
    let cases = need_cases(crate_dir)?;
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let mut timings = Vec::new();
    for role in [Role::Original, Role::Rust] {
        let driver = prepare(crate_dir, m, role)?;
        let out = crate_dir.join(WORK_DIR).join(if role == Role::Rust {
            "bench-rust.json"
        } else {
            "bench-original.json"
        });
        timings.push(crate::harness_c::timings(&out, || {
            let mut cmd = driver_command(crate_dir, m, &driver, "bench", &cases, &out, min_ms)?;
            run(&mut cmd, "C# driver (bench)")
        })?);
    }
    Ok(crate::harness::bench_rows(m, &timings[0], &timings[1]))
}

pub fn build(crate_dir: &Path, m: &Manifest) -> Result<PathBuf> {
    if m.kind == Kind::PyWorker {
        bail!("use Python worker build for C# worker ports");
    }
    let started = std::time::SystemTime::now();
    let lib = crate::harness_c::build(crate_dir, m)?;
    let name = lib.file_name().context("library has no file name")?;
    std::fs::create_dir_all(crate_dir.join("cs"))?;
    let target = crate_dir.join("cs").join(name);
    crate::harness::install_dated(&lib, &target, crate_dir, started)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::ts::exports::ExportedFn;

    const CSPROJ_A: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><AssemblyName>Alpha</AssemblyName></PropertyGroup></Project>";
    const CSPROJ_B: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><AssemblyName>Beta</AssemblyName></PropertyGroup></Project>";

    fn manifest(root: &Path, export_files: &[&str]) -> Manifest {
        Manifest {
            schema: String::new(),
            root: root.to_path_buf(),
            root_written: None,
            unit: "Text.cs".into(),
            language: Lang::Csharp,
            kind: crate::bridge::Kind::Ffi,
            crate_name: "text-tools".into(),
            exports: export_files
                .iter()
                .map(|f| ExportedFn {
                    name: "F".into(),
                    file: (*f).into(),
                    ..Default::default()
                })
                .collect(),
            classes: Vec::new(),
            js_only: Vec::new(),
            batches: Vec::new(),
            allocator: Default::default(),
            float_tolerance: None,
            ignore_key_order: false,
            messages: false,
            no_messages: false,
            end_state: None,
            domain: Default::default(),
            py_runtime: None,
        }
    }

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn two_projects(tag: &str) -> PathBuf {
        let root = crate::app::temp_dir(tag).unwrap();
        write(&root, "Alpha/Alpha.csproj", CSPROJ_A);
        write(&root, "Alpha/Text.cs", "class T {}");
        write(&root, "Alpha/Extra.cs", "class E {}");
        write(&root, "Beta/Beta.csproj", CSPROJ_B);
        write(&root, "Beta/Other.cs", "class O {}");
        root
    }

    #[test]
    fn only_the_exporting_projects_files_come_back_with_its_csproj() {
        let root = two_projects("cs-sources-a");
        let (files, project) = sources(&manifest(&root, &["Alpha/Text.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(
            files,
            vec![root.join("Alpha/Extra.cs"), root.join("Alpha/Text.cs")]
        );
        assert_eq!(project.as_deref(), Some(CSPROJ_A));
    }

    #[test]
    fn the_other_project_is_chosen_by_where_the_export_lives() {
        let root = two_projects("cs-sources-b");
        let (files, project) = sources(&manifest(&root, &["Beta/Other.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(files, vec![root.join("Beta/Other.cs")]);
        assert_eq!(project.as_deref(), Some(CSPROJ_B));
    }

    #[test]
    fn test_files_are_left_out_and_the_result_is_sorted() {
        let root = two_projects("cs-sources-c");
        write(&root, "Alpha/AaTests.cs", "class AaTests {}");
        write(&root, "Alpha/Zed.cs", "class Z {}");
        let (files, _) = sources(&manifest(&root, &["Alpha/Text.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(
            files,
            vec![
                root.join("Alpha/Extra.cs"),
                root.join("Alpha/Text.cs"),
                root.join("Alpha/Zed.cs"),
            ]
        );
    }

    #[test]
    fn exports_in_two_projects_use_the_first_projects_csproj() {
        let root = two_projects("cs-sources-d");
        let (files, project) =
            sources(&manifest(&root, &["Beta/Other.cs", "Alpha/Text.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(files.len(), 3);
        assert_eq!(project.as_deref(), Some(CSPROJ_B));
    }

    #[test]
    fn an_export_in_no_known_file_gives_nothing() {
        let root = two_projects("cs-sources-e");
        let (files, project) = sources(&manifest(&root, &["Missing/Nope.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert!(files.is_empty());
        assert_eq!(project, None);
    }

    #[test]
    fn a_folder_without_a_csproj_gives_its_files_and_no_project_text() {
        let root = crate::app::temp_dir("cs-sources-f").unwrap();
        write(&root, "Text.cs", "class T {}");
        write(&root, "Zed.cs", "class Z {}");
        let (files, project) = sources(&manifest(&root, &["Text.cs"])).unwrap();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(files, vec![root.join("Text.cs"), root.join("Zed.cs")]);
        assert_eq!(project, None);
    }

    #[test]
    fn worker_generates_legal_required_nullable_and_default_arguments() {
        let exports = crate::lang::csharp::exports(
            "Scores.cs",
            include_str!("../tests/fixtures/lib/csharp/src/Scores.cs"),
        );
        let params = &exports[0].params;
        let generated = worker_args(params, 100, 7);
        assert_ne!(generated, worker_args(params, 100, 6));
        assert!(
            generated
                .iter()
                .all(|row| worker_inputs(params, row.as_array().unwrap()))
        );
        let base = generated[0].as_array().unwrap();
        let edges = worker_edges(params, base);
        assert!(edges.iter().all(|args| worker_inputs(params, args)));
        assert!(edges.iter().any(|args| args.len() == 1));
        assert!(edges.iter().any(|args| args[0].is_null()));
        assert!(
            edges
                .iter()
                .any(|args| args.get(1) == Some(&Value::from(0)))
        );
        assert!(
            edges
                .iter()
                .any(|args| args.get(1) == Some(&serde_json::json!({"$undefined":true})))
        );
    }

    #[test]
    fn worker_roles_never_replay_through_original_or_native() {
        let mut m = manifest(Path::new("."), &[]);
        m.kind = Kind::PyWorker;
        m.exports = crate::lang::csharp::exports(
            "Scores.cs",
            "namespace Metrics; public static class Scores { public static int? Add(int? n, int step=1) => checked(n+step); }",
        );
        assert_eq!(m.exports.len(), 1);
        assert_eq!(crate::codegen_csharp::py_reason(&m.exports[0]), None);
        let worker = crate::codegen_csharp::role_driver(Role::Worker);
        let source = crate::codegen_csharp::role_driver(Role::WorkerSource);
        let native = crate::codegen_csharp::driver();
        assert!(native.contains("NativeLibrary.SetDllImportResolver"));
        assert!(!worker.contains("NativeLibrary") && !source.contains("NativeLibrary"));
        assert!(worker.contains("argv[5] != \"worker\""));
        assert!(source.contains("argv[5] != \"worker-source\""));
        assert!(worker.contains("const string side = \"worker\""));
        assert!(source.contains("const string side = \"original\""));
        assert!(worker.contains("if (!p.HasDefaultValue) return null;"));
        let targets = crate::codegen_csharp::role_targets(&m, Role::Worker);
        assert_eq!(
            targets["Add"]["worker"],
            "PythonAnything.Worker.Metrics.Scores"
        );
        assert!(targets["Add"].get("original").is_none());
        assert!(targets["Add"].get("rust").is_none());
        let wrapper = crate::codegen_csharp::py_wrapper(&m);
        assert!(wrapper.contains("public static int? Add(int? n, int step = 1)"));
        assert!(!wrapper.contains("DllImport"));
        let py = crate::codegen_csharp::py_worker(&m);
        assert!(py.contains("type(e) is not OverflowError"));
        assert!(!py.contains("__SHARED_MAIN__"));
    }

    #[test]
    fn worker_excludes_overloads_byref_and_non_int32_results() {
        let methods = crate::lang::csharp::exports(
            "Scores.cs",
            "public static class Scores {
                public static int Add(int a) => a;
                public static int Add(int a, int b) => a + b;
                public static int Ref(ref int x) => ++x;
                public static long Wide(int x) => x;
                public static decimal Price(int x) => x;
                public static int Generic<T>(int x) => x;
            }",
        );
        assert_eq!(methods.len(), 6);
        assert!(
            methods
                .iter()
                .all(|f| crate::codegen_csharp::py_reason(f).is_some())
        );
    }
}
