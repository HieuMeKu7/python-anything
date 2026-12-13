//! The Java side of record, build, diff and bench. A generated driver calls the unit's static
//! methods by reflection: compiled with the original sources to record, and with the JNI
//! wrapper classes over the Rust library to diff. A Python worker replays
//! separately: no JNI library, original classes or ambient classpath.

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
    crate::walk::builder(dir)
        .require_git(false)
        .build()
        .flatten()
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|e| e == "java"))
        .collect()
}

/// Compiles the driver with the original sources (`rust: false`) or the wrapper classes.
fn compile(crate_dir: &Path, m: &Manifest, rust: bool) -> Result<PathBuf> {
    let work = crate_dir.canonical()?.join(WORK_DIR);
    let worker = m.kind == Kind::PyWorker;
    let driver = if worker {
        anyhow::ensure!(!cfg!(windows), "the Java worker needs a Unix host");
        crate::codegen_java::py_driver(m, rust)?
    } else {
        crate::codegen_java::DRIVER_JAVA.to_owned()
    };
    let support = work.join(if worker {
        "java-worker-support"
    } else {
        "java-support/python-anything"
    });
    std::fs::create_dir_all(&support)?;
    std::fs::write(
        support.join("PythonAnythingJson.java"),
        crate::codegen_java::JSON_JAVA,
    )?;
    std::fs::write(support.join("PythonAnythingDriver.java"), driver)?;
    let classes = work.join(if worker && rust {
        "java-python"
    } else if rust {
        "java-rust"
    } else {
        "java-original"
    });
    if classes.exists() {
        std::fs::remove_dir_all(&classes)?;
    }
    std::fs::create_dir_all(&classes)?;
    let mut sources = if worker {
        vec![
            support.join("PythonAnythingJson.java"),
            support.join("PythonAnythingDriver.java"),
        ]
    } else {
        java_files(&work.join("java-support"))
    };
    if worker && rust {
        let staged = crate_dir.canonical()?;
        sources.extend(crate::py_worker::loader_paths(m).map(|path| staged.join(path)));
    } else if worker {
        // A standalone source only. Never include a generated wrapper or an
        // unrelated class from an output directory under the source root.
        sources.push(m.root.join(&m.exports[0].file));
    } else if rust {
        sources.extend(
            java_files(&crate_dir.join("java"))
                .into_iter()
                .filter(|p| !p.ends_with("pythonanything/PythonAnythingJson.java")),
        );
    } else {
        // The whole source tree: the unit's classes may use others from the same module.
        let ws = crate::lang::java::discover(&m.root)?;
        sources.extend(
            ws.files
                .iter()
                .filter(|f| f.kind == crate::ts::discover::FileKind::Source)
                .map(|f| m.root.join(&f.path)),
        );
    }
    let mut javac = Command::new("javac");
    javac.args(["-J-Dfile.encoding=UTF-8", "-encoding", "UTF-8", "-nowarn"]);
    let user = user_classpath();
    if worker {
        isolated_java(&mut javac);
        javac
            .args(["-proc:none", "-implicit:none", "-cp"])
            .arg(&classes);
    } else if !user.is_empty() {
        javac.arg("-cp").arg(std::env::join_paths(user)?);
    }
    // The sources go in an argument file: a mid-size project's paths on the command line pass
    // Windows' 32,767-character limit (os error 206).
    let argfile = classes.with_extension("javac-sources");
    std::fs::write(&argfile, javac_argfile(&sources))?;
    let mut at = std::ffi::OsString::from("@");
    at.push(&argfile);
    run(
        javac.arg("-d").arg(&classes).arg(at),
        if rust {
            "javac (driver and wrapper classes)"
        } else {
            "javac (driver and original sources)"
        },
    )
    .map_err(|e| {
        let text = format!("{e:#}");
        if !worker && missing_classes(&text) {
            anyhow::anyhow!(
                "{text}\n\nThe sources use classes from outside their tree (a library or another \
                 module). Set CLASSPATH to the jars and class folders the project builds against \
                 and run again: javac and the driver both read it."
            )
        } else {
            e
        }
    })?;
    Ok(classes)
}

/// An argument file for javac naming `sources`, one per line. Each path is quoted, so a space
/// in it stays part of it, and inside quotes javac reads `\` as an escape (`C:\src\tdir` would
/// hold a tab), so a backslash and a quote are escaped.
fn javac_argfile(sources: &[PathBuf]) -> String {
    let mut out = String::new();
    for p in sources {
        let path = p.to_string_lossy();
        out.push('"');
        out.push_str(&path.replace('\\', "\\\\").replace('"', "\\\""));
        out.push_str("\"\n");
    }
    out
}

/// Whether javac failed on types it could not find, as a Gradle or Maven module compiled
/// without its dependencies does.
fn missing_classes(javac: &str) -> bool {
    javac.lines().any(|l| {
        l.contains(": error: cannot find symbol")
            || (l.contains(": error: package ") && l.ends_with(" does not exist"))
    })
}

/// The CLASSPATH variable's entries, which `-cp` would otherwise replace. Made absolute, since
/// javac and java run in a scratch folder; a `lib/*` entry keeps its `*`.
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

// Neither injected VM options nor CLASSPATH may add original classes to replay.
fn isolated_java(cmd: &mut Command) {
    for key in [
        "CLASSPATH",
        "_JAVA_OPTIONS",
        "JAVA_TOOL_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
    ] {
        cmd.env_remove(key);
    }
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

/// Java class files for a dexed on-device run: support driver plus either the original Java
/// sources (`rust: false`) or the generated JNI wrappers (`rust: true`).
pub(crate) fn android_classes(crate_dir: &Path, m: &Manifest, rust: bool) -> Result<Vec<PathBuf>> {
    anyhow::ensure!(m.kind != Kind::PyWorker, "Java worker replay is host-only");
    let classes = compile(crate_dir, m, rust)?;
    Ok(crate::walk::builder(&classes)
        .require_git(false)
        .build()
        .flatten()
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|e| e == "class"))
        .collect())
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
    let classes = compile(crate_dir, m, rust)?;
    let mut classpath = vec![classes];
    let worker = m.kind == Kind::PyWorker;
    if !worker {
        if rust {
            classpath.push(compile(crate_dir, m, false)?);
        }
        classpath.extend(user_classpath());
    }
    let classpath = std::env::join_paths(classpath)?;
    let work = crate_dir.join(WORK_DIR);
    let targets = work.join("targets.json");
    std::fs::write(&targets, crate::codegen_java::targets(m).to_string())?;
    let mut cmd = Command::new("java");
    cmd.arg("-Dfile.encoding=UTF-8");
    if m.messages {
        cmd.arg("-Dpython-anything.messages=true");
    }
    if m.ignore_key_order {
        cmd.arg("-Dpython-anything.keyorder=sort");
    }
    if worker {
        isolated_java(&mut cmd);
        if rust {
            let py = crate::harness_py::python()?;
            let interpreter = if Path::new(&py).is_absolute() {
                PathBuf::from(py)
            } else {
                crate::process::find_on_path(
                    &py,
                    &std::env::var_os("PATH").unwrap_or_default(),
                    None,
                )
                .context("cannot find Python for Java worker")?
            };
            let path = crate_dir.join(crate::py_worker::WORKER).canonical()?;
            let mut option = std::ffi::OsString::from("-Dpython-anything.worker=");
            option.push(path);
            cmd.env("PYTHON_ANYTHING_PYTHON", interpreter).arg(option);
        }
    } else if rust {
        let lib = crate::harness_c::built_library(crate_dir, m)?;
        cmd.arg(format!(
            "-Dpython-anything.lib.{}={}",
            m.lib_name(),
            lib.canonical()?.display()
        ));
    }
    cmd.arg("-cp")
        .arg(&classpath)
        .arg("pythonanything.PythonAnythingDriver")
        .arg(mode)
        .arg(&targets)
        .arg(cases)
        .arg(out)
        .arg(min_ms.to_string());
    Ok(cmd)
}

pub fn record(
    crate_dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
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
        crate::codegen_java::py_check(m)?;
        crate::py_worker::ensure_built(crate_dir, m)?;
        let staged = crate::py_worker::stage(crate_dir, m)?;
        let result = (|| -> Result<()> {
            // Verify the bytes javac and Python will actually read, including
            // the transport. A self-edited manifest cannot authorize changes.
            let expected = crate::py_worker::runtime(m);
            anyhow::ensure!(
                m.py_runtime.as_ref() == Some(&expected)
                    && expected
                        .digests
                        .iter()
                        .all(|(path, digest)| std::fs::read_to_string(staged.join(path))
                            .is_ok_and(|s| crate::py_worker::digest(
                                s.replace("\r\n", "\n").as_bytes()
                            ) == *digest)),
                "stale Java worker files; refresh the bridge"
            );
            driver(&staged, m, "diff", &cases, &out, 0, true)
        })();
        let _ = std::fs::remove_dir_all(staged);
        result?;
    } else {
        driver(crate_dir, m, "diff", &cases, &out, 0, true)?;
    }
    crate::harness::read_result(crate_dir, &out, "Java driver (diff)")
}

pub fn bench(crate_dir: &Path, m: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    anyhow::ensure!(
        m.kind != Kind::PyWorker,
        "Java worker does not support JNI benchmarks"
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

    const SOURCE: &str = r#"package units;

public final class TextUnits {
    public static int width(String text) {
        if (text.isEmpty()) throw new IllegalArgumentException("empty text is not allowed");
        return text.length();
    }
    public static int firstUnit(String text) { return text.charAt(0); }
}
"#;

    fn worker(root: &Path, source: &str) -> Manifest {
        Manifest {
            schema: String::new(),
            root: root.to_path_buf(),
            root_written: None,
            unit: "units/TextUnits.java".into(),
            language: crate::lang::Lang::Java,
            kind: Kind::PyWorker,
            crate_name: "units-py".into(),
            exports: crate::lang::java::exports("units/TextUnits.java", source),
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
    fn java_worker_rejects_ambiguous_names_and_mismatched_types() {
        use crate::codegen_java::{py_check, wrapper_path};
        let root = Path::new(".");
        let mut m = worker(root, SOURCE);
        py_check(&m).unwrap();
        assert_eq!(wrapper_path(&m), "java/units/TextUnits.java");
        for invalid in [
            SOURCE.replace("firstUnit(", "width("),
            SOURCE.replace(
                "int firstUnit",
                "int firstUnit(String x){ return 0; } public static int first_unit",
            ),
            SOURCE.replace("int width", "Integer width"),
            SOURCE.replace("String text", "String... text"),
        ] {
            assert!(py_check(&worker(root, &invalid)).is_err(), "{invalid}");
        }
        m.exports[0].prototype = None;
        assert!(py_check(&m).is_err());
        let mut m = worker(root, SOURCE);
        m.crate_name = "../units".into();
        assert!(py_check(&m).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn java_worker_replays_utf16_and_keeps_worker_failures_distinct() -> Result<()> {
        use crate::codegen_java::wrapper_path;
        use serde_json::json;
        use std::fs;
        for tools in [&["java"][..], &["javac"][..], &["python3", "python"][..]] {
            if !tools.iter().any(|t| crate::setup::on_path(t)) {
                let required = std::env::var("PYTHON_ANYTHING_REQUIRE").unwrap_or_default();
                anyhow::ensure!(
                    !required.split(',').any(|name| tools.contains(&name.trim())),
                    "missing required runtime: {tools:?}"
                );
                eprintln!("skipped: {tools:?} unavailable");
                return Ok(());
            }
        }
        let root = crate::app::temp_dir("java-worker-source")?;
        let dir = crate::app::temp_dir("java-worker-port")?;
        let m = worker(&root, SOURCE);
        fs::create_dir_all(root.join("units"))?;
        fs::write(root.join(&m.unit), SOURCE)?;
        let inputs = [
            json!({"fn":"width","args":["abc"]}),
            json!({"fn":"width","args":["😀"]}),
            json!({"fn":"width","args":["A😀Z"]}),
            json!({"fn":"width","args":[{"$utf16":[55296]}]}),
            json!({"fn":"width","args":[{"$utf16":[56320]}]}),
            json!({"fn":"width","args":[""]}),
            json!({"fn":"firstUnit","args":[{"$utf16":[55296]}]}),
            json!({"fn":"firstUnit","args":[{"$utf16":[56320]}]}),
        ];
        let cases = record(&dir, &m, &inputs, None)?;
        let original = fs::read_to_string(&cases)?;
        let rows: Vec<Value> = original
            .lines()
            .map(serde_json::from_str)
            .collect::<serde_json::Result<_>>()?;
        assert_eq!(rows.len(), 8);
        for (i, n) in [
            (0, 3),
            (1, 2),
            (2, 4),
            (3, 1),
            (4, 1),
            (6, 55296),
            (7, 56320),
        ] {
            assert_eq!(rows[i]["ok"], n);
        }
        assert_eq!(rows[5]["error_type"], "IllegalArgumentException");
        assert_eq!(rows[5]["error"], "empty text is not allowed");

        // Even a stale, previously valid descriptor must not silently pick a new overload.
        fs::write(
            root.join(&m.unit),
            SOURCE.replace(
                "int firstUnit",
                "int width(int x){ return x; } public static int firstUnit",
            ),
        )?;
        let input = dir.join("overload.json");
        fs::write(&input, serde_json::to_string(&inputs)?)?;
        let err = driver(&dir, &m, "record", &input, &dir.join("unused"), 0, false).unwrap_err();
        assert!(
            format!("{err:#}").contains("ambiguous or unsupported Java method: width"),
            "{err:#}"
        );
        // No source tree or compiled original exists for the replay to fall back to.
        fs::remove_dir_all(&root)?;
        fs::remove_dir_all(dir.join(WORK_DIR).join("java-original"))?;
        // Use the same pinned files as a real bridge, without restoring
        // either the source tree or the original classpath.
        crate::py_worker::refresh(&dir, &m)?;
        let mut m = m;
        m.py_runtime = Some(crate::py_worker::runtime(&m));
        let good = r#"import sys
class IllegalArgumentException(Exception): pass

def width(text):
    assert sys.flags.isolated and sys.flags.no_site
    if not text:
        raise IllegalArgumentException("empty text is not allowed")
    return len(text.encode("utf-16-le", "surrogatepass")) // 2

def first_unit(text):
    return ord(text)
"#;
        let replay = |port: &str| -> Result<DiffOutcome> {
            fs::write(dir.join("units_py/port.py"), port)?;
            super::diff(&dir, &m)
        };
        let ok = replay(good)?;
        assert_eq!(
            (ok.total, ok.passed, ok.failed),
            (8, 8, 0),
            "{:?}",
            ok.mismatches
        );
        let wrong = good.replace(
            r#"len(text.encode("utf-16-le", "surrogatepass")) // 2"#,
            "len(text)",
        );
        let diff = replay(&wrong)?;
        assert_eq!((diff.passed, diff.failed), (6, 2), "{:?}", diff.mismatches);
        let wrong_error = good
            .replace("raise IllegalArgumentException", "raise ValueError")
            .replace(
                "return ord(text)",
                r#"return True if ord(text) == 55296 else 2**31"#,
            );
        let diff = replay(&wrong_error)?;
        assert_eq!((diff.passed, diff.failed), (5, 3), "{:?}", diff.mismatches);
        assert_eq!(diff.mismatches[0]["actual"]["failure"], "port");
        assert_eq!(diff.mismatches[1]["actual"]["failure"], "bridge");
        assert_eq!(diff.mismatches[2]["actual"]["failure"], "bridge");
        let bad_import = replay("raise ImportError('unavailable')")?;
        assert_eq!((bad_import.passed, bad_import.failed), (0, 8));
        assert!(
            bad_import
                .mismatches
                .iter()
                .all(|mm| mm["actual"]["failure"] == "import")
        );
        fs::write(dir.join("units_py/port.py"), good)?;
        fs::write(dir.join(crate::py_worker::JVM_TRANSPORT), "stale")?;
        assert!(
            super::diff(&dir, &m)
                .unwrap_err()
                .to_string()
                .contains("stale Java worker files")
        );
        crate::py_worker::refresh(&dir, &m)?;
        fs::write(dir.join(wrapper_path(&m)), "stale")?;
        assert!(
            super::diff(&dir, &m)
                .unwrap_err()
                .to_string()
                .contains("stale Java worker files")
        );
        assert_eq!(fs::read_to_string(&cases)?, original);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn the_javac_argfile_quotes_and_escapes_each_path() {
        let sources = [
            PathBuf::from("src/a b/A.java"),
            PathBuf::from(r"C:\src\tdir\B.java"),
        ];
        assert_eq!(
            javac_argfile(&sources),
            "\"src/a b/A.java\"\n\"C:\\\\src\\\\tdir\\\\B.java\"\n"
        );
    }

    /// javac reads the file back as the paths written, a space and (on Windows) backslashes
    /// included: unescaped, `\t` in `tdir` would be a tab and the file not found.
    #[test]
    fn javac_compiles_the_sources_an_argfile_names() {
        if Command::new("javac").arg("-version").output().is_err() {
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "python-anything-javac-argfile-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("a b").join("tdir");
        std::fs::create_dir_all(&src).unwrap();
        let file = src.join("A.java");
        std::fs::write(&file, "public class A {}\n").unwrap();
        let argfile = root.join("sources");
        std::fs::write(&argfile, javac_argfile(&[file])).unwrap();
        let mut at = std::ffi::OsString::from("@");
        at.push(&argfile);
        let out = Command::new("javac")
            .arg("-d")
            .arg(root.join("out"))
            .arg(at)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(root.join("out").join("A.class").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_classes_spots_the_two_javac_errors_a_classpath_fixes() {
        assert!(missing_classes(
            "src/Text.java:3: error: cannot find symbol\n  symbol: class StringUtils\n1 error"
        ));
        assert!(missing_classes(
            "src/Text.java:1: error: package org.apache.commons.lang3 does not exist\nimport org.apache.commons.lang3.StringUtils;"
        ));
        assert!(!missing_classes(
            "src/Text.java:5: error: incompatible types: int cannot be converted to String\n1 error"
        ));
        assert!(!missing_classes(""));
    }

    #[test]
    fn java_files_finds_nested_java_files_without_git() {
        let dir = std::env::temp_dir().join(format!("ra-java-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("com").join("example")).unwrap();
        std::fs::write(dir.join("Text.java"), "class Text {}").unwrap();
        std::fs::write(dir.join("com/example/Util.java"), "class Util {}").unwrap();
        std::fs::write(dir.join("com/example/Other.kt"), "object Other").unwrap();
        let mut found: Vec<PathBuf> = java_files(&dir)
            .into_iter()
            .map(|p| p.strip_prefix(&dir).unwrap().to_path_buf())
            .collect();
        found.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            found,
            [
                Path::new("Text.java").to_path_buf(),
                Path::new("com").join("example").join("Util.java"),
            ]
        );
    }
}
