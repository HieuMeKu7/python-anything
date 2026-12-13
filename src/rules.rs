//! Port rules: behavior the port must keep exactly, learned from the user's corrections.
//!
//! They live in the workspace’s `RULES.md`, one `- rule` bullet each, next to the port's decisions
//! and map, and every agent prompt python-anything writes includes them, so a correction made once
//! reaches every later unit and every agent.

use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::bridge::{MANIFEST, Manifest};

pub const FILE: &str = "rust/RULES.md";

const HEADER: &str = "# Port rules\n\n\
Behavior the port must keep exactly, learned from corrections. Every agent prompt python-anything \
writes includes these rules. Edit them by hand, or add one with `python-anything rules --add`.\n\n";

#[derive(Debug, Serialize)]
pub struct RulesOutcome {
    pub file: PathBuf,
    pub rules: Vec<String>,
    pub added: Vec<String>,
    /// Rules given to add that the file already had.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
}

/// The repository a path stands for: a crate folder made by `bridge` stands for its original's
/// repository, any other folder for itself.
pub fn repo_of(path: &Path) -> PathBuf {
    if path.join(MANIFEST).is_file() {
        if let Ok(m) = Manifest::load(path) {
            return m.root;
        }
        // The manifest did not load, but its JSON still names the repository: taking the crate
        // folder for one of its own analyzed its generated code and wrote the map inside the
        // crate, as a manifest that loads used to.
        if let Some(root) = named_root(path) {
            return root;
        }
    }
    path.to_path_buf()
}

/// The repository a manifest that does not load still names: its `root`, resolved from the crate
/// folder as [`Manifest::load`] resolves one. `None` when the file has no JSON, no `root`, or a
/// `root` that is not a folder: that says nothing about which repository the folder belongs to.
fn named_root(crate_dir: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(crate_dir.join(MANIFEST)).ok()?;
    let raw: serde_json::Value = serde_json::from_str(&text).ok()?;
    let root = PathBuf::from(raw["root"].as_str()?);
    let root = if root.is_relative() {
        crate_dir.join(root)
    } else {
        root
    };
    if !root.is_dir() {
        return None;
    }
    use crate::walk::Canonical as _;
    Some(root.canonical().unwrap_or(root))
}

/// The rules file of `repo`, relative to it: a new app keeps it with its spec.
fn relative(repo: &Path) -> String {
    if crate::spec::is_new_app(repo) {
        crate::spec::RULES.to_owned()
    } else {
        crate::workspace::source(repo, FILE)
    }
}

pub fn file(root: &Path) -> PathBuf {
    let repo = repo_of(root);
    repo.join(relative(&repo))
}

/// One rule per `- ` or `* ` bullet, with the indented lines under it joined on. Whitespace is
/// collapsed as `--add` collapses it, so a rule reads the same whichever way it was written.
fn parse(text: &str) -> Vec<String> {
    let mut rules: Vec<String> = Vec::new();
    let mut in_rule = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rule) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            rules.push(rule.to_string());
            in_rule = true;
        } else if in_rule
            && !trimmed.is_empty()
            && line.starts_with(char::is_whitespace)
            && let Some(rule) = rules.last_mut()
        {
            rule.push(' ');
            rule.push_str(trimmed);
        } else {
            in_rule = false;
        }
    }
    rules
        .iter()
        .map(|r| collapse_whitespace(r))
        .filter(|r| !r.is_empty())
        .collect()
}

fn collapse_whitespace(rule: &str) -> String {
    rule.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The rules in the repository's rules file, in order; none when it does not exist.
///
/// The file is written by hand, so it is read as the other hand-edited files are
/// (`known_failures`, `known_diffs`, `analyze::read_source`): a byte-order mark is not part of the
/// first rule, and a file a Windows editor saved as UTF-16 still gives its rules instead of none.
pub fn load(root: &Path) -> Vec<String> {
    let Some((text, _)) = crate::analyze::read_source(&file(root)) else {
        return Vec::new();
    };
    parse(crate::lang::without_bom(&text))
}

/// Appends each rule that is not in the file yet, creating the file when needed. With no rules
/// to add it only reads. The file is locked from the read to the write, so two adds at once keep
/// both rules.
pub fn add(root: &Path, rules: &[String]) -> Result<RulesOutcome> {
    anyhow::ensure!(root.is_dir(), "no folder {}", root.display());
    let rules: Vec<String> = rules.iter().map(|r| collapse_whitespace(r)).collect();
    anyhow::ensure!(rules.iter().all(|r| !r.is_empty()), "a rule needs text");
    if rules.is_empty() {
        return Ok(RulesOutcome {
            rules: load(root),
            file: self::file(root),
            added: Vec::new(),
            skipped: Vec::new(),
        });
    }
    let repo = repo_of(root);
    let file = if crate::spec::is_new_app(&repo) {
        repo.join(crate::spec::RULES)
    } else {
        crate::workspace::append_path(&repo, FILE)?
    };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let mut handle = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&file)
        .with_context(|| format!("opening {}", file.display()))?;
    handle
        .lock()
        .with_context(|| format!("locking {}", file.display()))?;
    let mut text = String::new();
    handle
        .read_to_string(&mut text)
        .with_context(|| format!("reading {}", file.display()))?;
    let mut have = parse(&text);
    let mut added = Vec::new();
    let mut skipped = Vec::new();
    for rule in rules {
        if have.contains(&rule) {
            skipped.push(rule);
        } else {
            have.push(rule.clone());
            added.push(rule);
        }
    }
    if !added.is_empty() {
        let mut tail = String::new();
        if text.is_empty() {
            tail.push_str(HEADER);
        } else if !text.ends_with('\n') {
            tail.push('\n');
        }
        for rule in &added {
            tail.push_str(&format!("- {rule}\n"));
        }
        handle
            .seek(SeekFrom::End(0))
            .and_then(|_| handle.write_all(tail.as_bytes()))
            .with_context(|| format!("writing {}", file.display()))?;
    }
    Ok(RulesOutcome {
        file,
        rules: have,
        added,
        skipped,
    })
}

/// The `## Project rules` section of an agent prompt; empty when the repository has none.
pub fn section(root: &Path) -> String {
    let rules = load(root);
    if rules.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "## Project rules\n\nFrom `{}`: behavior the port must keep exactly, learned from \
         corrections. Follow every one.\n\n",
        relative(&repo_of(root))
    );
    for rule in rules {
        out.push_str(&format!("- {rule}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_bullets_and_anything_else_is_kept_as_written() {
        let dir = crate::app::temp_dir("rules-load").unwrap();
        std::fs::create_dir_all(dir.join("rust")).unwrap();
        std::fs::write(
            dir.join(FILE),
            "# Port rules\n\nSome text.\n\n- keep trailing spaces\n  - nested still counts\n-\n",
        )
        .unwrap();
        assert_eq!(load(&dir), ["keep trailing spaces", "nested still counts"]);
        let out = add(&dir, &["one  more\nrule".into()]).unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(out.added, ["one more rule"]);
        assert!(text.starts_with("# Port rules\n\nSome text."), "{text}");
        assert!(text.ends_with("-\n- one more rule\n"), "{text}");
    }

    #[test]
    fn a_rule_written_by_hand_is_read_whole() {
        let dir = crate::app::temp_dir("rules-by-hand").unwrap();
        std::fs::create_dir_all(dir.join("rust")).unwrap();
        std::fs::write(
            dir.join(FILE),
            "# Port rules\n\n- Dates are printed in UTC, never in the\n  local time zone.\n\
             Not indented, so not part of it.\n* Keep the trailing newline.\n- keep  key order\n",
        )
        .unwrap();
        let rules = load(&dir);
        let out = add(&dir, &["keep key order".into()]).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            rules,
            [
                "Dates are printed in UTC, never in the local time zone.",
                "Keep the trailing newline.",
                "keep key order",
            ]
        );
        assert_eq!(out.skipped, ["keep key order"]);
        assert!(out.added.is_empty());
    }

    #[test]
    fn a_rules_file_a_windows_editor_saved_keeps_every_rule() {
        let dir = crate::app::temp_dir("rules-encoded").unwrap();
        std::fs::create_dir_all(dir.join("rust")).unwrap();
        let path = dir.join(FILE);
        let rules = ["keep the empty array first", "tabs count as one column"];
        // Notepad saves UTF-8 with a byte-order mark; Windows PowerShell 5's `>` and `Out-File`
        // save UTF-16 with one. The first line here is a rule and not a heading, as in a file
        // written by hand or emptied and started again.
        for text in [
            format!("- {}\n- {}\n", rules[0], rules[1]),
            format!("# Port rules\n\n- {}\n- {}\n", rules[0], rules[1]),
        ] {
            std::fs::write(&path, format!("\u{feff}{text}").as_bytes()).unwrap();
            let marked = load(&dir);
            let wide: Vec<u8> = format!("\u{feff}{text}")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            std::fs::write(&path, wide).unwrap();
            let utf16 = load(&dir);
            let asked = section(&dir);
            assert_eq!(
                marked, rules,
                "a byte-order mark is not part of the first rule ({text:?})"
            );
            assert_eq!(
                utf16, rules,
                "a UTF-16 rules file keeps its rules ({text:?})"
            );
            assert!(
                utf16.iter().all(|r| asked.contains(&format!("- {r}\n"))),
                "an agent prompt keeps every rule ({text:?}): {asked}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rules_added_at_once_are_all_kept() {
        for run in 0..50 {
            let dir = crate::app::temp_dir(&format!("rules-race-{run}")).unwrap();
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let handles: Vec<_> = ["rule one", "rule two"]
                .into_iter()
                .map(|rule| {
                    let (dir, barrier) = (dir.clone(), barrier.clone());
                    std::thread::spawn(move || {
                        barrier.wait();
                        add(&dir, &[rule.to_string()]).unwrap()
                    })
                })
                .collect();
            for h in handles {
                h.join().unwrap();
            }
            let rules = load(&dir);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(rules.len(), 2, "run {run}: {rules:?}");
        }
    }

    #[test]
    fn a_new_apps_section_names_its_own_rules_file() {
        let root = crate::app::temp_dir("rules-new-app").unwrap();
        let app = root.join("demo");
        crate::spec::new_app(&app, Some("demo")).unwrap();
        let out = add(&app, &["keep it".to_string()]).unwrap();
        let text = section(&app);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(
            out.file.ends_with(crate::spec::RULES),
            "{}",
            out.file.display()
        );
        assert!(text.contains(crate::spec::RULES), "{text}");
        assert!(!text.contains(FILE), "{text}");
    }

    #[test]
    fn a_crate_folder_whose_manifest_does_not_parse_still_stands_for_its_repository() {
        let repo = crate::app::temp_dir("rules-broken-manifest").unwrap();
        let crate_dir = repo.join("rust/one");
        std::fs::create_dir_all(&crate_dir).unwrap();
        let write = |text: &str| std::fs::write(crate_dir.join(MANIFEST), text).unwrap();
        // Valid JSON that `Manifest::load` refuses, with a `root` that names the repository.
        write("{\"schema\": \"x\", \"root\": \"../..\"}\n");
        let named = repo_of(&crate_dir);
        // A `root` that names no folder says nothing about which repository this is.
        write("{\"schema\": \"x\", \"root\": \"../../missing\"}\n");
        let missing = repo_of(&crate_dir);
        // No JSON at all: nothing left to read.
        write("{ not json\n");
        let garbage = repo_of(&crate_dir);
        use crate::walk::Canonical as _;
        let expected = repo.canonical().unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
        assert_eq!(named, expected);
        assert_eq!(missing, crate_dir);
        assert_eq!(garbage, crate_dir);
    }

    #[test]
    fn no_rules_no_section() {
        let dir = crate::app::temp_dir("rules-none").unwrap();
        assert_eq!(section(&dir), "");
        let out = add(&dir, &[]).unwrap();
        assert!(out.rules.is_empty());
        assert!(!dir.join(FILE).exists(), "reading writes nothing");
        assert!(add(&dir, &["  ".into()]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
