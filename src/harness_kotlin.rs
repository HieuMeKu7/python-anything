//! The Kotlin side of record, build, diff and bench.
//!
//! Mirrors the Java harness, but compiles the original Kotlin sources with `kotlinc` into a
//! fat jar (`-include-runtime`, so the Kotlin stdlib is on the runtime classpath) and then
//! compiles the generated Java reflection driver and wrappers against that jar. Kotlin
//! static methods are callable from Java, so the same `pythonanything.PythonAnythingDriver`
//! is used for record, diff and bench.

use crate::walk::Canonical;
use std::ffi::OsString;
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
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tail: Vec<&str> = text
            .lines()
            .filter(|l| !l.starts_with("Picked up JAVA_TOOL_OPTIONS"))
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

fn java_files(dir: &Path) -> Vec<PathBuf> {
    files_with_ext(dir, "java")
}

fn files_with_ext(dir: &Path, ext: &str) -> Vec<PathBuf> {
    crate::walk::builder(dir)
        .require_git(false)
        .build()
        .flatten()
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect()
}

/// The `CLASSPATH` variable's entries: the classes a unit imports from outside its tree, which a
/// Gradle or Maven module compiles against. Made absolute, since kotlinc, javac and java run in a
/// scratch folder; a `lib/*` entry keeps its `*`.
fn user_classpath() -> Vec<PathBuf> {
    std::env::var_os("CLASSPATH")
        .map(|v| {
            std::env::split_paths(&v)
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| std::path::absolute(&p).unwrap_or(p))
                .collect()
        })
        .unwrap_or_default()
}

/// Classpath for a generated driver run: generated classes, the original Kotlin fat jar when
/// recording (the Rust side needs no Kotlin sources), and the unit's own dependencies.
struct Classpath {
    classes: PathBuf,
    original_jar: Option<PathBuf>,
    user: Vec<PathBuf>,
}

impl Classpath {
    fn value(&self) -> Result<OsString> {
        let mut parts = vec![self.classes.as_path()];
        if let Some(jar) = &self.original_jar {
            parts.push(jar.as_path());
        }
        parts.extend(self.user.iter().map(PathBuf::as_path));
        std::env::join_paths(parts).context("building Java classpath")
    }
}

fn needs_android_sdk(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new("androidTest"))
        || std::fs::read_to_string(path).is_ok_and(|text| {
            text.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with("import android.")
                    || line.starts_with("import androidx.")
                    || line.starts_with("import com.google.android.")
            })
        })
}

/// Compiles the support driver and either the original Kotlin sources (`rust: false`) or
/// the generated Java JNI wrappers (`rust: true`).
fn compile(crate_dir: &Path, m: &Manifest, rust: bool) -> Result<Classpath> {
    let work = crate_dir.canonical()?.join(WORK_DIR);
    let support = work.join("kotlin-support/python-anything");
    std::fs::create_dir_all(&support)?;
    std::fs::write(
        support.join("PythonAnythingJson.java"),
        crate::codegen_kotlin::JSON_JAVA,
    )?;
    std::fs::write(
        support.join("PythonAnythingDriver.java"),
        crate::codegen_kotlin::DRIVER_JAVA,
    )?;

    let classes = work.join(if rust {
        "kotlin-rust"
    } else {
        "kotlin-original"
    });
    if classes.exists() {
        std::fs::remove_dir_all(&classes)?;
    }
    std::fs::create_dir_all(&classes)?;

    let user = user_classpath();
    let mut original_jar = None;
    let mut cp = Vec::new();
    if !rust {
        let jar = work.join("kotlin-original.jar");
        let ws = crate::lang::kotlin::discover(&m.root)?;
        let all: Vec<PathBuf> = ws
            .files
            .iter()
            .filter(|f| f.kind == crate::ts::discover::FileKind::Source)
            .map(|f| m.root.join(&f.path))
            .collect();
        // Compile the unit being ported plus its local dependencies: an `app/Api.kt` may
        // import `util/Helpers.kt` outside the unit. Keep Android-only sources (Activities,
        // Compose, androidx imports) out, since they need an SDK classpath the host lacks.
        let unit = m.root.join(&m.unit);
        let sources: Vec<PathBuf> = all
            .iter()
            .filter(|p| p.starts_with(&unit) || !needs_android_sdk(p))
            .cloned()
            .collect();
        let sources = if sources.is_empty() { all } else { sources };
        let mut cmd = Command::new("kotlinc");
        cmd.arg("-include-runtime").arg("-d").arg(&jar);
        // The classes the unit imports from outside its tree, as a Gradle module compiles
        // against its dependencies.
        if !user.is_empty() {
            cmd.arg("-cp")
                .arg(std::env::join_paths(&user).context("building Java classpath")?);
        }
        cmd.args(&sources);
        run(&mut cmd, "kotlinc (original sources)").map_err(|e| {
            let text = format!("{e:#}");
            if missing_classes(&text) {
                anyhow::anyhow!(
                    "{text}\n\nThe sources use classes from outside their tree (a library or another \
                     module). Set CLASSPATH to the jars and class folders the project builds against \
                     and run again: kotlinc and the driver both read it."
                )
            } else {
                e
            }
        })?;
        original_jar = Some(jar.clone());
        cp.push(jar);
    }

    let mut sources = java_files(&work.join("kotlin-support"));
    if rust {
        sources.extend(
            java_files(&crate_dir.join("java"))
                .into_iter()
                .filter(|p| !p.ends_with("pythonanything/PythonAnythingJson.java")),
        );
    }
    cp.extend(user.iter().cloned());
    let mut javac = Command::new("javac");
    javac.arg("-encoding").arg("UTF-8").arg("-nowarn");
    if !cp.is_empty() {
        javac
            .arg("-cp")
            .arg(std::env::join_paths(&cp).context("building Java classpath")?);
    }
    javac.arg("-d").arg(&classes).args(&sources);
    run(
        &mut javac,
        if rust {
            "javac (driver and wrapper classes)"
        } else {
            "javac (driver against original Kotlin classes)"
        },
    )?;
    Ok(Classpath {
        classes,
        original_jar,
        user,
    })
}

/// Whether kotlinc failed on types it could not find, as a Gradle or Maven module compiled
/// without its dependencies does.
fn missing_classes(kotlinc: &str) -> bool {
    kotlinc.contains("error: unresolved reference")
}

/// Java class files for a dexed on-device run: the support driver plus either the original
/// Kotlin fat jar (`rust: false`) or the generated JNI wrappers (`rust: true`).
pub(crate) fn android_classes(crate_dir: &Path, m: &Manifest, rust: bool) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(
        m.kind != Kind::PyWorker,
        "Kotlin worker replay is host-only"
    );
    let cp = compile(crate_dir, m, rust)?;
    let mut files = files_with_ext(&cp.classes, "class");
    if let Some(jar) = cp.original_jar {
        files.push(jar);
    }
    Ok(files)
}

// Keep Kotlin's native/JNI classpaths independent of worker replay. Neither
// an ambient classpath nor extra compiler options may add the original jar.
fn isolated(program: &str) -> Command {
    let mut cmd = Command::new(program);
    for key in [
        "CLASSPATH",
        "_JAVA_OPTIONS",
        "JAVA_TOOL_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "JAVA_OPTS",
        "KOTLIN_OPTS",
        "KOTLIN_RUNNER",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

// The Windows distribution ships a batch script, not kotlinc.exe. Invoke
// the same preloader directly so source and output paths never go through
// cmd.exe. Only the original is compiled this way; replay never loads these jars.
fn worker_compiler() -> Result<Command> {
    if !cfg!(windows) {
        return Ok(isolated("kotlinc"));
    }
    let home = match std::env::var_os("KOTLIN_HOME") {
        Some(path) => PathBuf::from(path),
        None => crate::process::find_on_path(
            std::ffi::OsStr::new("kotlinc.bat"),
            &std::env::var_os("PATH").unwrap_or_default(),
            None,
        )
        .and_then(|p| p.parent()?.parent().map(Path::to_path_buf))
        .context(
            "set KOTLIN_HOME to the Kotlin compiler distribution or put its bin directory on PATH",
        )?,
    };
    anyhow::ensure!(
        home.is_absolute() && !home.to_string_lossy().contains(';'),
        "KOTLIN_HOME must be an absolute directory without a classpath separator: {}",
        home.display()
    );
    let preloader = home.join("lib/kotlin-preloader.jar");
    let compiler = home.join("lib/kotlin-compiler.jar");
    for jar in [&preloader, &compiler] {
        anyhow::ensure!(
            jar.is_file(),
            "missing {}; set KOTLIN_HOME to the Kotlin compiler distribution",
            jar.display()
        );
    }
    let mut cmd = isolated("java");
    cmd.args(["-Xmx512M", "-Xms128M", "-cp"])
        .arg(preloader)
        .args(["org.jetbrains.kotlin.preloading.Preloader", "-cp"])
        .arg(compiler)
        .arg("org.jetbrains.kotlin.cli.jvm.K2JVMCompiler");
    Ok(cmd)
}

/// Probe the same compiler the worker will use to record its original.
pub fn worker_compiler_ready() -> bool {
    worker_compiler().is_ok_and(|mut cmd| {
        cmd.arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

/// The shared type dialect spells Kotlin Int? as int | undefined. Neither
/// omitted arguments nor JavaScript markers are legal at this boxed JVM boundary.
/// Salted probes need fresh words beyond the fixed integer trap list.
pub(crate) fn worker_args(count: usize, salt: u64) -> Vec<Value> {
    let mut rng = crate::harness::Rng::new(0x4B4F_544C_494E ^ salt.rotate_left(1));
    (0..count)
        .map(|_| {
            let bytes = std::array::from_fn(|_| rng.below(256) as u8);
            serde_json::json!([i32::from_le_bytes(bytes)])
        })
        .collect()
}

pub(crate) fn boxed(args: &[Value]) -> bool {
    matches!(args, [v] if v.is_null() || v.as_i64().is_some_and(|n| i32::try_from(n).is_ok()))
}

fn worker_command(
    dir: &Path,
    m: &Manifest,
    mode: &str,
    cases: &Path,
    out: &Path,
    replay: bool,
) -> Result<Command> {
    use crate::codegen_kotlin as kt;
    kt::py_check(m)?;
    anyhow::ensure!(
        matches!((mode, replay), ("record", false) | ("diff", true)),
        "invalid Kotlin worker mode"
    );
    let work = dir.canonical()?.join(WORK_DIR);
    let support = work.join("kotlin-worker-support");
    std::fs::create_dir_all(&support)?;
    let json = support.join("PythonAnythingJson.java");
    let driver = support.join("PythonAnythingDriver.java");
    std::fs::write(&json, kt::JSON_JAVA)?;
    std::fs::write(&driver, kt::py_driver(m, replay)?)?;
    let classes = work.join(if replay {
        "kotlin-python"
    } else {
        "kotlin-worker-original"
    });
    if classes.exists() {
        std::fs::remove_dir_all(&classes)?;
    }
    std::fs::create_dir_all(&classes)?;
    let mut sources = vec![json, driver];
    let mut classpath = vec![classes.clone()];
    let mut cmd = isolated("java");
    if replay {
        // Explicit allow-list: never discover files or add the original jar.
        let staged = dir.canonical()?;
        sources.extend(crate::py_worker::loader_paths(m).map(|path| staged.join(path)));
        let py = crate::harness_py::python()?;
        let interpreter = if Path::new(&py).is_absolute() {
            PathBuf::from(py)
        } else {
            crate::process::find_on_path(&py, &std::env::var_os("PATH").unwrap_or_default(), None)
                .context("cannot find Python for Kotlin worker")?
        };
        let mut property = OsString::from("-Dpython-anything.worker=");
        property.push(staged.join(crate::py_worker::WORKER));
        cmd.env("PYTHON_ANYTHING_PYTHON", interpreter).arg(property);
    } else {
        let root = m.root.canonical()?;
        let source = root.join(&m.exports[0].file).canonical()?;
        anyhow::ensure!(
            source.starts_with(&root),
            "Kotlin source outside the unit root"
        );
        let jar = classes.join("original.jar");
        run(
            worker_compiler()?
                .arg("-include-runtime")
                .arg("-d")
                .arg(&jar)
                .arg(source),
            "kotlinc (Kotlin worker original)",
        )?;
        classpath.push(jar);
    }
    let cp = std::env::join_paths(classpath)?;
    run(
        isolated("javac")
            .args(["-proc:none", "-implicit:none", "-encoding", "UTF-8", "-cp"])
            .arg(&cp)
            .arg("-d")
            .arg(&classes)
            .args(sources),
        "javac (Kotlin worker driver)",
    )?;
    // The checked descriptor is embedded in the driver; no mutable lookup map.
    cmd.args(["-XX:-UsePerfData", "-Dfile.encoding=UTF-8", "-cp"])
        .arg(cp)
        .arg("pythonanything.PythonAnythingDriver")
        .arg(mode)
        .arg("unused")
        .arg(cases)
        .arg(out)
        .arg("0");
    Ok(cmd)
}

fn driver_command(
    crate_dir: &Path,
    m: &Manifest,
    mode: &str,
    cases: &Path,
    out: &Path,
    min_ms: u64,
    rust: bool,
) -> Result<Command> {
    if m.kind == Kind::PyWorker {
        return worker_command(crate_dir, m, mode, cases, out, rust);
    }
    let cp = compile(crate_dir, m, rust)?;
    let work = crate_dir.join(WORK_DIR);
    let targets = work.join("targets.json");
    std::fs::write(&targets, crate::codegen_kotlin::targets(m).to_string())?;
    let mut cmd = Command::new("java");
    cmd.arg("-XX:-UsePerfData");
    cmd.arg("-Dfile.encoding=UTF-8");
    if m.messages {
        cmd.arg("-Dpython-anything.messages=true");
    }
    if m.ignore_key_order {
        cmd.arg("-Dpython-anything.keyorder=sort");
    }
    if rust {
        let lib = crate::harness_c::built_library(crate_dir, m)?;
        cmd.arg(format!(
            "-Dpython-anything.lib.{}={}",
            m.lib_name(),
            lib.canonical()?.display()
        ));
    }
    cmd.arg("-cp")
        .arg(cp.value()?)
        .arg("pythonanything.PythonAnythingDriver")
        .arg(mode)
        .arg(&targets)
        .arg(cases)
        .arg(out)
        .arg(min_ms.to_string());
    Ok(cmd)
}

fn driver(
    crate_dir: &Path,
    m: &Manifest,
    mode: &str,
    cases: &Path,
    out: &Path,
    min_ms: u64,
    rust: bool,
) -> Result<()> {
    let mut cmd = driver_command(crate_dir, m, mode, cases, out, min_ms, rust)?;
    run(&mut cmd, &format!("java driver ({mode})"))
}

pub fn record(
    crate_dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    if m.kind == Kind::PyWorker {
        crate::codegen_kotlin::py_check(m)?;
        anyhow::ensure!(
            cases.iter().all(|c| c["fn"] == m.exports[0].name
                && c["args"].as_array().is_some_and(|args| boxed(args))
                && c.get("kwargs").is_none()),
            "Kotlin worker requires one signed 32-bit integer or null"
        );
    }
    std::fs::create_dir_all(crate_dir.join(WORK_DIR))?;
    let out = crate_dir.join(CASES);
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    crate::harness::record_cases(
        cases,
        &crate_dir.join(WORK_DIR),
        &out,
        "java driver (record)",
        sandbox,
        |inputs, part| driver_command(crate_dir, m, "record", inputs, part, 0, false),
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
    let out = crate::harness::fresh_result(crate_dir, "diff")?;
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    if m.kind == Kind::PyWorker {
        crate::codegen_kotlin::py_check(m)?;
        crate::py_worker::ensure_built(crate_dir, m)?;
        let staged = crate::py_worker::stage(crate_dir, m)?;
        let result = driver(&staged, m, "diff", &cases, &out, 0, true);
        let _ = std::fs::remove_dir_all(staged);
        result?;
    } else {
        driver(crate_dir, m, "diff", &cases, &out, 0, true)?;
    }
    crate::harness::read_result(crate_dir, &out, "Kotlin driver (diff)")
}

pub fn bench(crate_dir: &Path, m: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    anyhow::ensure!(
        m.kind != Kind::PyWorker,
        "Kotlin worker does not support JNI benchmarks"
    );
    let cases = crate_dir.join(CASES);
    if !cases.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    let _lock = crate::harness_c::driver_lock(crate_dir)?;
    let mut timings = Vec::new();
    for rust in [false, true] {
        let out = crate_dir.join(WORK_DIR).join(if rust {
            "bench-rust.json"
        } else {
            "bench-original.json"
        });
        timings.push(crate::harness_c::timings(&out, || {
            driver(crate_dir, m, "bench", &cases, &out, min_ms, rust)
        })?);
    }
    Ok(crate::harness::bench_rows(m, &timings[0], &timings[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"package units

object IntStep {
    @JvmStatic
    fun increment(value: Int?): Int? = value?.plus(1)
}
"#;

    fn worker(root: &Path, source: &str) -> Manifest {
        Manifest {
            schema: String::new(),
            root: root.to_path_buf(),
            root_written: None,
            unit: "units".into(),
            language: crate::lang::Lang::Kotlin,
            kind: Kind::PyWorker,
            crate_name: "intstep-py".into(),
            exports: crate::lang::kotlin::exports("units/IntStep.kt", source),
            classes: Vec::new(),
            js_only: Vec::new(),
            batches: Vec::new(),
            allocator: Default::default(),
            float_tolerance: None,
            ignore_key_order: false,
            messages: true,
            no_messages: false,
            end_state: None,
            domain: Default::default(),
            py_runtime: None,
        }
    }

    #[test]
    fn kotlin_worker_generates_signed_ints_and_accepts_only_explicit_nulls() {
        use serde_json::json;
        let fresh = worker_args(100, 7);
        assert!(fresh.iter().all(|v| boxed(v.as_array().unwrap())));
        assert_ne!(fresh, worker_args(100, 6));
        assert_eq!(fresh, worker_args(100, 7));
        for input in [
            json!([null]),
            json!([0]),
            json!([i32::MIN]),
            json!([i32::MAX]),
        ] {
            assert!(boxed(input.as_array().unwrap()));
        }
        for input in [
            json!([]),
            json!([null, 0]),
            json!([{"$undefined":true}]),
            json!([false]),
            json!([0.0]),
            json!([2_147_483_648_i64]),
            json!([-2_147_483_649_i64]),
        ] {
            assert!(!boxed(input.as_array().unwrap()));
        }
    }

    #[test]
    fn kotlin_worker_accepts_only_the_boxed_static_descriptor() {
        use crate::codegen_kotlin as kt;
        let root = Path::new(".");
        let mut m = worker(root, SOURCE);
        kt::py_check(&m).unwrap();
        assert_eq!(kt::wrapper_path(&m), "kotlin/units/IntStep.java");
        assert!(kt::py_wrapper(&m).contains("static Integer increment(Integer value)"));
        assert!(!kt::py_transport().contains("JvmWorker"));
        assert!(
            !crate::py_worker::runtime(&m)
                .digests
                .contains_key(crate::py_worker::JVM_TRANSPORT)
        );
        for bad in [
            SOURCE.replace("@JvmStatic", ""),
            SOURCE.replace("value: Int?", "value: Int"),
            SOURCE.replace("): Int?", "): Int"),
            SOURCE
                .replace("@JvmStatic", "@JvmStatic @JvmOverloads")
                .replace("value: Int?", "value: Int? = null"),
            "package units\nfun increment(value: Int?): Int? = value?.plus(1)\n".to_owned(),
        ] {
            assert!(kt::py_check(&worker(root, &bad)).is_err(), "{bad}");
        }
        m.exports[0].params[0].default = Some("null".into());
        assert!(kt::py_check(&m).is_err());
        m.exports[0].params[0].default = None;
        m.exports[0].file = "../IntStep.kt".into();
        assert!(kt::py_check(&m).is_err());
        let mut m = worker(root, SOURCE);
        m.exports.push(m.exports[0].clone());
        assert!(kt::py_check(&m).is_err());
        let mut m = worker(root, SOURCE);
        m.kind = Kind::Ffi;
        assert!(kt::py_check(&m).is_err());
    }

    #[test]
    fn kotlin_worker_replays_null_zero_and_wrapped_int_without_the_original_jar() -> Result<()> {
        use crate::codegen_kotlin as kt;
        use serde_json::json;
        use std::fs;
        for tools in [
            &["kotlinc"][..],
            &["java"][..],
            &["javac"][..],
            &["python3", "python"][..],
        ] {
            if !tools.iter().any(|name| match *name {
                "kotlinc" if cfg!(windows) => worker_compiler_ready(),
                name => crate::setup::on_path(name),
            }) {
                let required = std::env::var("PYTHON_ANYTHING_REQUIRE").unwrap_or_default();
                anyhow::ensure!(
                    !required.split(',').any(|name| tools.contains(&name.trim())),
                    "missing required runtime: {tools:?}"
                );
                eprintln!("skipped: {tools:?} unavailable");
                return Ok(());
            }
        }
        let root = crate::app::temp_dir("kotlin-worker-source")?;
        let dir = crate::app::temp_dir("kotlin-worker-port")?;
        let mut m = worker(&root, SOURCE);
        kt::py_check(&m)?;
        m.py_runtime = Some(crate::py_worker::runtime(&m));
        fs::create_dir_all(root.join("units"))?;
        fs::write(root.join("units/IntStep.kt"), SOURCE)?;
        let inputs = [None, Some(0), Some(-1), Some(i32::MAX), Some(i32::MIN)]
            .map(|arg| json!({"fn":"increment","args":[arg]}));
        let path = record(&dir, &m, &inputs, None)?;
        let text = fs::read_to_string(&path)?;
        let rows: Vec<Value> = text
            .lines()
            .map(serde_json::from_str)
            .collect::<serde_json::Result<_>>()?;
        let expected = [None, Some(1), Some(0), Some(i32::MIN), Some(i32::MIN + 1)];
        assert_eq!(rows.len(), expected.len());
        for ((row, input), output) in rows.iter().zip(inputs).zip(expected) {
            assert_eq!(row["args"], input["args"]);
            assert_eq!(row.get("ok"), Some(&json!(output)));
            assert_eq!(row["post"], true);
        }
        // Neither the source nor its fat jar exists when the Python port runs.
        fs::remove_dir_all(root)?;
        fs::remove_dir_all(dir.join(WORK_DIR).join("kotlin-worker-original"))?;
        crate::py_worker::refresh(&dir, &m)?;
        let port = dir.join("intstep_py/port.py");
        fs::write(
            &port,
            r#"import sys
def increment(value):
    assert sys.flags.isolated and sys.flags.no_site
    if value is None:
        return None
    return (value + 1 + 2**31) % 2**32 - 2**31
"#,
        )?;
        let good = diff(&dir, &m)?;
        assert_eq!((good.passed, good.failed), (5, 0), "{:?}", good.mismatches);

        fs::write(
            &port,
            r#"def increment(value):
    if value is None: return 0
    if value == 0: return None
    if value == -1: return False
    return value + 1
"#,
        )?;
        let wrong = diff(&dir, &m)?;
        assert_eq!(
            (wrong.passed, wrong.failed),
            (1, 4),
            "{:?}",
            wrong.mismatches
        );
        assert_eq!(wrong.mismatches[0]["actual"], json!({"ok":0}));
        assert_eq!(wrong.mismatches[1]["actual"], json!({"ok":null}));
        for mismatch in &wrong.mismatches[2..] {
            assert_eq!(mismatch["actual"]["failure"], "bridge");
        }
        fs::write(&port, "raise ImportError('missing dependency')\n")?;
        let failed = diff(&dir, &m)?;
        assert_eq!((failed.passed, failed.failed), (0, 5));
        assert!(
            failed
                .mismatches
                .iter()
                .all(|row| row["actual"]["failure"] == "import")
        );
        fs::write(dir.join(kt::TRANSPORT), "changed")?;
        assert!(
            diff(&dir, &m)
                .unwrap_err()
                .to_string()
                .contains("stale Kotlin worker files")
        );
        assert_eq!(fs::read_to_string(path)?, text);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn needs_android_sdk_cases() {
        let dir = crate::app::temp_dir("kotlin-android-sdk").unwrap();

        // A file under src/androidTest/ is true even with no imports
        let android_test_dir = dir.join("src").join("androidTest");
        std::fs::create_dir_all(&android_test_dir).unwrap();
        let test_file = android_test_dir.join("EmptyTest.kt");
        std::fs::write(&test_file, "class EmptyTest\n").unwrap();
        assert!(needs_android_sdk(&test_file));

        // import androidx.core.Foo is true
        let androidx_file = dir.join("AndroidX.kt");
        std::fs::write(
            &androidx_file,
            "package com.example\nimport androidx.core.Foo\n",
        )
        .unwrap();
        assert!(needs_android_sdk(&androidx_file));

        // Indented import android.os.Bundle is true
        let indented_file = dir.join("Indented.kt");
        std::fs::write(
            &indented_file,
            "package com.example\n    import android.os.Bundle\n",
        )
        .unwrap();
        assert!(needs_android_sdk(&indented_file));

        // import com.google.android. is true
        let gms_file = dir.join("Gms.kt");
        std::fs::write(
            &gms_file,
            "package com.example\nimport com.google.android.material.button.MaterialButton\n",
        )
        .unwrap();
        assert!(needs_android_sdk(&gms_file));

        // import kotlin.math.abs is false
        let kotlin_file = dir.join("Math.kt");
        std::fs::write(
            &kotlin_file,
            "package com.example\nimport kotlin.math.abs\n\nfun f(x: Int) = abs(x)\n",
        )
        .unwrap();
        assert!(!needs_android_sdk(&kotlin_file));

        // A comment that mentions import android. mid-line is false
        let comment_file = dir.join("Comment.kt");
        std::fs::write(
            &comment_file,
            "package com.example\n// note: do not import android.os.Bundle\n/* another import android.widget */\n",
        )
        .unwrap();
        assert!(!needs_android_sdk(&comment_file));

        // A path that does not exist is false
        let nonexistent = dir.join("does_not_exist.kt");
        assert!(!needs_android_sdk(&nonexistent));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
