//! Workspace selection and migration through the default TS -> py-worker bridge.
mod common;

use python_anything::{audit, bridge::PYTHON_DIR_MARKER, obligations, port_map, rules};
use std::{fs, path::Path};

fn repo(name: &str) -> common::Scratch {
    common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-workspace-{name}-{}",
        std::process::id()
    )))
}

fn bridge(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"name":"stats","version":"1.0.0"}"#,
    )
    .unwrap();
    fs::write(
        root.join("src/stats.ts"),
        include_str!("fixtures/classes/src/stats.ts"),
    )
    .unwrap();
    let output = common::cli()
        .arg("bridge")
        .arg(root)
        .args(["src/stats.ts", "--name", "stats-py"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(root.join("python").join(PYTHON_DIR_MARKER).is_file());
}

#[test]
fn refresh_names_exported_classes() {
    let root = repo("classes");
    bridge(&root);
    let output = common::cli()
        .arg("refresh")
        .arg(root.join("python/stats-py"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("TextStats") && text.contains("LruCache"),
        "{text}"
    );
}

#[test]
fn a_python_workspace_reads_then_preserves_legacy_history() {
    let root = repo("migration");
    let older = audit::Entry {
        command: "enable".into(),
        ..Default::default()
    };
    audit::append(&root, &older).unwrap();
    rules::add(&root, &["Old rule".into()]).unwrap();
    let legacy = fs::read(root.join("rust/audit.jsonl")).unwrap();
    bridge(&root);
    let log = audit::read(&root).unwrap();
    assert_eq!(log.file, root.join("rust/audit.jsonl"));
    assert_eq!(log.entries.as_slice(), std::slice::from_ref(&older));
    assert_eq!(rules::load(&root), ["Old rule"]);
    assert!(!root.join("python/audit.jsonl").exists());
    let newer = audit::Entry {
        command: "gate".into(),
        ..Default::default()
    };
    audit::append(&root, &newer).unwrap();
    let log = audit::read(&root).unwrap();
    assert_eq!(log.file, root.join("python/audit.jsonl"));
    assert_eq!(log.entries, [older, newer]);
    assert_eq!(fs::read(root.join("rust/audit.jsonl")).unwrap(), legacy);
    let rules = rules::add(&root.join("python/stats-py"), &["New rule".into()]).unwrap();
    assert_eq!(rules.file, root.join("python/RULES.md"));
    assert_eq!(rules.rules, ["Old rule", "New rule"]);
    assert!(rules::section(&root).contains("python/RULES.md"));
}

#[test]
fn a_python_workspace_keeps_its_map_and_ledger_with_its_ports() {
    let root = repo("reports");
    bridge(&root);
    let map = port_map::map(&root, &[]).unwrap();
    let path = port_map::write(&map, &root).unwrap();
    assert_eq!(path, root.join("python/PORT_MAP.md"));
    let md = fs::read_to_string(path).unwrap();
    assert!(
        md.contains("a Python port") && md.contains("port.py"),
        "{md}"
    );
    let ledger = obligations::ledger(&root, None).unwrap();
    assert_eq!(
        obligations::write(&root, &ledger).unwrap(),
        root.join("python/OBLIGATIONS.json")
    );
    assert!(!root.join("rust").exists());
}

#[test]
fn python_source_trees_are_not_workspaces() {
    let root = repo("source");
    fs::create_dir(root.join("python")).unwrap();
    rules::add(&root, &["Keep Unicode".into()]).unwrap();
    assert_eq!(rules::file(&root), root.join("rust/RULES.md"));
    assert!(!root.join("python/RULES.md").exists());
}

#[test]
fn decisions_extend_the_old_journal_and_preferred_files_fail_closed() {
    let root = repo("journal");
    bridge(&root);
    fs::create_dir(root.join("rust")).unwrap();
    let old = "## ADR-003: prior history\n";
    fs::write(root.join("rust/DECISIONS.md"), old).unwrap();
    fs::write(
        root.join("rust/obligations-decisions.toml"),
        "# retained note\n",
    )
    .unwrap();
    let ledger = obligations::ledger(&root, None).unwrap();
    let id = ledger.obligations.first().unwrap().id.clone();
    let standing = obligations::standing::standing(&root).unwrap();
    let text = obligations::standing::standing_text(&standing, &root);
    assert!(text.contains("python/obligations-bindings.toml"), "{text}");
    let done =
        obligations::standing::waive(&root, &[id], "A decision for the scratch fixture.").unwrap();
    assert_eq!(done.adr, "ADR-004");
    let journal = fs::read_to_string(root.join("python/DECISIONS.md")).unwrap();
    assert!(
        journal.contains(old) && journal.contains(&done.adr),
        "{journal}"
    );
    assert_eq!(
        fs::read_to_string(root.join("rust/DECISIONS.md")).unwrap(),
        old
    );
    let decisions = root.join("python/obligations-decisions.toml");
    assert!(
        fs::read_to_string(&decisions)
            .unwrap()
            .contains("# retained note")
    );
    assert_eq!(
        obligations::standing::standing(&root).unwrap().waived.len(),
        1
    );
    fs::write(decisions, "bad [toml").unwrap();
    let err = obligations::standing::standing(&root)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("invalid python/obligations-decisions.toml"),
        "{err}"
    );
}

#[test]
fn concurrent_first_appends_preserve_even_torn_legacy_bytes_once() {
    let root = repo("concurrent");
    fs::create_dir(root.join("rust")).unwrap();
    fs::write(root.join("rust/audit.jsonl"), b"torn\xff").unwrap();
    bridge(&root);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| audit::append(&root, &audit::Entry::default()).unwrap());
        }
    });
    let log = audit::read(&root).unwrap();
    assert_eq!(log.entries.len(), 4);
    assert_eq!(log.unreadable, 1);
    assert!(fs::read(&log.file).unwrap().starts_with(b"torn\xff\n"));
    fs::write(&log.file, b"").unwrap();
    assert_eq!(audit::read(&root).unwrap().unreadable, 0);
}
