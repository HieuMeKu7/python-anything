//! One local py3-none-any wheel from the existing py-worker project. Never run a
//! project-provided build backend or install tools to construct the archive.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use super::{Layout, Manifest, Options, Outcome};
use crate::{gate, process, py_worker};

pub(super) fn package(dir: &Path, manifest: &Manifest, opts: &Options) -> Result<Outcome> {
    ensure!(
        opts.fallback.is_none() && opts.bin.is_empty() && opts.original.is_none(),
        "--fallback, --bin and --original do not apply to a pure-Python wheel"
    );
    // Parse here rather than requiring tomllib (Python 3.11) or a build tool on 3.10.
    let path = dir.join("pyproject.toml");
    ensure!(
        path.symlink_metadata()?.is_file(),
        "expected a regular pyproject.toml"
    );
    let text = std::fs::read_to_string(&path)?;
    let doc = text
        .parse::<toml_edit::DocumentMut>()
        .context("invalid pyproject.toml")?;
    let project = doc
        .get("project")
        .and_then(|p| p.as_table_like())
        .context("pyproject.toml needs [project]")?;
    for (key, value) in project.iter() {
        match key {
            "name" | "version" | "description" | "requires-python" => {
                ensure!(value.is_str(), "project.{key} must be a string");
            }
            "dependencies" if value.as_array().is_some_and(|a| a.is_empty()) => {}
            _ => anyhow::bail!(
                "unsupported project.{key}: package expects the static, dependency-free py-worker project"
            ),
        }
    }
    let field = |key| project.get(key).and_then(|v| v.as_str());
    let name = opts
        .name
        .as_deref()
        .or_else(|| field("name"))
        .context("missing project.name")?;
    super::validate_pypi_name(name)?;
    let version = opts
        .version
        .as_deref()
        .or_else(|| field("version"))
        .context("missing project.version")?;
    super::validate_version(version)?;
    ensure!(
        !version.contains('-'),
        "use MAJOR.MINOR.PATCH for a pure-Python wheel"
    );
    let requires = field("requires-python").unwrap_or(">=3.10");
    ensure!(
        requires == ">=3.10",
        "expected project.requires-python = \">=3.10\""
    );
    let summary = field("description").unwrap_or_default();
    ensure!(
        !summary.chars().any(char::is_control),
        "expected a single-line project.description"
    );
    let module = py_worker::package(manifest);
    let dist = regex::Regex::new("[-_.]+")?
        .replace_all(name, "_")
        .to_ascii_lowercase();
    let stem = format!("{dist}-{version}");
    let file = format!("{stem}-py3-none-any.whl");
    let out = match &opts.out {
        Some(out) => std::path::absolute(out)?,
        None => dir.join("package"),
    };
    let metadata = format!(
        "Metadata-Version: 2.1\nName: {name}\nVersion: {version}\nRequires-Python: {requires}\nSummary: {summary}\n\n"
    );
    // Check the exact wheel inputs on both sides of gate. In particular pytest runs
    // in the port and can change a file while checking it. Never trust a saved verdict.
    let python = crate::harness_py::python()?;
    let archive = |expected: &str| -> Result<String> {
        let run = process::output(
            Command::new(&python)
                .args(["-I", "-S", "-B", "-c", include_str!("wheel.py")])
                .arg(dir)
                .arg(&module)
                .arg(&stem)
                .arg(&metadata)
                .arg(out.join(&file))
                .arg(expected),
            process::QUICK,
        )?;
        ensure!(
            run.success(),
            "cannot package {module}: {}",
            run.stderr_text().trim()
        );
        let hash = run.stdout_text().trim().to_owned();
        ensure!(
            hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "missing wheel input digest"
        );
        Ok(hash)
    };
    let inputs = archive("")?;
    let mut notes = Vec::new();
    if opts.dry_run {
        notes.push("Preview only: gate was not run and no wheel was written.".into());
    } else {
        // Keep the recording stable until the final archive is written. Gate
        // and its held-out replay take this same reentrant lock.
        let _lock = crate::fuzz::RecordingLock::take_recovered(dir)?;
        let verdict = gate::gate(dir, &[])?;
        ensure!(
            verdict.passed,
            "package requires a passing gate:\n{}",
            gate::text(&verdict)
        );
        ensure!(
            verdict.stamp.port == crate::state::port_version(dir),
            "port or recording changed while gate was running"
        );
        let (matched, total) = verdict.cases.context("gate did not replay the recording")?;
        ensure!(
            total > 0
                && matched == total
                && total == crate::cases::read(dir)?.len()
                && verdict.comparison.is_exact(),
            "package requires a nonempty exact replay with no exceptions: {matched}/{total}, {}",
            verdict.comparison.line()
        );
        archive(&inputs)?;
        notes.push(format!(
            "Gate passed: {matched}/{total} recorded cases matched."
        ));
        notes.extend(verdict.comparison.messages_line());
        notes.extend(verdict.notes);
        notes.push(format!(
            "Local wheel only. Install with python -m pip install --no-index --no-deps {} and import {module}.",
            crate::app::cli_path(out.join(&file))
        ));
    }
    Ok(Outcome {
        kind: Layout::Wheel,
        name: name.into(),
        version: version.into(),
        out,
        module: Some(module),
        platforms: Vec::new(),
        bin: Vec::new(),
        original: None,
        files: vec![file],
        dry_run: opts.dry_run,
        notes,
    })
}
