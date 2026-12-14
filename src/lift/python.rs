//! Stage a relocatable application. A failed replay never strips a working door.
//! The bridges and their recordings stay in place as independently verifiable units.
use super::{Item, LiftOutcome, Mark};
use crate::front_door::{State, python as door};
use crate::{app, harness::Scratch, process};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Files = BTreeMap<PathBuf, Vec<u8>>;

fn files(root: &Path, package: bool) -> Result<Files> {
    fn visit(root: &Path, dir: &Path, package: bool, out: &mut Files) -> Result<()> {
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "expected a regular directory: {}",
            dir.display()
        );
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let file = entry.file_name();
            let filename = file.to_str().context("non-UTF-8 app path")?;
            let kind = entry.file_type()?;
            ensure!(
                !kind.is_symlink(),
                "refusing a symbolic link: {}",
                path.display()
            );
            if package && (filename == "__pycache__" || filename.starts_with('.')) {
                continue;
            }
            if kind.is_dir() {
                visit(root, &path, package, out)?;
            } else {
                ensure!(kind.is_file(), "not a regular file: {}", path.display());
                if package {
                    ensure!(
                        path.extension().is_some_and(|e| e == "py" || e == "pyi")
                            || filename == "py.typed"
                            || path.ends_with("_pyjs/VERSION"),
                        "not a pure Python package input: {}",
                        path.display()
                    );
                }
                out.insert(path.strip_prefix(root)?.to_path_buf(), fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut out = Files::new();
    visit(root, root, package, &mut out)?;
    Ok(out)
}

fn write(dir: &Path, files: &Files) -> Result<()> {
    for (relative, bytes) in files {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().context("invalid app path")?)?;
        door::write_new(&path, bytes)?;
    }
    Ok(())
}

fn exact(r: &app::ReplayOutcome) -> Result<()> {
    ensure!(
        r.passed == r.total && r.total > 0 && r.skipped == 0 && r.failures.is_empty(),
        "replay: only {}/{} cases passed without skips",
        r.passed,
        r.total
    );
    let report = r.fallback.as_ref().context("missing fallback evidence")?;
    ensure!(
        report.total == r.total && report.cases == 0,
        "{} of {} cases still fall back to the original",
        report.cases,
        r.total
    );
    Ok(())
}

fn package(repo: &Path, state: &State, config: &app::Config, mixed: &Files) -> Result<Files> {
    let mut lifted = state.clone();
    lifted.lifted = true;
    let mut result = Files::new();
    let mut expected = door::generated(state, config)?.len();
    for u in &mut lifted.units {
        let glue = PathBuf::from(format!("units/{}.py", u.name));
        let bytes = mixed
            .get(&glue)
            .with_context(|| format!("missing glue {}", glue.display()))?;
        ensure!(
            !String::from_utf8_lossy(bytes).contains(door::STUB),
            "{} still holds the generated stub",
            glue.display()
        );
        result.insert(glue, bytes.clone());
        expected += 1;
        let dir = door::under(repo, Path::new(&u.path))?;
        let src = dir.join(&u.name);
        for (key, bytes) in files(&src, true)? {
            let path = Path::new("ports").join(&u.name).join(key);
            ensure!(
                result.insert(path, bytes).is_none(),
                "duplicate Python package file"
            );
        }
        u.path = "ports".into();
        u.switch.clear();
    }
    ensure!(
        mixed.len() == expected,
        "unexpected files in python/app: keep only generated files and the wired glue; move helpers into a port package"
    );
    for (name, text) in door::generated(&lifted, config)? {
        result.insert(name.into(), text.into_bytes());
    }
    Ok(result)
}

fn check(stage: &Path) -> Result<()> {
    let outcome = process::output(
        Command::new(door::interpreter()?).current_dir(stage).args([
            "-I",
            "-S",
            "-B",
            "-Xutf8",
            "-c",
            include_str!("check_app.py"),
            &crate::py_worker::digest(crate::py_worker::PYJS_INIT.replace("\r\n", "\n").as_bytes()),
        ]),
        process::QUICK,
    )?;
    ensure!(
        outcome.success(),
        "Python lift check: {}",
        outcome.stderr_text().trim()
    );
    Ok(())
}

fn commit(dir: &Path, before: &Files, after: &Files) -> Result<()> {
    // Renames stay on one volume. The backup is never overwritten; if the
    // second rename fails restore the known-good mixed door.
    let parent = dir.parent().context("no workspace")?;
    let backup = parent.join(".app-before-lift");
    let staged = parent.join(format!(".app-ready-{}", std::process::id()));
    fs::create_dir(&staged)?;
    let ready = Scratch(staged);
    write(ready.path(), after)?;
    ensure!(
        &files(ready.path(), false)? == after && &files(dir, false)? == before,
        "app changed during lift; rerun"
    );
    fs::create_dir(&backup)
        .with_context(|| format!("inspect the previous lift in {} first", backup.display()))?;
    let previous = backup.join("app");
    fs::rename(dir, &previous)?;
    if let Err(e) = fs::rename(ready.path(), dir) {
        fs::rename(&previous, dir)
            .with_context(|| format!("restore {} to {}", previous.display(), dir.display()))?;
        fs::remove_dir(backup)?;
        return Err(e.into());
    }
    if files(&previous, false).is_ok_and(|snapshot| &snapshot == before) {
        fs::remove_dir_all(&previous)?;
        fs::remove_dir(backup)?;
    }
    Ok(())
}

pub(super) fn lift(repo: &Path, given: &Path) -> Result<LiftOutcome> {
    let (state, config) = door::load(repo)?;
    let dir = repo.join(door::DIR);
    let mut blockers = super::obligation_blockers(repo, &app::cli_path(given));
    if state.units.is_empty() {
        blockers.push("no unit is wired yet: run python-anything app wire first".into());
    }
    let mixed = files(&dir, false)?;
    if let Err(e) = door::replay(repo, &dir, true).and_then(|r| exact(&r)) {
        blockers.push(format!("front door: {e:#}"));
    }
    if !blockers.is_empty() {
        return Ok(LiftOutcome::refused(blockers, vec![], None));
    }

    let standalone = match package(repo, &state, &config, &mixed) {
        Ok(files) => files,
        Err(e) => {
            return Ok(LiftOutcome::refused(
                vec![format!("package: {e:#}")],
                vec![],
                None,
            ));
        }
    };
    let mut versions = Vec::new();
    for unit in &state.units {
        let port = door::under(repo, Path::new(&unit.path))?;
        let version = crate::state::port_version(&port);
        if let Err(e) = door::gate(&port) {
            blockers.push(format!("{}: gate failed: {e:#}", unit.name));
        }
        versions.push((port, version));
    }
    if !blockers.is_empty() {
        return Ok(LiftOutcome::refused(blockers, vec![], None));
    }

    let stage = Scratch(app::temp_dir("lift-python")?);
    write(stage.path(), &standalone)?;
    let trial = check(stage.path())
        .and_then(|()| door::replay(repo, stage.path(), true))
        .and_then(|r| {
            exact(&r)?;
            Ok(r)
        });
    let replay = match trial {
        Ok(r) => r,
        Err(e) => {
            return Ok(LiftOutcome::refused(
                vec![format!("standalone replay: {e:#}")],
                vec![],
                None,
            ));
        }
    };
    // Test code can change files. Recheck both the materialized bytes and
    // their inputs after executing gate/replay, before touching the live door.
    let (latest, current) = door::load(repo)?;
    ensure!(
        versions
            .iter()
            .all(|(p, v)| &crate::state::port_version(p) == v)
            && files(stage.path(), false)? == standalone
            && package(repo, &latest, &current, &mixed)? == standalone,
        "app or port changed during lift; rerun"
    );
    blockers.extend(super::obligation_blockers(repo, &app::cli_path(given)));
    if !blockers.is_empty() {
        return Ok(LiftOutcome::refused(blockers, vec![], None));
    }
    commit(&dir, &mixed, &standalone)?;
    Ok(LiftOutcome {
        lifted: true,
        blockers,
        checklist: vec![
            Item::new(
                "gate",
                Mark::Pass,
                "every Python port passed gate with a nonempty exact replay",
            ),
            Item::new(
                "standalone",
                Mark::Pass,
                "staged packages and glue passed all cases without fallback",
            ),
        ],
        units: state.units.into_iter().map(|u| u.crate_name).collect(),
        removed: mixed
            .keys()
            .filter(|k| !standalone.contains_key(*k))
            .map(|k| format!("{}/{}", door::DIR, k.display()))
            .collect(),
        binary: Some(dir.join(door::ENTRY)),
        replay: Some(replay),
        stage: None,
    })
}
