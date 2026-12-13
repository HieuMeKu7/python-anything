//! Workspace selection and migration through the default TS -> py-worker bridge.
mod common;

use python_anything::walk::Canonical;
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
    // The APIs resolve the repository, but the input temp directory may be a symlink.
    let resolved = root.canonical().unwrap();
    let older = audit::Entry {
        command: "enable".into(),
        ..Default::default()
    };
    audit::append(&root, &older).unwrap();
    rules::add(&root, &["Old rule".into()]).unwrap();
    let legacy = fs::read(root.join("rust/audit.jsonl")).unwrap();
    bridge(&root);
    let log = audit::read(&root).unwrap();
    assert_eq!(log.file, resolved.join("rust/audit.jsonl"));
    assert_eq!(log.entries.as_slice(), std::slice::from_ref(&older));
    assert_eq!(rules::load(&root), ["Old rule"]);
    assert!(!root.join("python/audit.jsonl").exists());
    let newer = audit::Entry {
        command: "gate".into(),
        ..Default::default()
    };
    audit::append(&root, &newer).unwrap();
    let log = audit::read(&root).unwrap();
    assert_eq!(log.file, resolved.join("python/audit.jsonl"));
    assert_eq!(log.entries, [older, newer]);
    assert_eq!(fs::read(root.join("rust/audit.jsonl")).unwrap(), legacy);
    let rules = rules::add(&root.join("python/stats-py"), &["New rule".into()]).unwrap();
    assert_eq!(rules.file, resolved.join("python/RULES.md"));
    assert_eq!(rules.rules, ["Old rule", "New rule"]);
    assert!(rules::section(&root).contains("python/RULES.md"));
}

#[test]
fn a_python_workspace_keeps_its_map_and_ledger_with_its_ports() {
    let root = repo("reports");
    bridge(&root);
    let map = port_map::map(&root, &[]).unwrap();
    let path = port_map::write(&map, &root).unwrap();
    // Map keeps the OS canonical form, including the verbatim prefix on Windows.
    assert_eq!(
        path,
        root.canonicalize().unwrap().join("python/PORT_MAP.md")
    );
    let md = fs::read_to_string(path).unwrap();
    assert!(
        md.contains("a Python port") && md.contains("port.py"),
        "{md}"
    );
    let ledger = obligations::ledger(&root, None).unwrap();
    assert_eq!(
        obligations::write(&root, &ledger).unwrap(),
        root.canonical().unwrap().join("python/OBLIGATIONS.json")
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

fn rpc(name: &str, args: serde_json::Value) -> serde_json::Value {
    python_anything::mcp::handle(&serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":name,"arguments":args}
    }))
    .unwrap()["result"]
        .clone()
}

#[test]
fn python_go_uses_analyze_and_only_switches_matching_code() {
    use serde_json::json;
    if !common::have("node") || !common::have("mkfifo") || !common::python_gate_tools() {
        return;
    }
    let root = repo("go");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"name":"text","type":"module"}"#,
    )
    .unwrap();
    let file = root.join("src/text.ts");
    let src = "export function shout(text: string): string {\n  return text.toUpperCase() + \"!\";\n}\n\nexport function checked(n: number): number {\n  if (n < 0) throw new RangeError(\"negative: \" + n);\n  return n * 2;\n}\n";
    fs::write(&file, src).unwrap();
    rules::add(&root, &["Preserve RangeError".into()]).unwrap();
    let plan = python_anything::analyze::analyze(&root).unwrap();
    let unit = &plan.start_here[0];
    let args = json!({"root":&*root,"count":35});
    let run = || rpc("go", args.clone());
    let waiting = run();
    assert_eq!(
        waiting["structuredContent"]["stage"], "waiting_for_port",
        "{waiting}"
    );
    assert_eq!(waiting["structuredContent"]["verdict"], "pending");
    assert_eq!(waiting["structuredContent"]["pick"]["file"], *unit);
    assert!(waiting["structuredContent"].get("speedup").is_none());
    let dir = root.join("python/text-py");
    let task = fs::read_to_string(dir.join("TASK.md")).unwrap();
    assert!(
        task.contains("text_py/port.py") && task.contains("Preserve RangeError"),
        "{task}"
    );
    let orig_cases = fs::read(dir.join("cases.jsonl")).unwrap();
    let port = dir.join("text_py/port.py");
    let good = "from . import _pyjs as pyjs\n\n\ndef shout(text: str) -> str:\n    return text.upper() + \"!\"\n\n\ndef checked(n: float) -> float:\n    if n < 0:\n        raise pyjs.RangeError(f\"negative: {pyjs.number_to_string(n)}\")\n    return n * 2\n";
    fs::write(&port, good.replace("n * 2", "n * 3")).unwrap();
    let bad_version = python_anything::state::port_version(&dir);
    let wrong = run();
    assert_eq!(wrong["isError"], true, "{wrong}");
    assert_eq!(wrong["structuredContent"]["stage"], "mismatch", "{wrong}");
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    // A correct result alone cannot authorize a switch. Only the return
    // annotation is missing: the same recording matches, but strict typing fails.
    fs::write(&port, good.replace(" -> float:", ":")).unwrap();
    let untyped = run();
    let verdict = &untyped["structuredContent"];
    assert_eq!(untyped["isError"], true, "{untyped}");
    assert_eq!(verdict["stage"], "gate_failed", "{untyped}");
    assert_eq!(verdict["matched"], verdict["cases"], "{untyped}");
    assert!(
        verdict["failed_checks"].to_string().contains("types"),
        "{untyped}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    assert_eq!(fs::read(dir.join("cases.jsonl")).unwrap(), orig_cases);
    fs::write(&port, good).unwrap();
    assert_ne!(bad_version, python_anything::state::port_version(&dir));
    let out = common::cli()
        .arg("go")
        .arg(&*root)
        .arg("--json")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let got: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(got["stage"], "on", "{got}");
    assert_eq!(got["matched"], got["cases"]);
    assert_ne!(fs::read_to_string(&file).unwrap(), src);
    let card = rpc("report", json!({"crate":dir}));
    assert_eq!(card["isError"], false, "{card}");
    let report = &card["structuredContent"];
    assert_eq!(report["enabled"], true);
    assert!(report.get("speedup").is_none() && report.get("bench").is_none());
    assert_eq!(report["matched"], got["cases"]);
    for path in ["report/card.svg", "report/REPORT.md"] {
        let text = fs::read_to_string(dir.join(path)).unwrap();
        assert!(
            text.contains("Python") && !text.to_lowercase().contains("speedup"),
            "{text}"
        );
    }
    assert!(
        audit::read(&root)
            .unwrap()
            .entries
            .iter()
            .any(|e| e.command == "go")
    );
    let mapped = port_map::map(&root, &[]).unwrap();
    assert_eq!(mapped.ported_units(), 1);
    assert!(mapped.ports[0].in_rust.is_empty());
    assert!(mapped.ports[0].in_python.contains(&"checked".into()));
    let shown = port_map::markdown(&mapped);
    assert!(
        shown.contains("In Python") && !shown.contains("speedup") && !shown.contains("Speed:"),
        "{shown}"
    );
    assert!(audit::text(&audit::read(&root).unwrap()).contains("in Python"));
    let off = rpc("disable", json!({"crate":dir}));
    assert_eq!(off["isError"], false, "{off}");
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    assert_eq!(fs::read(dir.join("cases.jsonl")).unwrap(), orig_cases);
    fs::write(&file, src.replace("n * 2", "n * 4")).unwrap();
    let stale = run();
    assert_eq!(stale["isError"], true, "{stale}");
    assert!(stale.to_string().contains("refusing to replace"), "{stale}");
    assert_eq!(fs::read(dir.join("cases.jsonl")).unwrap(), orig_cases);
}

#[test]
fn mcp_accepts_explicit_worker_and_brief_shows_python_signatures() {
    use serde_json::json;
    let root = repo("brief");
    fs::write(root.join("package.json"), r#"{"name":"async"}"#).unwrap();
    fs::write(
        root.join("echo.ts"),
        "export async function echoName(name: string): Promise<string> { return name; }\n",
    )
    .unwrap();
    let out = rpc(
        "bridge",
        json!({"root":&*root,"unit":"echo.ts","kind":"py-worker"}),
    );
    assert_eq!(out["isError"], false, "{out}");
    let port = root.join("python/echo-py");
    let brief = common::cli().arg("brief").arg(&port).output().unwrap();
    let text = String::from_utf8(brief.stdout).unwrap();
    assert!(
        text.contains("echo_py/port.py") && text.contains("async def echo_name("),
        "{text}"
    );
    let mcp = rpc("brief", json!({"crate":port}));
    assert_eq!(
        mcp["structuredContent"]["text"].as_str().unwrap().trim(),
        text.trim()
    );
    let worker = rpc("explain", json!({"topic":"worker"}));
    let guide = worker["structuredContent"]["text"].as_str().unwrap();
    assert!(
        guide.contains("text_py/port.py") && guide.contains("mypy"),
        "{guide}"
    );
    // A saved verdict belongs to the exact runtime and dependency policy, too.
    let version = || python_anything::state::port_version(&port);
    let before = version();
    fs::write(port.join("echo_py/_pyjs/VERSION"), "different").unwrap();
    let changed = version();
    assert_ne!(before, changed);
    fs::write(port.join("pyproject.toml"), "[project]\nname = 'other'\n").unwrap();
    assert_ne!(changed, version());
    let classes = repo("class-brief");
    bridge(&classes);
    let summary = common::cli()
        .arg("brief")
        .arg(classes.join("python/stats-py"))
        .output()
        .unwrap();
    let text = String::from_utf8(summary.stdout).unwrap();
    assert!(
        text.contains("def __init__(") && text.contains("def ") && !text.contains("src/port.rs"),
        "{text}"
    );
}

#[test]
fn python_go_keeps_analyze_order_and_reuses_only_the_matching_workspace() {
    use serde_json::json;
    if !common::have("node") {
        return;
    }
    let root = repo("ordered");
    fs::write(
        root.join("package.json"),
        r#"{"name":"ordered","type":"module"}"#,
    )
    .unwrap();
    for name in ["last", "first"] {
        fs::write(
            root.join(format!("{name}.ts")),
            format!("export function {name}(x: string): string {{ return x + x; }}\n"),
        )
        .unwrap();
    }
    let plan = python_anything::analyze::analyze(&root).unwrap();
    assert!(plan.start_here.len() >= 2, "{:?}", plan.start_here);
    let first = &plan.start_here[0];
    let second = &plan.start_here[1];
    let args = json!({"root":&*root,"count":32});
    let start = rpc("go", args.clone());
    assert_eq!(
        start["structuredContent"]["pick"]["file"], *first,
        "{start}"
    );
    let first_dir = root
        .join("python")
        .join(python_anything::py_worker::default_name(first));
    let second_dir = root
        .join("python")
        .join(python_anything::py_worker::default_name(second));
    assert!(!second_dir.exists());
    let original = fs::read(first_dir.join("cases.jsonl")).unwrap();
    let again = rpc("go", args);
    assert_eq!(
        again["structuredContent"]["pick"]["file"], *first,
        "{again}"
    );
    assert_eq!(fs::read(first_dir.join("cases.jsonl")).unwrap(), original);
    let explicit = rpc("go", json!({"root":&*root,"function":second,"count":32}));
    assert_eq!(
        explicit["structuredContent"]["pick"]["file"], *second,
        "{explicit}"
    );
    assert!(second_dir.join("cases.jsonl").is_file());
}
