//! `clean` is independent of the native Cargo target cache. The isolated worker does not
//! currently create venvs. Never create a cache to clean it, or adopt a directory by name.
//! A future producer must take a shared lock on the same marker for the lifetime of each use
//! and an exclusive lock to change the set of entries. The marker itself stays put.

use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

const MARKER: &str = ".python-anything-venvs";
const OWNER: &[u8] = b"python-anything/venvs@1\n";

/// The state before cleaning. The count and size exclude the ownership marker.
#[derive(Debug, Serialize)]
pub struct VenvCache {
    pub dir: PathBuf,
    pub exists: bool,
    pub entries: usize,
    pub bytes: u64,
    pub dry_run: bool,
    pub removed: bool,
}

/// Measure or empty only the tool's shared venv cache. No path argument or force override.
pub fn clean_venvs(dry_run: bool) -> Result<VenvCache> {
    let base = super::cache_root(|| {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| !cfg!(windows) && p.parent().is_some())
            .unwrap_or_default()
    });
    ensure!(
        base.is_absolute()
            && base.parent().is_some()
            && !base.components().any(|c| c == Component::ParentDir)
            && base.to_str().is_some(),
        "refusing unsafe user cache path: {}",
        base.display()
    );
    let app = base.join("python-anything");
    let dir = app.join("venvs");
    let mut report = VenvCache {
        exists: check_path(&dir)?,
        dir,
        entries: 0,
        bytes: 0,
        dry_run,
        removed: false,
    };
    if !report.exists {
        return Ok(report);
    }

    let dir = &report.dir;
    let anchor = fs::symlink_metadata(&base)?;
    check_directory(&fs::symlink_metadata(app)?, &anchor, true)?;
    check_directory(&fs::symlink_metadata(dir)?, &anchor, dry_run)?;
    let marker = dir.join(MARKER);
    let lease = lock_owned(&marker).with_context(|| format!("checking {}", marker.display()))?;
    let root = dir.canonicalize()?;
    ensure!(
        !std::env::current_dir()?.canonicalize()?.starts_with(&root),
        "refusing to clean the current directory"
    );
    for var in ["VIRTUAL_ENV", crate::harness_py::PYTHON_ENV] {
        if let Some(selected) = std::env::var_os(var).filter(|s| !s.is_empty()) {
            let path = PathBuf::from(selected);
            // A venv's bin/python is often a symlink to an interpreter outside the cache.
            // Check its containing directory too, without launching anything.
            for part in path.ancestors().take(2) {
                if part.try_exists()? {
                    ensure!(
                        !part.canonicalize()?.starts_with(&root),
                        "refusing to clean an environment selected by {var}"
                    );
                }
            }
        }
    }

    // Validate the whole namespace, including every key and venv, before the first deletion.
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name();
        if name == MARKER {
            continue;
        }
        let path = item.path();
        ensure!(
            name.to_str().is_some_and(|key| key.len() == 64
                && key.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))),
            "unexpected shared venv cache entry: {}",
            path.display()
        );
        let meta = fs::symlink_metadata(&path)?;
        check_directory(&meta, &anchor, dry_run)?;
        let bytes = measure(&path, &anchor, dry_run)
            .with_context(|| format!("checking {}", path.display()))?;
        report.bytes = report
            .bytes
            .checked_add(bytes)
            .context("venv cache size overflow")?;
        entries.push((path, meta));
    }
    report.entries = entries.len();
    if !dry_run && !entries.is_empty() {
        // Fail closed on a replaced namespace, marker or key. The lock serializes cooperating
        // users; filesystem failures mid-removal are reported, not treated as a cache miss.
        for (path, meta) in entries {
            ensure!(check_path(dir)?, "shared venv cache disappeared");
            unchanged(&marker, &lease.metadata()?)?;
            unchanged(&path, &meta)?;
            fs::remove_dir_all(&path).with_context(|| format!("removing {}", path.display()))?;
        }
        report.removed = true;
    }
    Ok(report)
}

// Unlike Path::exists(), do not mistake an inaccessible directory or dangling link for
// absence. Check from outside in: a real last component alone says nothing about its parents.
fn check_path(dir: &Path) -> Result<bool> {
    let mut path = PathBuf::new();
    for component in dir.components() {
        path.push(component);
        if !matches!(component, Component::Normal(_)) {
            continue;
        }
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e).with_context(|| format!("checking {}", path.display())),
            Ok(meta) => {
                ensure!(
                    meta.is_dir() && !redirected(&meta),
                    "not a real cache directory: {}",
                    path.display()
                );
            }
        }
    }
    Ok(true)
}

fn redirected(meta: &Metadata) -> bool {
    // A junction need not report itself as a symlink.
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn unchanged(path: &Path, before: &Metadata) -> Result<()> {
    let after = fs::symlink_metadata(path)?;
    ensure!(
        after.file_type() == before.file_type() && !redirected(&after),
        "cache path changed: {}",
        path.display()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            (after.dev(), after.ino()) == (before.dev(), before.ino()),
            "cache path replaced: {}",
            path.display()
        );
    }
    Ok(())
}

fn check_directory(meta: &Metadata, _anchor: &Metadata, _dry_run: bool) -> Result<()> {
    ensure!(
        meta.is_dir() && !redirected(meta),
        "expected a real cache directory"
    );
    check_owner(meta)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            meta.dev() == _anchor.dev(),
            "filesystem boundary in shared venv cache"
        );
        ensure!(
            _dry_run || meta.mode() & 0o300 == 0o300,
            "shared venv cache directory is not writable"
        );
    }
    Ok(())
}

fn check_owner(_meta: &Metadata) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            _meta.uid() == rustix::process::geteuid().as_raw() && _meta.mode() & 0o022 == 0,
            "shared venv cache must be owned by this user and not writable by others"
        );
    }
    Ok(())
}

fn lock_owned(marker: &Path) -> Result<File> {
    let meta = fs::symlink_metadata(marker)?;
    ensure!(
        meta.is_file() && !redirected(&meta),
        "expected a regular ownership marker"
    );
    check_owner(&meta)?;
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        ensure!(meta.nlink() == 1, "unexpected hard-linked ownership marker");
        options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // No FILE_SHARE_DELETE: the marker must not be moved out from under its lock.
        options.share_mode(0x1 | 0x2);
    }
    let mut lease = options.open(marker)?;
    unchanged(marker, &meta)?;
    lease
        .try_lock()
        .context("shared venv cache is busy or cannot be locked")?;
    let mut bytes = [0; OWNER.len()];
    ensure!(
        lease.metadata()?.len() == OWNER.len() as u64,
        "invalid ownership marker"
    );
    lease.read_exact(&mut bytes)?;
    ensure!(bytes == OWNER, "invalid ownership marker");
    Ok(lease)
}

fn measure(key: &Path, anchor: &Metadata, dry_run: bool) -> Result<u64> {
    let mut dirs = vec![key.to_owned()];
    let mut total = 0u64;
    let mut config = false;
    let mut layout = false;
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(&dir)? {
            let item = item?;
            // DirEntry::metadata does not traverse links. Unix virtual environments normally
            // contain interpreter symlinks; count the links, never anything they point at.
            let info = item.metadata()?;
            let name = item.file_name();
            let leaf = name.to_str().unwrap_or_default();
            let path = item.path();
            #[cfg(windows)]
            ensure!(
                !redirected(&info)
                    && (dry_run || !info.is_file() || !info.permissions().readonly()),
                "reparse point or read-only file in venv: {}",
                path.display()
            );
            const PROTECTED: &[&str] = &[
                crate::bridge::MANIFEST,
                crate::bridge::PYTHON_DIR_MARKER,
                crate::harness::CASES,
                crate::recording::RECORDED_FROM,
                crate::recording::KNOWN_DIFFS,
                "PORTS",
                ".git",
                ".venv",
            ];
            ensure!(
                !PROTECTED.iter().any(|p| leaf.eq_ignore_ascii_case(p)),
                "project files in shared venv: {}",
                path.display()
            );
            if dir == key {
                layout |= info.is_dir() && matches!(leaf, "bin" | "Scripts" | "lib" | "Lib");
                let expected = match leaf {
                    "pyvenv.cfg" => {
                        config = info.is_file();
                        config
                    }
                    ".gitignore" => info.is_file(),
                    "lib64" if info.is_symlink() => true,
                    "bin" | "Scripts" | "include" | "Include" | "lib" | "Lib" | "lib64"
                    | "share" | "etc" => info.is_dir(),
                    _ => false,
                };
                ensure!(
                    expected,
                    "unexpected file in shared venv: {}",
                    path.display()
                );
            }
            if info.is_dir() {
                check_directory(&info, anchor, dry_run)?;
                dirs.push(path);
            } else {
                ensure!(
                    info.is_file() || info.is_symlink(),
                    "special file in shared venv"
                );
                total = total
                    .checked_add(info.len())
                    .context("venv size overflow")?;
            }
        }
    }
    ensure!(
        config && layout,
        "missing regular pyvenv.cfg or venv layout"
    );
    Ok(total)
}
