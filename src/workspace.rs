//! Paths for the repository-wide files shared by all of a repository's ports.
//!
//! The public file constants still describe the original Rust layout. A default
//! py-worker bridge claims its workspace with `PYTHON_DIR_MARKER`. Neither a
//! source tree named `python` nor a custom `--out` gives us that ownership.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, ensure};

/// Prefer the marked Python workspace, keeping the Rust layout for other repositories.
pub fn dir(repo: &Path) -> &'static str {
    let python = repo.join("python");
    if python.symlink_metadata().is_ok_and(|m| m.is_dir())
        && python
            .join(crate::bridge::PYTHON_DIR_MARKER)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    {
        "python"
    } else {
        "rust"
    }
}

/// The repository-relative path for a new write.
pub fn target(repo: &Path, legacy: &str) -> String {
    match legacy.strip_prefix("rust/") {
        Some(file) => format!("{}/{file}", dir(repo)),
        None => legacy.to_owned(),
    }
}

/// Fall back file by file, only for a genuinely absent target. A broken link,
/// a read error or an intentionally empty file must not resurrect old decisions.
pub fn source(repo: &Path, legacy: &str) -> String {
    let path = target(repo, legacy);
    if path != legacy
        && repo
            .join(&path)
            .symlink_metadata()
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        && !repo
            .join(legacy)
            .symlink_metadata()
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
    {
        return legacy.to_owned();
    }
    path
}

/// For append-only files, publish a byte-for-byte snapshot before the first
/// append. Never overwrite a concurrent writer or expose a partial copy. The
/// caller still takes its regular file lock when appending to the new file.
pub(crate) fn append_path(repo: &Path, legacy: &str) -> Result<PathBuf> {
    let dest = repo.join(target(repo, legacy));
    if dest == repo.join(legacy) || source(repo, legacy) != legacy {
        return Ok(dest);
    }
    let old = repo.join(legacy);
    ensure!(
        old.is_file() && crate::obligations::stays_inside(repo, legacy),
        "not copying {}: not a regular file in the repository",
        old.display()
    );
    let mut original =
        fs::File::open(&old).with_context(|| format!("opening {}", old.display()))?;
    original.lock_shared()?;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = dest.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut copy =
        fs::File::create_new(&temp).with_context(|| format!("creating {}", temp.display()))?;
    let result = io::copy(&mut original, &mut copy).and_then(|_| {
        drop(copy);
        match fs::hard_link(&temp, &dest) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
            result => result,
        }
    });
    let _ = fs::remove_file(&temp);
    result.with_context(|| format!("preserving {} in {}", old.display(), dest.display()))?;
    Ok(dest)
}
