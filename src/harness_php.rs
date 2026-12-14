use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::bridge::{Kind, Manifest};
use crate::harness::{BenchRow, CASES, DiffOutcome};
use crate::lang::php;
use crate::ts::discover::FileKind;
use crate::walk::Canonical;

const WORK_DIR: &str = ".python-anything";

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let _scratch = crate::harness::scratch_cwd(cmd)?;
    let output = cmd.output().with_context(|| format!("running {what}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let tail: Vec<&str> = stderr
            .lines()
            .chain(stdout.lines())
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

fn project_types(m: &Manifest, ported: &HashSet<&str>) -> Result<BTreeMap<String, PathBuf>> {
    let mut types = BTreeMap::new();
    for file in php::discover(&m.root)?.files {
        if file.kind != FileKind::Source || ported.contains(file.path.as_str()) {
            continue;
        }
        let path = m.root.join(file.path);
        let source = std::fs::read(&path)
            .with_context(|| format!("reading PHP source {}", path.display()))?;
        for name in php::declared_types(&String::from_utf8_lossy(&source)) {
            types
                .entry(name.to_ascii_lowercase())
                .or_insert_with(|| path.clone());
        }
    }
    Ok(types)
}

// Keep the driver's call site fixed for PHP's own binding errors, whose text
// includes the absolute caller file and line. Only the worker target is staged.
enum Target<'a> {
    Original,
    Native,
    Worker(&'a Path),
}

fn driver_command(
    crate_dir: &Path,
    m: &Manifest,
    mode: &str,
    cases: &Path,
    out: &Path,
    min_ms: u64,
    target: Target<'_>,
) -> Result<Command> {
    let work = crate_dir.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let script = work.join("driver.php");
    std::fs::write(&script, crate::codegen_php::driver())?;
    let targets = work.join("targets.json");
    std::fs::write(&targets, crate::codegen_php::targets(m).to_string())?;
    let originals: Vec<&str> = m
        .exports
        .iter()
        .map(|f| f.file.as_str())
        .chain(m.js_only.iter().map(|j| j.file.as_str()))
        .collect();
    let mut cmd = Command::new("php");
    cmd.args(["-d", "memory_limit=-1", "-d", "display_errors=stderr"]);
    cmd.env_remove("PYTHON_ANYTHING_PHP_WRAPPER");
    if let Target::Worker(stage) = target {
        // No Composer files, project autoloader or native extension at replay:
        // a PHP function and its replacement cannot coexist in one process.
        let wrapper = stage
            .join(crate::codegen_php::wrapper_path(m))
            .canonical()?;
        let selected = crate::harness_py::python()?;
        let interpreter = if Path::new(&selected).is_absolute() {
            PathBuf::from(selected)
        } else {
            crate::process::find_on_path(
                &selected,
                &std::env::var_os("PATH").unwrap_or_default(),
                None,
            )
            .context("cannot find the Python interpreter for the PHP worker")?
        };
        // An absolute override may omit .exe. Pass the real file to proc_open.
        #[cfg(windows)]
        let interpreter = {
            let file = if interpreter.extension().is_none() && !interpreter.is_file() {
                interpreter.with_extension("exe")
            } else {
                interpreter
            };
            file.canonical()
                .context("resolving the PHP worker interpreter")?
        };
        cmd.args(["-d", "ffi.enable=0"])
            .env_remove("PYTHON_ANYTHING_PHP_AUTOLOAD")
            .env_remove("PYTHON_ANYTHING_PHP_PORTED")
            .env_remove("PYTHON_ANYTHING_PHP_CLASSMAP")
            .env("PYTHON_ANYTHING_PHP_WRAPPER", &wrapper)
            .env("PYTHON_ANYTHING_PYTHON", interpreter)
            .arg(&script)
            .arg(mode)
            .arg(&targets)
            .arg(cases)
            .arg(out)
            .arg(min_ms.to_string())
            .arg(wrapper);
        return Ok(cmd);
    }
    // The unit's own files are loaded from `$argv`; every other class of the project resolves
    // through this class map, in both modes: PHP finds a class the unit calls no other way, and
    // without it `record` records "Class not found" as if it were the original's behavior.
    let rust = matches!(target, Target::Native);
    let ported: HashSet<&str> = originals.iter().copied().collect();
    let types = project_types(m, &ported)?;
    let classmap = work.join(if rust {
        "php-classes.json"
    } else {
        "php-classes-original.json"
    });
    std::fs::write(&classmap, serde_json::to_vec(&types)?)?;
    cmd.env("PYTHON_ANYTHING_PHP_CLASSMAP", classmap);
    let autoload = m.root.join("vendor/autoload.php");
    if autoload.is_file() {
        cmd.env("PYTHON_ANYTHING_PHP_AUTOLOAD", autoload);
    } else {
        cmd.env_remove("PYTHON_ANYTHING_PHP_AUTOLOAD");
    }
    let files = if rust {
        let ported: Vec<_> = m.exports.iter().map(|f| m.root.join(&f.file)).collect();
        cmd.args(["-d", "ffi.enable=1"]).env(
            "PYTHON_ANYTHING_PHP_PORTED",
            serde_json::to_string(&ported)?,
        );
        vec![
            crate_dir
                .join(crate::codegen_php::wrapper_path(m))
                .canonical()?,
        ]
    } else {
        cmd.env_remove("PYTHON_ANYTHING_PHP_PORTED");
        let mut files: Vec<_> = originals.iter().map(|file| m.root.join(file)).collect();
        files.sort();
        files.dedup();
        files
    };
    cmd.arg(&script)
        .arg(mode)
        .arg(&targets)
        .arg(cases)
        .arg(out)
        .arg(min_ms.to_string())
        .args(files);
    Ok(cmd)
}

fn driver(
    crate_dir: &Path,
    m: &Manifest,
    mode: &str,
    cases: &Path,
    out: &Path,
    min_ms: u64,
    target: Target<'_>,
) -> Result<()> {
    let mut cmd = driver_command(crate_dir, m, mode, cases, out, min_ms, target)?;
    crate::harness::pass_error_text(&mut cmd, m);
    run(&mut cmd, &format!("php driver ({mode})"))
}

pub fn record(
    crate_dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    let out = crate_dir.join(CASES);
    let pending = crate_dir.join(WORK_DIR).join("recording.jsonl");
    crate::harness::record_cases(
        cases,
        &crate_dir.join(WORK_DIR),
        &pending,
        "php driver (record)",
        sandbox,
        |inputs, part| driver_command(crate_dir, m, "record", inputs, part, 0, Target::Original),
    )?;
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
            "cannot encode recorded result for {name}: no case could be written as JSON \
             (a binary string result?); kept the previous {CASES}"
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
    .map(|n| crate_dir.join("php").join(n))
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
        for f in &m.exports {
            if let Some(why) = crate::codegen_php::py_reason(f) {
                bail!("unsupported PHP worker export {}: {why}", f.name);
            }
        }
        crate::py_worker::ensure_built(crate_dir, m)?;
        let out = crate::harness::fresh_result(crate_dir, "diff")?;
        let staged = crate::py_worker::stage(crate_dir, m)?;
        let run = driver(
            crate_dir,
            m,
            "diff",
            &cases,
            &out,
            0,
            Target::Worker(&staged),
        );
        let _ = std::fs::remove_dir_all(&staged);
        run?;
        return crate::harness::read_result(crate_dir, &out, "PHP worker (diff)");
    }
    if built_file(crate_dir, m).is_none() {
        bail!(
            "no built library in {} (run `python-anything build {}` first)",
            crate_dir.join("php").display(),
            crate::app::cli_path(crate_dir)
        );
    }
    let out = crate::harness::fresh_result(crate_dir, "diff")?;
    driver(crate_dir, m, "diff", &cases, &out, 0, Target::Native)?;
    crate::harness::read_result(crate_dir, &out, "php driver (diff)")
}

pub fn bench(crate_dir: &Path, m: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    if m.kind == Kind::PyWorker {
        bail!("bench is not available for a PHP py-worker port");
    }
    let cases = need_cases(crate_dir)?;
    let mut timings = Vec::new();
    for rust in [false, true] {
        let out = crate_dir.join(WORK_DIR).join(if rust {
            "bench-rust.json"
        } else {
            "bench-original.json"
        });
        timings.push(crate::harness_c::timings(&out, || {
            driver(
                crate_dir,
                m,
                "bench",
                &cases,
                &out,
                min_ms,
                if rust {
                    Target::Native
                } else {
                    Target::Original
                },
            )
        })?);
    }
    Ok(crate::harness::bench_rows(m, &timings[0], &timings[1]))
}

pub fn build(crate_dir: &Path, m: &Manifest) -> Result<PathBuf> {
    let started = std::time::SystemTime::now();
    let lib = crate::harness_c::build(crate_dir, m)?;
    let name = lib.file_name().context("library has no file name")?;
    std::fs::create_dir_all(crate_dir.join("php"))?;
    let target = crate_dir.join("php").join(name);
    crate::harness::install_dated(&lib, &target, crate_dir, started)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    const SEP: &str = "\\";

    fn manifest(root: &Path) -> Manifest {
        Manifest {
            schema: String::new(),
            root: root.to_path_buf(),
            root_written: None,
            unit: "src/Text.php".into(),
            language: Lang::Php,
            kind: crate::bridge::Kind::Ffi,
            crate_name: "text-tools".into(),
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

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn php_worker_cannot_count_a_transport_failure_as_a_recorded_exception() {
        for tools in [&["php"][..], &["python3", "python"][..]] {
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
        let root = crate::app::temp_dir("php-worker-source").unwrap();
        let stage = crate::app::temp_dir("php-worker-stage").unwrap();
        let source = r#"<?php
            namespace PythonAnything { final class PhpWorkerFailure extends \Error {} }
            namespace App {
                function measure(?int $n, int $step=1, int $factor=2): int {
                    if ($n === -1) throw new \PythonAnything\PhpWorkerFailure('RuntimeError: same');
                    if ($n === -2) throw new \InvalidArgumentException('Rust panic: expected');
                    return (($n ?? 0) + $step) * $factor;
                }
            }
        "#;
        let mut m = manifest(&root);
        m.kind = Kind::PyWorker;
        m.messages = true;
        m.exports = php::exports(&m.unit, source);
        crate::codegen_php::py_source(&mut m.exports, source);
        assert_eq!(m.exports.len(), 1);
        assert!(crate::codegen_php::py_reason(&m.exports[0]).is_none());
        write(&root, &m.unit, source);
        // Composer is needed by original PHP. Replay must not load it again.
        write(
            &root,
            "vendor/autoload.php",
            r#"<?php require_once __DIR__ . '/../src/Text.php';"#,
        );
        write(
            &root,
            "inputs.json",
            r#"[
            {"fn":"measure","args":[null,{"$undefined":true},3]},
            {"fn":"measure","args":[-1]},
            {"fn":"measure","args":[-2]},
            {"fn":"measure","args":[[]]}
        ]"#,
        );
        let cases = root.join(CASES);
        driver(
            &root,
            &m,
            "record",
            &root.join("inputs.json"),
            &cases,
            0,
            Target::Original,
        )
        .unwrap();
        let evidence = std::fs::read(&cases).unwrap();
        let pkg = crate::py_worker::package(&m);
        write(
            &stage,
            &crate::codegen_php::wrapper_path(&m),
            &crate::codegen_php::py_wrapper(&m),
        );
        write(
            &stage,
            crate::py_worker::WORKER,
            &crate::codegen_php::py_worker(&m),
        );
        write(
            &stage,
            &format!("{pkg}/_pyjs/__init__.py"),
            crate::py_worker::PYJS_INIT,
        );
        write(
            &stage,
            &format!("{pkg}/port.py"),
            r#"import sys
def measure(n, step, factor):
    assert sys.flags.isolated and sys.flags.no_site
    if n == -1:
        raise RuntimeError('same')
    if n == -2:
        raise ValueError('Rust panic: expected')
    return ((n or 0) + step) * factor
"#,
        );
        let verdict = root.join("verdict.json");
        driver(
            &root,
            &m,
            "diff",
            &cases,
            &verdict,
            0,
            Target::Worker(&stage),
        )
        .unwrap();
        let result: Value = serde_json::from_slice(&std::fs::read(verdict).unwrap()).unwrap();
        assert_eq!(result["total"], 4);
        assert_eq!(result["passed"], 3, "{result}");
        assert_eq!(result["mismatches"][0]["actual"]["failure"], "port");
        assert_eq!(std::fs::read(&cases).unwrap(), evidence);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(stage);
    }

    #[test]
    fn names_are_lower_cased_and_the_ported_file_is_left_out() {
        let root = crate::app::temp_dir("php-types-a").unwrap();
        write(&root, "src/Text.php", "<?php\nclass TextTools {}\n");
        write(
            &root,
            "src/Shapes.php",
            "<?php\ninterface Drawable {}\ntrait HasArea {}\nclass Circle {}\n",
        );
        let ported: HashSet<&str> = HashSet::from(["src/Text.php"]);
        let got = project_types(&manifest(&root), &ported);
        std::fs::remove_dir_all(&root).ok();
        let got = got.unwrap();
        let names: Vec<&str> = got.keys().map(String::as_str).collect();
        assert_eq!(names, ["circle", "drawable", "hasarea"]);
        for path in got.values() {
            assert_eq!(path, &root.join("src/Shapes.php"));
        }
    }

    #[test]
    fn nothing_ported_keeps_every_file() {
        let root = crate::app::temp_dir("php-types-b").unwrap();
        write(&root, "src/Text.php", "<?php\nclass TextTools {}\n");
        write(&root, "src/Shapes.php", "<?php\nclass Circle {}\n");
        let got = project_types(&manifest(&root), &HashSet::new());
        std::fs::remove_dir_all(&root).ok();
        let got = got.unwrap();
        assert_eq!(got["texttools"], root.join("src/Text.php"));
        assert_eq!(got["circle"], root.join("src/Shapes.php"));
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn namespaced_names_are_kept_whole_and_lower_cased() {
        let root = crate::app::temp_dir("php-types-c").unwrap();
        write(
            &root,
            "src/Text.php",
            "<?php\nnamespace App\\Util;\nclass TextTools {}\n",
        );
        let got = project_types(&manifest(&root), &HashSet::new());
        std::fs::remove_dir_all(&root).ok();
        let got = got.unwrap();
        let key = format!("app{SEP}util{SEP}texttools");
        assert_eq!(got.keys().collect::<Vec<_>>(), [&key]);
        assert_eq!(got[&key], root.join("src/Text.php"));
    }

    #[test]
    fn the_first_file_wins_when_two_declare_the_same_name() {
        let root = crate::app::temp_dir("php-types-d").unwrap();
        write(&root, "src/B.php", "<?php\nclass Shared {}\n");
        write(&root, "src/A.php", "<?php\nclass SHARED {}\n");
        let got = project_types(&manifest(&root), &HashSet::new());
        std::fs::remove_dir_all(&root).ok();
        let got = got.unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got["shared"], root.join("src/A.php"));
    }

    #[test]
    fn test_files_and_non_php_files_are_skipped() {
        let root = crate::app::temp_dir("php-types-e").unwrap();
        write(&root, "src/Text.php", "<?php\nclass TextTools {}\n");
        write(
            &root,
            "tests/TextToolsTest.php",
            "<?php\nclass TextToolsTest {}\n",
        );
        write(&root, "notes.txt", "class NotPhp {}\n");
        let got = project_types(&manifest(&root), &HashSet::new());
        std::fs::remove_dir_all(&root).ok();
        let got = got.unwrap();
        assert_eq!(got.keys().collect::<Vec<_>>(), ["texttools"]);
    }

    #[test]
    fn an_empty_project_has_no_types() {
        let root = crate::app::temp_dir("php-types-f").unwrap();
        let got = project_types(&manifest(&root), &HashSet::new());
        std::fs::remove_dir_all(&root).ok();
        assert!(got.unwrap().is_empty());
    }
}
