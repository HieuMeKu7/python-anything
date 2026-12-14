//! The Go side of record, build, diff and bench. A generated driver calls the package's
//! functions by name: built against the original package to record, and against the cgo
//! wrapper over the Rust library or a staged Python worker to diff. Separate modules
//! keep generated driver code out of the original package.

use crate::walk::Canonical;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::bridge::{Kind, Manifest};
use crate::harness::{BenchRow, CASES, DiffOutcome};

const WORK_DIR: &str = ".python-anything";

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let _scratch = crate::harness::scratch_cwd(cmd)?;
    let output = cmd.output().with_context(|| format!("running {what}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(30).collect();
        bail!(
            "{what} failed ({}):\n{}",
            output.status,
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        );
    }
    Ok(())
}

/// The folder of the unit's package.
fn unit_dir(m: &Manifest) -> PathBuf {
    let dir = m.root.join(m.unit.trim_end_matches('/'));
    if dir.is_file() {
        dir.parent().map(Path::to_path_buf).unwrap_or(dir)
    } else {
        dir
    }
}

/// The module that holds the unit: its folder, `go.mod` text and module path.
fn module_of(m: &Manifest) -> Result<(PathBuf, String, String)> {
    let mut dir = unit_dir(m);
    loop {
        let go_mod = dir.join("go.mod");
        if go_mod.exists() {
            let text = std::fs::read_to_string(&go_mod)?;
            let path = crate::lang::go::module_path(&text)
                .with_context(|| format!("no `module` line in {}", go_mod.display()))?;
            return Ok((dir, text, path));
        }
        if !dir.pop() {
            bail!("no go.mod above {}", unit_dir(m).display());
        }
    }
}

/// The import path of the unit's package.
pub fn import_path(m: &Manifest) -> Result<String> {
    let (dir, _, module) = module_of(m)?;
    let rel = unit_dir(m)
        .strip_prefix(&dir)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    Ok(if rel.is_empty() {
        module
    } else {
        format!("{module}/{rel}")
    })
}

fn go_version(go_mod: &str) -> &str {
    crate::lang::go::mod_directive(go_mod, "go").unwrap_or("1.21")
}

/// The wrapper module's path.
pub fn wrapper_module(m: &Manifest) -> String {
    format!("python-anything.local/{}", m.lib_name())
}

pub fn wrapper_go_mod(m: &Manifest) -> String {
    format!("module {}\n\ngo 1.21\n", wrapper_module(m))
}

fn go() -> Command {
    let mut cmd = Command::new("go");
    cmd.env("GOWORK", "off").env("GOFLAGS", "-mod=mod");
    cmd
}

/// A local replacement still requires a version compatible with the module path.
fn local_module_version(module: &str) -> String {
    let suffix = if module.starts_with("gopkg.in/") {
        module.trim_end_matches("-unstable").rsplit_once(".v")
    } else {
        module.rsplit_once("/v")
    };
    suffix
        .and_then(|(_, major)| major.parse::<u64>().ok())
        .map_or_else(|| "v0.0.0".into(), |major| format!("v{major}.0.0"))
}

/// Writes and builds a driver module for the original (`rust: false`) or the wrapper.
fn build_driver(crate_dir: &Path, m: &Manifest, rust: bool) -> Result<PathBuf> {
    let crate_dir = &crate_dir.canonical()?;
    let (module_dir, go_mod, module) = module_of(m)?;
    let name = if rust { "go-rust" } else { "go-original" };
    let dir = crate_dir.join(WORK_DIR).join(name);
    std::fs::create_dir_all(&dir)?;
    let (target_module, target_dir, import) = if rust {
        (
            wrapper_module(m),
            crate_dir.join("go").canonical()?,
            wrapper_module(m),
        )
    } else {
        (module.clone(), module_dir.clone(), import_path(m)?)
    };
    let driver_module = format!("{target_module}/python-anything-driver");
    let mut text = format!(
        "module {driver_module}\n\ngo {}\n\nrequire {target_module} {}\n\nreplace {target_module} => {}\n",
        go_version(&go_mod),
        local_module_version(&target_module),
        serde_json::to_string(&target_dir.to_str().context("Go module path is not UTF-8")?)?
    );
    if rust {
        // The wrapper copies the original's types only; it needs nothing from the original module.
        text.push('\n');
    }
    std::fs::write(dir.join("go.mod"), text)?;
    // The original's checksums let its dependencies resolve without editing its go.sum.
    if let Ok(sum) = std::fs::read_to_string(module_dir.join("go.sum")) {
        std::fs::write(dir.join("go.sum"), sum)?;
    }
    std::fs::write(dir.join("main.go"), crate::codegen_go::driver(m, &import))?;
    let bin = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    remove_stale(crate_dir, m, &bin, rust)?;
    let mut command = go();
    command
        .args(["build", "-o"])
        .arg(&bin)
        .arg(".")
        .current_dir(&dir);
    if rust {
        command.env("CGO_ENABLED", "1");
    } else if m.kind == Kind::PyWorker {
        pure_go(&mut command);
    }
    run(
        &mut command,
        if rust {
            "go build (driver over the Rust wrapper)"
        } else {
            "go build (driver over the original package)"
        },
    )?;
    Ok(bin)
}

fn remove_stale(crate_dir: &Path, m: &Manifest, bin: &Path, rust: bool) -> Result<()> {
    let mut stale = vec![bin.to_path_buf()];
    if rust {
        let release = crate_dir.join("target/release");
        stale.push(release.join(format!("lib{}.a", m.lib_name())));
        stale.push(release.join(format!("{}.lib", m.lib_name())));
    }
    for path in stale.into_iter().filter(|p| p.is_file()) {
        std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

/// The driver built over the Rust wrapper loads the port's shared library. Windows finds a DLL
/// through `PATH`, not a path recorded in the binary, so its folder goes first there.
fn driver_command(crate_dir: &Path, bin: &Path) -> Command {
    let mut cmd = Command::new(bin);
    if cfg!(windows) {
        let mut dirs = vec![crate_dir.join("target").join("release")];
        dirs.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        if let Ok(path) = std::env::join_paths(dirs) {
            cmd.env("PATH", path);
        }
    }
    cmd
}

fn pure_go(cmd: &mut Command) -> &mut Command {
    cmd.env("CGO_ENABLED", "0")
        .env("GOTOOLCHAIN", "local")
        .env("GOENV", "off")
        .env("GOPROXY", "off")
        .env("GOFLAGS", "-mod=mod -buildvcs=false")
}

/// Build only the verified wrapper, generated driver and standard library in
/// the isolated stage. There is no replace directive pointing to the original.
fn py_driver(stage: &Path, m: &Manifest) -> Result<Command> {
    let dir = stage.join("go").canonical()?;
    let driver = dir.join("driver");
    std::fs::create_dir(&driver)?;
    std::fs::write(dir.join("go.mod"), wrapper_go_mod(m))?;
    std::fs::write(driver.join("main.go"), crate::codegen_go::py_diff_driver(m))?;
    let bin = stage.join(format!("go-driver{}", std::env::consts::EXE_SUFFIX));
    run(
        pure_go(&mut go())
            .args(["build", "-o"])
            .arg(&bin)
            .arg("./driver")
            .current_dir(&dir),
        "go build (isolated Python wrapper)",
    )?;
    let selected = crate::harness_py::python()?;
    let python = if Path::new(&selected).is_absolute() {
        PathBuf::from(selected)
    } else {
        crate::process::find_on_path(
            &selected,
            &std::env::var_os("PATH").unwrap_or_default(),
            None,
        )
        .context("cannot find the Python interpreter for the Go worker")?
    };
    let mut cmd = Command::new(bin);
    cmd.env("PYTHON_ANYTHING_PYTHON", python).env(
        "PYTHON_ANYTHING_GO_WORKER",
        stage.join(crate::py_worker::WORKER).canonical()?,
    );
    Ok(cmd)
}

fn py_cases(cases: &Path, m: &Manifest) -> Result<()> {
    use std::io::BufRead;
    let input = std::io::BufReader::new(std::fs::File::open(cases)?);
    let mut found = false;
    for (i, line) in input.lines().enumerate() {
        let line = line?;
        if !line.trim().is_empty() {
            found = true;
            let row: Value = serde_json::from_str(&line)?;
            if let Some(problem) = crate::recording::field_problem(&row, Some(m)) {
                bail!("{CASES} line {}: {problem}", i + 1);
            }
        }
    }
    if !found {
        bail!("empty Go worker recording");
    }
    Ok(())
}

pub fn record(
    crate_dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    if m.kind == Kind::PyWorker
        && let Some(reason) = crate::codegen_go::py_manifest_reason(m)
    {
        bail!("unsupported Go worker: {reason}");
    }
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let bin = build_driver(crate_dir, m, false)?;
    let slim: Vec<Value> = cases
        .iter()
        .map(|c| serde_json::json!({ "fn": c["fn"], "args": c["args"] }))
        .collect();
    let out = crate_dir.join(CASES);
    crate::harness::record_cases(
        &slim,
        &crate_dir.join(WORK_DIR),
        &out,
        "Go driver (record)",
        sandbox,
        |inputs, part| {
            let mut cmd = Command::new(&bin);
            cmd.arg("record").arg(inputs).arg(part);
            Ok(cmd)
        },
    )?;
    Ok(out)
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
        if let Some(reason) = crate::codegen_go::py_manifest_reason(m) {
            bail!("unsupported Go worker: {reason}");
        }
        py_cases(&cases, m)?;
        crate::py_worker::ensure_built(crate_dir, m)?;
        let _lock = crate::harness_c::driver_lock(crate_dir)?;
        let out = crate::harness::fresh_result(crate_dir, "diff")?;
        let stage = crate::py_worker::stage(crate_dir, m)?;
        let replay = py_driver(&stage, m)
            .and_then(|mut cmd| run(cmd.arg("diff").arg(&cases).arg(&out), "Go worker (diff)"));
        let _ = std::fs::remove_dir_all(stage);
        replay?;
        return crate::harness::read_result(crate_dir, &out, "Go worker (diff)");
    }
    crate::harness_c::built_library(crate_dir, m)?;
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let bin = build_driver(crate_dir, m, true)?;
    let out = crate::harness::fresh_result(crate_dir, "diff")?;
    let mut cmd = driver_command(crate_dir, &bin);
    crate::harness::pass_error_text(&mut cmd, m);
    run(cmd.arg("diff").arg(&cases).arg(&out), "Go driver (diff)")?;
    crate::harness::read_result(crate_dir, &out, "Go driver (diff)")
}

pub fn bench(crate_dir: &Path, m: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    if m.kind == Kind::PyWorker {
        bail!("the Go worker does not support bench");
    }
    let cases = crate_dir.join(CASES);
    if !cases.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    crate::harness_c::built_library(crate_dir, m)?;
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let mut timings = Vec::new();
    for rust in [false, true] {
        let bin = build_driver(crate_dir, m, rust)?;
        let out = crate_dir.join(WORK_DIR).join(if rust {
            "bench-rust.json"
        } else {
            "bench-original.json"
        });
        timings.push(crate::harness_c::timings(&out, || {
            run(
                driver_command(crate_dir, &bin)
                    .arg("bench")
                    .arg(&cases)
                    .arg(&out)
                    .arg(min_ms.to_string()),
                "Go driver (bench)",
            )
        })?);
    }
    Ok(crate::harness::bench_rows(m, &timings[0], &timings[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_module_version_follows_the_major_version_in_the_path() {
        for (module, version) in [
            ("example.com/m", "v0.0.0"),
            ("example.com/m/v2", "v2.0.0"),
            ("gopkg.in/yaml.v3", "v3.0.0"),
            ("gopkg.in/check.v1-unstable", "v1.0.0"),
            ("example.com/v2ray", "v0.0.0"),
        ] {
            assert_eq!(local_module_version(module), version, "{module}");
        }
    }

    fn manifest(dir: &Path) -> Manifest {
        Manifest {
            schema: String::new(),
            root: dir.to_path_buf(),
            root_written: None,
            unit: "fx".into(),
            language: crate::lang::Lang::Go,
            kind: crate::bridge::Kind::CAbi,
            crate_name: "fx-rs".into(),
            exports: Vec::new(),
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

    #[test]
    fn a_rebuild_relinks_the_driver_and_drops_foreign_static_libraries() {
        let dir = crate::app::temp_dir("go-stale").unwrap();
        let m = manifest(&dir);
        let release = dir.join("target/release");
        std::fs::create_dir_all(&release).unwrap();
        let lib = m.lib_name();
        let bin = dir.join("driver");
        let files = [
            bin.clone(),
            release.join(format!("lib{lib}.a")),
            release.join(format!("{lib}.lib")),
            release.join(format!("lib{lib}.dylib")),
        ];
        for f in &files {
            std::fs::write(f, "x").unwrap();
        }
        remove_stale(&dir, &m, &bin, true).unwrap();
        let left: Vec<bool> = files.iter().map(|f| f.exists()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(left, [false, false, false, true]);
    }

    #[test]
    fn go_worker_rejects_non_int64_bindings_and_legacy_records() {
        let source = "package sample\nfunc One(x int64) int64 {return x}\nfunc Pair(x int64) (int64,int64,error) {return x,x,nil}\nfunc Bad(x uint64) int64 {return 0}\nfunc Narrow(x int64) int {return 1}\n";
        let exports = crate::lang::go::exports("sample.go", source);
        assert_eq!(exports.len(), 4);
        assert_eq!(crate::codegen_go::py_return(&exports[0]), "int");
        assert_eq!(
            crate::codegen_go::py_return(&exports[1]),
            "tuple[int, int, str | None]"
        );
        assert!(
            exports[..2]
                .iter()
                .all(|f| crate::codegen_go::py_reason(f).is_none())
        );
        assert!(
            exports[2..]
                .iter()
                .all(|f| crate::codegen_go::py_reason(f).is_some())
        );
        let root = crate::app::temp_dir("go-worker-legacy").unwrap();
        let mut m = manifest(&root);
        m.kind = Kind::PyWorker;
        let legacy = root.join(CASES);
        std::fs::write(&legacy, r#"{"fn":"One","args":[1],"ok":1,"post":true}"#).unwrap();
        assert!(
            py_cases(&legacy, &m)
                .unwrap_err()
                .to_string()
                .contains("fresh recording")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn go_worker_checks_every_slot_identity_and_failure_kind() {
        for tools in [&["go"][..], &["python3", "python"][..]] {
            if !tools.iter().any(|t| crate::setup::on_path(t)) {
                let required = std::env::var("PYTHON_ANYTHING_REQUIRE").unwrap_or_default();
                assert!(
                    !required.split(',').any(|name| tools.contains(&name.trim())),
                    "missing required runtime: {tools:?}"
                );
                eprintln!("skipped: {tools:?} unavailable");
                return;
            }
        }
        let root = crate::app::temp_dir("go-worker-source").unwrap();
        let stage = crate::app::temp_dir("go-worker-stage").unwrap();
        let src = r#"package arithmetic
import ("errors"; "fmt")
var ErrZero = errors.New("zero")
var ErrSame = errors.New("zero")
func Compute(x, y int64) (q, r int64, err error) {
    if y != 0 { return x/y, x%y, nil }
    switch x {
    case 1: return 17, -3, errors.New("zero")
    case 2: return 17, -3, fmt.Errorf("%w", ErrZero)
    case 3: panic("RuntimeError: same")
    }
    return 17, -3, ErrZero
}
"#;
        let mut m = manifest(&root);
        m.kind = Kind::PyWorker;
        m.unit = "arithmetic.go".into();
        m.crate_name = "arithmetic-py".into();
        m.exports = crate::lang::go::exports(&m.unit, src);
        std::fs::write(
            root.join("go.mod"),
            "module example.org/arithmetic\n\ngo 1.21\n",
        )
        .unwrap();
        std::fs::write(root.join(&m.unit), src).unwrap();
        assert_eq!(crate::codegen_go::py_manifest_reason(&m), None);
        let mut relaxed = m.clone();
        relaxed.no_messages = true;
        assert!(
            crate::codegen_go::py_manifest_reason(&relaxed)
                .unwrap()
                .contains("--messages")
        );
        let inputs = root.join("inputs.json");
        let evidence = root.join(CASES);
        let args = [
            [-7_i64, 3],
            [7, -3],
            [9_007_199_254_740_993, 1],
            [0, 0],
            [1, 0],
            [2, 0],
            [3, 0],
            [4, 0],
            [5, 0],
            [6, 0],
            [7, 0],
        ];
        let rows: Vec<_> = args
            .iter()
            .map(|a| serde_json::json!({"fn":"Compute","args":a}))
            .collect();
        std::fs::write(&inputs, serde_json::to_vec(&rows).unwrap()).unwrap();
        let source = build_driver(&root, &m, false).unwrap();
        run(
            Command::new(source)
                .arg("record")
                .arg(&inputs)
                .arg(&evidence),
            "Go source",
        )
        .unwrap();
        py_cases(&evidence, &m).unwrap();
        let before = std::fs::read(&evidence).unwrap();
        for sub in ["go", "bridge", "arithmetic_py/_pyjs"] {
            std::fs::create_dir_all(stage.join(sub)).unwrap();
        }
        std::fs::write(
            stage.join("go/wrapper.go"),
            crate::codegen_go::py_wrapper(&m),
        )
        .unwrap();
        std::fs::write(
            stage.join(crate::py_worker::WORKER),
            crate::codegen_go::py_worker(&m),
        )
        .unwrap();
        std::fs::write(
            stage.join("arithmetic_py/_pyjs/__init__.py"),
            crate::py_worker::PYJS_INIT,
        )
        .unwrap();
        std::fs::write(
            stage.join("arithmetic_py/port.py"),
            r#"import sys
def compute(x, y):
    assert sys.flags.isolated and sys.flags.no_site
    if y:
        q = abs(x) // abs(y)
        if (x < 0) != (y < 0):
            q = -q
        return q, x - q*y, None
    if x == 3:
        raise RuntimeError("same")
    if x == 4:
        return 0, 0, "ErrZero"
    if x == 5:
        return 17, -3, "ErrSame"
    if x == 6:
        return 17, -3, "zero"
    if x == 7:
        return 17, "ErrZero"
    return 17, -3, "ErrZero"
"#,
        )
        .unwrap();
        let out = root.join("diff.json");
        run(
            py_driver(&stage, &m)
                .unwrap()
                .arg("diff")
                .arg(&evidence)
                .arg(&out),
            "Go worker",
        )
        .unwrap();
        let d = crate::harness::read_result(&root, &out, "Go worker").unwrap();
        assert_eq!((d.total, d.passed, d.failed), (11, 4, 7), "{d:?}");
        let mm = &d.mismatches;
        assert!(mm[0]["expected"].get("sentinel").is_none());
        assert_eq!(mm[0]["expected"]["go_error"]["is"], serde_json::json!([]));
        assert_eq!(
            mm[1]["expected"]["go_error"]["is"],
            serde_json::json!(["ErrZero"])
        );
        assert!(mm[1]["expected"].get("sentinel").is_none());
        assert_eq!(mm[2]["actual"]["failure"], "port");
        assert_eq!(mm[2]["actual"]["panic"], mm[2]["expected"]["panic"]);
        assert_eq!(mm[3]["expected"]["partial"], serde_json::json!([17, -3]));
        assert_eq!(mm[3]["actual"]["partial"], serde_json::json!([0, 0]));
        assert_eq!(mm[4]["actual"]["sentinel"], "ErrSame");
        assert_eq!(mm[5]["actual"]["failure"], "bridge");
        assert_eq!(mm[6]["actual"]["failure"], "bridge");
        // Even an exact allowance for the Python exception must not credit
        // the matching source panic. No worker slot is subject to rounding.
        let allowance = serde_json::json!({
            "fn": mm[2]["fn"], "args": mm[2]["args"], "actual": mm[2]["actual"], "reason": "probe"
        });
        m.schema = crate::bridge::SCHEMA.into();
        m.save(&root).unwrap();
        let settled = crate::harness::settle_replay(
            &crate::harness::DiffOptions {
                crate_dir: &root,
                module: None,
                ignore_key_order: false,
                node_args: &[],
                float_tolerance: Some(1e-6),
            },
            d,
            &[allowance],
            None,
        )
        .unwrap();
        assert_eq!(
            (settled.passed, settled.failed, settled.accepted),
            (4, 7, 0)
        );
        assert_eq!(std::fs::read(&evidence).unwrap(), before);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(stage);
    }
}
