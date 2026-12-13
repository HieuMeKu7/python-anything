//! Exercise success-stream shape with real PowerShell, not a reconstructed
//! stream inferred from the scalar assignment. Native Windows has its own suite.
#![cfg(unix)]
mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const ORIGINAL: &str = include_str!("fixtures/lib/powershell/lib/Labels.ps1");
const INPUTS: &str = include_str!("fixtures/lib/powershell/inputs.jsonl");
const PROBE: &str = include_str!("fixtures/lib/powershell/probe.ps1");
const GOOD: &str = include_str!("fixtures/lib/powershell/ports/labels.py");

fn ready() -> bool {
    common::have_with(
        "pwsh",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "if ($PSVersionTable.PSVersion -lt [version]'7.4') { exit 1 }",
        ],
        "needs PowerShell 7.4 or newer",
    ) && common::python_gate_tools()
}

fn find(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no {name}"))
}

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-powershell-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("lib")).unwrap();
    fs::write(root.join("lib/Labels.ps1"), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    let bin = root.join(".tools");
    fs::create_dir(&bin).unwrap();
    for tool in ["pwsh", "ruff"] {
        symlink(find(tool), bin.join(tool)).unwrap();
    }
    root
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root)
        .env("PATH", root.join(".tools"))
        .env("PYTHON_ANYTHING_PYTHON", find(common::python().unwrap()));
    cmd
}

fn run(root: &Path, args: &[&str]) -> String {
    let out = cli(root).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn report(root: &Path, args: &[&str]) -> Value {
    let text = run(root, args);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn rows(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn check_supplied(root: &Path, evidence: &str) -> usize {
    let cases = rows(evidence);
    assert!(cases.len() > INPUTS.lines().count(), "no generated inputs");
    for c in &cases {
        assert_eq!(c["ps_pipeline"], 1, "{c}");
        assert!(c.get("failure").is_none(), "{c}");
        assert_eq!(c.get("ok").is_some(), c["ps_stream"].is_array(), "{c}");
        assert_ne!(c.get("ok").is_some(), c.get("error_type").is_some(), "{c}");
    }
    let mut supplied: Vec<_> = cases
        .iter()
        .filter(|c| c["from"]["source"] == "inputs")
        .collect();
    supplied.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(supplied.len(), 18);

    // Invoke the unwrapped script independently. Do not put probe output in the recording.
    let out = Command::new("pwsh")
        .current_dir(root)
        .args(["-NoProfile", "-NonInteractive", "-File", "./probe.ps1"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let direct = rows(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(direct.len(), supplied.len());
    for (index, input) in rows(INPUTS).iter().enumerate() {
        let (c, d) = (supplied[index], &direct[index]);
        assert_eq!(c["from"]["line"], index + 1);
        assert_eq!(c["fn"], input["fn"]);
        assert_eq!(c["args"], input["args"]);
        assert_eq!(c["fn"], d["fn"]);
        assert_eq!(d["line"], index + 1);
        for k in ["ok", "error_type", "error"] {
            assert_eq!(c.get(k), d.get(k), "{c}");
        }
        // The order of an object's properties is observable in PowerShell.
        if let Some(items) = d.get("stream") {
            assert_eq!(c["ps_stream"].to_string(), items.to_string(), "{c}");
            assert_eq!(
                c["ps_stream"].as_array().unwrap().len() as u64,
                d["count"].as_u64().unwrap()
            );
        }
    }
    assert_eq!(
        supplied[0]["ok"],
        json!({"i":0, "text":"Alpha", "matched":true})
    );
    assert_eq!(supplied[2]["ok"]["matched"], true);
    assert_eq!(supplied[3]["ps_stream"][1]["text"], "ALPHA");
    assert_eq!(supplied[4]["ok"]["text"], "");
    assert_eq!(
        supplied[5]["ok"], supplied[0]["ok"],
        "explicit null switch is false"
    );
    assert_eq!(
        supplied[6]["error_type"],
        "System.InvalidOperationException"
    );
    assert_eq!(supplied[6]["error"], "negative count");
    assert_eq!(supplied[7]["ok"]["text"], "ßETA");
    assert_eq!(supplied[10]["ps_stream"], json!([]));
    assert_eq!(supplied[11]["ok"]["text"], "ALPHA");
    assert_eq!(supplied[13]["error"], "at most two labels");
    assert_eq!(supplied[14].get("ok"), Some(&Value::Null));
    assert_eq!(supplied[15].get("ok"), Some(&Value::Null));
    assert_eq!(supplied[16]["ok"], json!([1, 2]));
    assert_eq!(supplied[17]["ok"], json!([1, 2]));
    for (row, stream) in
        supplied[14..]
            .iter()
            .zip([json!([]), json!([null]), json!([[1, 2]]), json!([1, 2])])
    {
        assert_eq!(row["ps_stream"], stream);
    }
    cases.len()
}

fn bridge(root: &Path) -> PathBuf {
    run(
        root,
        &[
            "bridge",
            ".",
            "lib/Labels.ps1",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.exports.len(), 2);
    assert!(m.js_only.is_empty());
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    let wrapper =
        fs::read_to_string(port.join(python_anything::codegen_powershell::wrapper_path(&m)))
            .unwrap();
    assert!(wrapper.contains("[switch]$Upper") && wrapper.contains("[int]$Count = 1"));
    let implementation = port
        .join(python_anything::py_worker::package(&m))
        .join("port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    for signature in GOOD.lines().filter(|line| line.starts_with("def ")) {
        assert!(stub.contains(signature), "{stub}");
    }
    implementation
}

#[test]
fn powershell_replays_each_success_item_and_checks_fresh_inputs() {
    if !ready() {
        return;
    }
    let root = project("oracle");
    fs::write(root.join("probe.ps1"), PROBE).unwrap();
    let implementation = bridge(&root);
    let port = root.join("port");
    run(
        &root,
        &[
            "record",
            "port",
            "--messages",
            "--count",
            "20",
            "--inputs",
            "inputs.jsonl",
        ],
    );
    let evidence = fs::read_to_string(port.join("cases.jsonl")).unwrap();
    let fingerprint = fs::read(port.join("recorded-from.json")).unwrap();
    let n = check_supplied(&root, &evidence);
    fs::write(implementation, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let diff = report(&root, &["diff", "port", "--json"]);
    assert_eq!(diff["passed"], n, "{diff:#}");
    assert_eq!(diff["total"], n);
    assert_eq!(diff["failed"], 0);
    let gate = report(&root, &["gate", "port", "--held-out-seed", "7", "--json"]);
    assert_eq!(gate["passed"], true, "{gate:#}");
    assert_eq!(gate["behavior"], json!({"matched":n, "total":n}));
    let comparison = &gate["comparison"];
    assert_eq!(comparison["messages"], true);
    assert_eq!(comparison["ignore_key_order"], false);
    for key in ["dropped", "known_diffs", "unchecked_messages"] {
        assert_eq!(comparison[key], 0);
    }
    let checks = gate["checks"].as_array().unwrap();
    let detail = |name: &str| {
        checks
            .iter()
            .find(|c| c["name"] == name && c["passed"] == true)
            .unwrap_or_else(|| panic!("missing {name}: {gate:#}"))["detail"]
            .as_str()
            .unwrap()
    };
    for name in ["recording", "types", "tests", "isolated", "coverage"] {
        detail(name);
    }
    assert!(detail("generated").contains("ps/"));
    assert!(
        regex::Regex::new(
            r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original"
        )
        .unwrap()
        .is_match(detail("held-out")),
        "{gate:#}"
    );
    for op in ["enable", "shadow"] {
        let out = cli(&root).args([op, "port"]).output().unwrap();
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("PowerShell Python worker"),
            "{out:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(root.join("lib/Labels.ps1")).unwrap(),
        ORIGINAL
    );
    assert_eq!(
        fs::read_to_string(port.join("cases.jsonl")).unwrap(),
        evidence
    );
    assert_eq!(
        fs::read(port.join("recorded-from.json")).unwrap(),
        fingerprint
    );
}

#[test]
fn native_evidence_is_not_a_pipeline_recording() {
    if !ready() {
        return;
    }
    let root = project("legacy");
    run(&root, &["bridge", ".", "lib/Labels.ps1", "--out", "native"]);
    let native = root.join("native");
    assert_eq!(Manifest::load(&native).unwrap().kind, Kind::Ffi);
    assert!(native.join("src/port.rs").is_file());
    run(
        &root,
        &[
            "record",
            "native",
            "--messages",
            "--count",
            "0",
            "--inputs",
            "inputs.jsonl",
        ],
    );
    let original = fs::read_to_string(native.join("cases.jsonl")).unwrap();
    let old = rows(&original);
    assert_eq!(old.len(), 18);
    assert!(
        old.iter()
            .all(|c| c.get("ps_stream").is_none() && c.get("ps_pipeline").is_none())
    );
    let implementation = bridge(&root);
    fs::write(implementation, GOOD).unwrap();
    // A fresh destination, never replace an existing recording or add metadata to the old one.
    let dest = root.join("port/cases.jsonl");
    assert!(!dest.exists());
    fs::copy(native.join("cases.jsonl"), &dest).unwrap();
    run(&root, &["build", "port"]);
    let out = cli(&root).args(["diff", "port"]).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("fresh pipeline evidence") && err.contains("record"),
        "{err}"
    );
    assert_eq!(fs::read_to_string(dest).unwrap(), original);
    assert_eq!(
        fs::read_to_string(native.join("cases.jsonl")).unwrap(),
        original
    );
}

#[test]
fn strict_powershell_selftest_requires_all_controls_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    let result = report(
        &root,
        &["selftest", "--lang", "powershell", "--strict", "--json"],
    );
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "silence-as-null",
        "null-as-silence",
        "unrolled-array",
        "boxed-stream",
        "wrong-switch",
        "wrong-case",
        "key-order",
        "wrong-error-message",
        "worker-failure",
        "no-result",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "PowerShell to Python");
        assert_eq!(row["id"], id);
        let (by, status) = match id {
            "good-port" => ("gate passed", "passed"),
            "wrong-types" => ("gate: types", "caught"),
            _ => ("diff", "caught"),
        };
        assert_eq!(row["by"], by);
        assert_eq!(row["status"], status);
    }
}
