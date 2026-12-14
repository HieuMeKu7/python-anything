//! Exercise the real cleaner entirely under disposable, per-child cache roots.
//! No venv, Python installation, download, or recorded answers are needed.
mod common;

use python_anything::process::{Output, output};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const MARKER: &str = ".python-anything-venvs";
const OWNER: &str = "python-anything/venvs@1\n";
const CFG: &str = "home = fixture\n";
const DATA: &str = "cached bytes";

// Keep even a developer's group-writable umask out of the ownership tests.
// Set modes on new fixture entries only; never change the process umask.
fn directories(path: &Path) {
    let mut dirs = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dirs, 0o700);
    dirs.recursive(true).create(path).unwrap();
}

fn put(path: &Path, body: &str) {
    directories(path.parent().unwrap());
    fs::write(path, body).unwrap();
    #[cfg(unix)]
    fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
}

fn entry(dir: &Path) {
    put(&dir.join("pyvenv.cfg"), CFG);
    put(&dir.join("lib/data"), DATA);
}

fn key(dir: &Path) -> PathBuf {
    dir.join("a".repeat(64))
}

fn owned(dir: &Path) {
    put(&dir.join(MARKER), OWNER);
    entry(&key(dir));
}

fn intact(dir: &Path) {
    assert_eq!(fs::read_to_string(dir.join("lib/data")).unwrap(), DATA);
}

struct Fixture {
    root: common::Scratch,
    project: PathBuf,
    cache: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        // Never reuse or remove a pre-existing directory. Resolve the system's
        // /var alias on macOS before testing links *inside* our own fixture.
        let tmp = std::env::temp_dir();
        #[cfg(unix)]
        let tmp = tmp.canonicalize().unwrap();
        let path = tmp.join(format!("pa clean {tag}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let root = common::Scratch(path);
        let project = root.join("app");
        directories(&project.join(".venv"));
        let cache = root
            .join(if cfg!(windows) {
                "local"
            } else if cfg!(target_os = "macos") {
                "home/Library/Caches"
            } else {
                "xdg"
            })
            .join("python-anything/venvs");
        Self {
            root,
            project,
            cache,
        }
    }

    fn cmd(&self) -> Command {
        let mut cmd = common::cli();
        cmd.arg("clean")
            .current_dir(&self.project)
            .env("HOME", self.root.join("home"))
            .env("USERPROFILE", self.root.join("home"))
            .env("LOCALAPPDATA", self.root.join("local"))
            .env("XDG_CACHE_HOME", self.root.join("xdg"))
            .env("CARGO_TARGET_DIR", self.root.join("cargo"))
            .env("VIRTUAL_ENV", self.project.join(".venv"))
            .env("TMPDIR", &self.root.0)
            .env("TMP", &self.root.0)
            .env("TEMP", &self.root.0);
        cmd
    }
}

fn run(cmd: &mut Command, success: bool) -> Output {
    // A cache in use must fail promptly, not block on a lock held by this test.
    let out = output(cmd, Duration::from_secs(15)).unwrap();
    assert_eq!(
        out.success(),
        success,
        "{}\n{}",
        out.stdout_text(),
        out.stderr_text()
    );
    out
}

fn json(cmd: &mut Command, success: bool) -> Value {
    let out = run(cmd.arg("--json"), success);
    let report: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", out.stdout_text()));
    if !success {
        assert_eq!(report["schema"], "python-anything/error@1", "{report}");
        assert!(
            report["error"]["message"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "{report}"
        );
    }
    report
}

#[test]
fn clean_json_says_why_it_removed_nothing() {
    let f = Fixture::new("absent");
    let missing = json(&mut f.cmd(), true);
    assert_eq!(Path::new(missing["dir"].as_str().unwrap()), f.cache);
    assert_eq!(missing["exists"], false);
    assert_eq!(missing["entries"], 0);
    assert_eq!(missing["bytes"], 0);
    assert_eq!(missing["removed"], false);
    assert_eq!(missing["dry_run"], false);
    assert!(
        run(&mut f.cmd(), true)
            .stdout_text()
            .contains("nothing to remove")
    );
    assert!(!f.cache.parent().unwrap().try_exists().unwrap());

    put(&f.cache.join(MARKER), OWNER);
    let empty = json(&mut f.cmd(), true);
    assert_eq!(empty["exists"], true);
    assert_eq!(empty["removed"], false);
    assert_eq!(empty["entries"], 0);
    assert_eq!(empty["bytes"], 0);
    assert_eq!(fs::read_to_string(f.cache.join(MARKER)).unwrap(), OWNER);
}

#[test]
fn dry_run_then_clean_only_the_owned_shared_venvs() {
    let f = Fixture::new("scope");
    let keep = [
        f.root.join("cargo/artifact"),
        f.cache.parent().unwrap().join("target/owners.json"),
        f.cache.parent().unwrap().join("results/file"),
        f.project.join(".venv/pyvenv.cfg"),
        f.project.join("venv/pyvenv.cfg"),
        f.project.join("port/probe_py/port.py"),
        f.project.join("port/cases.jsonl"),
        f.project.join("tests/fixtures/original.ts"),
    ];
    for file in &keep {
        put(file, "untouched");
    }
    owned(&f.cache);
    let second = f.cache.join("09abcdef".repeat(8));
    entry(&second);
    let preview = json(f.cmd().arg("--dry-run"), true);
    assert_eq!(Path::new(preview["dir"].as_str().unwrap()), f.cache);
    assert_eq!(preview["entries"], 2);
    assert_eq!(preview["bytes"], 2 * (CFG.len() + DATA.len()));
    assert_eq!(preview["exists"], true);
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["removed"], false);
    assert!(
        run(f.cmd().arg("--dry-run"), true)
            .stdout_text()
            .contains("would remove")
    );
    // Neither legacy force nor a positional path may turn this into a general cleaner.
    run(f.cmd().arg("--force"), false);
    run(f.cmd().arg(&f.project), false);
    intact(&key(&f.cache));
    intact(&second);

    let removed = json(&mut f.cmd(), true);
    assert_eq!(removed["removed"], true);
    assert_eq!(removed["dry_run"], false);
    assert_eq!(removed["entries"], preview["entries"]);
    assert_eq!(removed["bytes"], preview["bytes"]);
    assert_eq!(fs::read_dir(&f.cache).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(f.cache.join(MARKER)).unwrap(), OWNER);
    assert_eq!(json(&mut f.cmd(), true)["removed"], false);
    for file in keep {
        assert_eq!(fs::read_to_string(&file).unwrap(), "untouched", "{file:?}");
    }
}

#[test]
fn refuse_unowned_or_mixed_contents_before_removing_any_entry() {
    for bad in [
        "missing",
        "wrong",
        "non-key",
        "uppercase",
        "no-config",
        "file",
        "port",
        "recording",
        "nested-port",
        "nested-recording",
        "case-alias",
        "provenance",
        "known",
    ] {
        let f = Fixture::new(bad);
        let good = key(&f.cache);
        entry(&good);
        let other = f.cache.join("f".repeat(64));
        if bad != "missing" {
            put(
                &f.cache.join(MARKER),
                if bad == "wrong" { "unrelated" } else { OWNER },
            );
        }
        let unrelated = match bad {
            "non-key" => f.cache.join("project/pyvenv.cfg"),
            "uppercase" => f.cache.join("F".repeat(64)).join("pyvenv.cfg"),
            "port" => good.join("python-anything.json"),
            "recording" => good.join("cases.jsonl"),
            "nested-port" => good.join("lib/python-anything.json"),
            "nested-recording" => good.join("lib/cases.jsonl"),
            "case-alias" => good.join("lib/CASES.JSONL"),
            "provenance" => good.join("lib/recorded-from.json"),
            "known" => good.join("lib/known-diffs.jsonl"),
            "no-config" => other.join("file"),
            "file" => other,
            _ => good.join("pyvenv.cfg"),
        };
        if !unrelated.exists() {
            put(&unrelated, CFG);
        }
        json(&mut f.cmd(), false);
        intact(&good);
        assert_eq!(fs::read_to_string(unrelated).unwrap(), CFG);
    }
}

#[test]
fn busy_active_or_current_venvs_survive_until_released() {
    let f = Fixture::new("busy");
    owned(&f.cache);
    let dir = key(&f.cache);
    let lease = OpenOptions::new()
        .read(true)
        .write(true)
        .open(f.cache.join(MARKER))
        .unwrap();
    lease.try_lock_shared().unwrap();
    json(&mut f.cmd(), false);
    intact(&dir);
    drop(lease);
    json(f.cmd().env("VIRTUAL_ENV", &dir), false);
    intact(&dir);
    let selected = dir.join(if cfg!(windows) {
        "Scripts/python.exe"
    } else {
        "bin/python"
    });
    put(&selected, "not executed");
    json(f.cmd().env("PYTHON_ANYTHING_PYTHON", &selected), false);
    assert_eq!(fs::read_to_string(&selected).unwrap(), "not executed");
    json(f.cmd().current_dir(dir.join("lib")), false);
    intact(&dir);
    assert!(run(&mut f.cmd(), true).stdout_text().contains("Removed"));
    assert!(!dir.try_exists().unwrap());
}

#[test]
fn relative_cache_roots_are_not_relative_to_the_project() {
    let f = Fixture::new("relative");
    let local = f.project.join(if cfg!(target_os = "macos") {
        "local/Library/Caches/python-anything/venvs"
    } else {
        "local/python-anything/venvs"
    });
    owned(&local);
    json(
        f.cmd()
            .env("HOME", "local")
            .env("USERPROFILE", "local")
            .env("LOCALAPPDATA", "local")
            .env("XDG_CACHE_HOME", "local"),
        false,
    );
    intact(&key(&local));
}

#[cfg(any(unix, windows))]
#[test]
fn redirected_namespace_cache_and_key_are_rejected() {
    for part in ["namespace", "cache", "key"] {
        let f = Fixture::new(part);
        let outside = f.root.join("foreign");
        let (link, target) = match part {
            "namespace" => (f.cache.parent().unwrap().to_owned(), outside.join("venvs")),
            "cache" => (f.cache.clone(), outside.clone()),
            _ => {
                put(&f.cache.join(MARKER), OWNER);
                (key(&f.cache), outside.clone())
            }
        };
        let row = if part == "key" {
            entry(&target);
            target
        } else {
            owned(&target);
            key(&target)
        };
        directories(link.parent().unwrap());
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        #[cfg(windows)]
        {
            // A real NTFS junction needs no Developer Mode. Only fixed relative
            // names reach cmd.exe; the scratch path never enters shell syntax.
            run(
                Command::new("cmd.exe")
                    .current_dir(&f.root.0)
                    .args(["/d", "/c", "mklink", "/J", "alias", "foreign"]),
                true,
            );
            fs::rename(f.root.join("alias"), &link).unwrap();
        }
        intact(&key(&f.cache)); // A live redirect, not a dangling path.
        json(&mut f.cmd(), false);
        intact(&row);
        assert!(fs::symlink_metadata(link).is_ok());
    }
}

#[cfg(unix)]
#[test]
fn marker_and_config_must_be_real_files_but_inner_interpreter_links_are_safe() {
    use std::os::unix::fs::symlink;
    for name in ["owner-link", "config-link"] {
        let f = Fixture::new(name);
        owned(&f.cache);
        let dir = key(&f.cache);
        let link = if name == "owner-link" {
            f.cache.join(MARKER)
        } else {
            dir.join("pyvenv.cfg")
        };
        let real = f.project.join("real");
        fs::rename(&link, &real).unwrap();
        symlink(&real, &link).unwrap();
        json(&mut f.cmd(), false);
        intact(&dir);
        assert!(real.is_file());
    }
    let f = Fixture::new("inner");
    owned(&f.cache);
    let lib = f.project.join("real interpreter");
    put(&lib, &"x".repeat(4096));
    let bin = key(&f.cache).join("bin");
    directories(&bin);
    symlink(&lib, bin.join("python")).unwrap();
    // The selected interpreter resolves outside, but its parent is cached.
    json(
        f.cmd().env("PYTHON_ANYTHING_PYTHON", bin.join("python")),
        false,
    );
    intact(&key(&f.cache));
    let link_bytes = fs::symlink_metadata(bin.join("python")).unwrap().len();
    let result = json(&mut f.cmd(), true);
    assert_eq!(result["removed"], true);
    assert_eq!(
        result["bytes"],
        (CFG.len() + DATA.len()) as u64 + link_bytes
    );
    assert_eq!(fs::read_to_string(lib).unwrap(), "x".repeat(4096));
}

#[test]
fn missing_home_never_falls_back_to_the_process_temporary_folder() {
    let f = Fixture::new("no-home");
    let fallback = f.root.join(if cfg!(windows) {
        "python-anything/venvs"
    } else if cfg!(target_os = "macos") {
        "Library/Caches/python-anything/venvs"
    } else {
        ".cache/python-anything/venvs"
    });
    owned(&fallback);
    let mut cmd = f.cmd();
    for name in ["HOME", "USERPROFILE", "LOCALAPPDATA", "XDG_CACHE_HOME"] {
        cmd.env_remove(name);
    }
    json(cmd.arg("--dry-run"), false);
    intact(&key(&fallback));
    #[cfg(windows)]
    {
        // HOME and USERPROFILE are not substitutes for LOCALAPPDATA.
        let home_cache = f.root.join("home/python-anything/venvs");
        owned(&home_cache);
        json(f.cmd().env_remove("LOCALAPPDATA").arg("--dry-run"), false);
        intact(&key(&home_cache));
    }
}

#[cfg(unix)]
#[test]
fn unreadable_subtree_prevents_any_deletion() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new("permissions");
    owned(&f.cache);
    let other = f.cache.join("f".repeat(64));
    entry(&other);
    let dir = other.join("lib");
    let mode = fs::metadata(&dir).unwrap().permissions();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    // A privileged test runner may still be able to read mode-000 directories.
    // Restore access before checking the result, even on a command failure.
    let denied =
        fs::read_dir(&dir).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    let attempt = denied.then(|| output(&mut f.cmd(), Duration::from_secs(15)));
    fs::set_permissions(&dir, mode).unwrap();
    if let Some(attempt) = attempt {
        assert!(!attempt.unwrap().success());
    }
    intact(&key(&f.cache));
    intact(&other);
}
