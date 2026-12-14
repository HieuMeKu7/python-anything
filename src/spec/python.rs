//! Python target for a new, spec-first CLI. There is no original program or worker.
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{app, gate::Check, harness_py, process};

pub(super) const SCHEMA: &str = "python-anything/spec-python@1";
pub(super) const ENTRY: &str = "src/main.py";
pub(super) const HISTORY: &str = ".python-anything/spec-history.jsonl";

// Check syntax without importing the app or writing bytecode. A syntax error must not
// look like a working app just because the only example expects exit code 1.
const CHECK: &str = r#"
import ast, json, pathlib, sys
if sys.version_info < (3, 10):
    raise SystemExit("spec check requires Python 3.10 or newer")
pending = []
for path in sorted(pathlib.Path("src").rglob("*.py")):
    if not path.is_file():
        continue
    tree = ast.parse(path.read_bytes(), filename=str(path))
    compile(tree, str(path), "exec")
    for node in ast.walk(tree):
        if isinstance(node, ast.Raise):
            exc = node.exc.func if isinstance(node.exc, ast.Call) else node.exc
            if isinstance(exc, ast.Name) and exc.id == "NotImplementedError":
                pending.append(f"{path.as_posix()}:{node.lineno}")
print(json.dumps(pending))
"#;

// The caller runs each example from its own fresh working directory. Allow imports
// from src/, not the case directory, site-packages or a caller's PYTHONPATH.
// Keep text streams on LF even on Windows; binary writes still compare as bytes.
const RUN: &str = r#"
import os, runpy, sys
sys.argv.pop(0)
sys.path.insert(0, os.path.dirname(sys.argv[0]))
sys.stdout.reconfigure(newline="\n")
sys.stderr.reconfigure(newline="\n")
runpy.run_path(sys.argv[0], run_name="__main__")
"#;

fn interpreter() -> Result<PathBuf> {
    let selected = harness_py::python()?;
    if Path::new(&selected).is_absolute() {
        return Ok(selected.into());
    }
    let paths = std::env::var_os("PATH").context("no PATH for spec check")?;
    process::find_on_path(&selected, &paths, None)
        .filter(|path| path.is_absolute())
        .context("cannot find Python 3.10+ for spec check")
}

pub(super) fn command(dir: &Path, config: &app::Config, checks: &mut Vec<Check>) -> Result<String> {
    ensure!(
        config.run.is_empty()
            && config.http.is_none()
            && config.effects.is_none()
            && config.fresh.is_empty()
            && config.recorded.is_empty(),
        "spec check only runs local Python CLI cases, not recordings or servers"
    );
    ensure!(dir.join(ENTRY).is_file(), "missing {ENTRY}");
    super::regular_tree(&dir.join("src"))?;
    ensure!(
        dir.join("pyproject.toml")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file()),
        "expected a regular pyproject.toml"
    );
    let project = std::fs::read_to_string(dir.join("pyproject.toml"))
        .context("reading pyproject.toml")?
        .parse::<toml_edit::DocumentMut>()
        .context("parsing pyproject.toml")?;
    ensure!(
        project
            .get("project")
            .and_then(|p| p.get("name"))
            .and_then(toml_edit::Item::as_str)
            == Some(config.name.as_str()),
        "pyproject.toml must name the spec project {}",
        config.name
    );
    let python = interpreter()?;
    let out = process::output(
        Command::new(&python)
            .current_dir(dir)
            .args(["-I", "-S", "-B", "-Xutf8", "-c", CHECK]),
        process::QUICK,
    )?;
    ensure!(
        out.success(),
        "Python preflight failed: {}",
        out.stderr_text()
    );
    let pending: Vec<String> =
        serde_json::from_slice(&out.stdout).context("invalid Python preflight output")?;
    checks.push(Check {
        name: "syntax",
        passed: true,
        detail: "Python 3.10+ compiled the sources in src/".into(),
        fix: None,
    });
    checks.push(Check {
        name: "placeholders",
        passed: pending.is_empty(),
        detail: if pending.is_empty() {
            "no direct raise NotImplementedError".into()
        } else {
            format!("raise NotImplementedError at {}", pending.join(", "))
        },
        fix: None,
    });
    Ok(format!(
        "{} -I -S -B -Xutf8 -c {} {ENTRY}",
        app::shell_quote(
            python
                .to_str()
                .context("Python interpreter path is not UTF-8")?
        ),
        app::shell_quote(RUN)
    ))
}
