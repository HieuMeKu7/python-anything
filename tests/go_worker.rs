//! Complete Go results including partial returns on errors, under pure Go.
//! The CLI sees only Go and ruff on PATH, plus an explicit Python interpreter.
#![cfg(unix)]
mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const ORIGINAL: &str = include_str!("fixtures/lib/go/arithmetic/arithmetic.go");
const INPUTS: &str = include_str!("fixtures/lib/go/inputs.jsonl");
const MODULE: &str = include_str!("fixtures/lib/go/go.mod");
const GOOD: &str = include_str!("fixtures/lib/go/ports/arithmetic.py");

fn ready() -> bool {
    common::have("go") && common::python_gate_tools()
}

fn find(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no {name}"))
}

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-go-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("arithmetic")).unwrap();
    fs::write(root.join("go.mod"), MODULE).unwrap();
    fs::write(root.join("arithmetic/arithmetic.go"), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    let bin = root.join(".tools");
    fs::create_dir(&bin).unwrap();
    for tool in ["go", "ruff"] {
        symlink(find(tool), bin.join(tool)).unwrap();
    }
    root
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root)
        .env("PATH", root.join(".tools"))
        .env("CGO_ENABLED", "0")
        .env("GOTOOLCHAIN", "local")
        .env("GOENV", "off")
        .env("GOWORK", "off")
        .env("GOPROXY", "off")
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

fn check_supplied(evidence: &str) -> usize {
    let cases = rows(evidence);
    assert!(cases.len() > INPUTS.lines().count(), "no generated inputs");
    for c in &cases {
        assert_eq!(c["go_tuple"], 1, "{c}");
        assert_eq!(c["post"], true, "{c}");
        assert!(c.get("failure").is_none(), "{c}");
        assert_ne!(c.get("ok").is_some(), c.get("error").is_some(), "{c}");
        let slots = c.get("ok").unwrap_or(&c["partial"]).as_array().unwrap();
        assert_eq!(slots.len(), 2);
        assert!(slots.iter().all(Value::is_i64));
        if c.get("error").is_some() {
            assert!(c["sentinel"].is_string(), "{c}");
            assert_eq!(c["go_error"]["is"], json!([c["sentinel"]]), "{c}");
            assert_eq!(c["go_error"]["type"], "*errors.errorString", "{c}");
        } else {
            for key in ["partial", "go_error", "sentinel"] {
                assert!(c.get(key).is_none(), "stray {key}: {c}");
            }
        }
    }
    let mut supplied: Vec<_> = cases
        .iter()
        .filter(|c| c["from"]["source"] == "inputs")
        .collect();
    supplied.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(supplied.len(), 16);
    for (index, input) in rows(INPUTS).iter().enumerate() {
        let c = supplied[index];
        assert_eq!(c["from"]["line"], index + 1);
        assert_eq!(c["fn"], input["fn"]);
        assert_eq!(c["args"], input["args"]);
    }
    let exact = 9_007_199_254_740_993_i64;
    for (line, q, r) in [
        (1_usize, -2, -1),
        (2, -2, 1),
        (3, exact, 0),
        (4, -exact, 0),
        (5, exact / 2, 1),
        (6, -exact / 2, -1),
        (8, i64::MIN, 0),
        (9, i64::MAX / 2, 1),
        (10, i64::MIN / 7, -1),
        (14, 2, 1),
        (15, -2, -1),
    ] {
        assert_eq!(supplied[line - 1]["ok"], json!([q, r]), "manual row {line}");
    }
    for (line, q, r, name, message) in [
        (7_usize, 0, 0, "ErrZero", "division by zero"),
        (11, 17, -3, "ErrNegative", "negative group count"),
        (12, 17, 0, "ErrNoGroups", "division by zero"),
        (13, -exact, 0, "ErrNoGroups", "division by zero"),
        (16, i64::MIN, -1, "ErrNegative", "negative group count"),
    ] {
        let c = supplied[line - 1];
        assert_eq!(c["error"], message);
        assert_eq!(c["sentinel"], name);
        assert_eq!(c["partial"], json!([q, r]), "manual row {line}");
        assert_eq!(
            c["go_error"],
            json!({"type":"*errors.errorString","is":[name]})
        );
    }
    cases.len()
}

fn bridge(root: &Path) -> PathBuf {
    run(
        root,
        &[
            "bridge",
            ".",
            "arithmetic/arithmetic.go",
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
    assert!(port.join("go/wrapper.go").is_file());
    assert!(!port.join("go/go.mod").exists());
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
fn go_replays_exact_result_tuples_and_checks_fresh_inputs_without_cgo() {
    if !ready() {
        return;
    }
    let root = project("oracle");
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
    let n = check_supplied(&evidence);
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
    assert!(detail("generated").contains("go/"));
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
            String::from_utf8_lossy(&out.stderr).contains("Go Python worker"),
            "{out:?}"
        );
    }
    assert_eq!(fs::read_to_string(root.join("go.mod")).unwrap(), MODULE);
    assert_eq!(
        fs::read_to_string(root.join("arithmetic/arithmetic.go")).unwrap(),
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
fn native_evidence_cannot_prove_partial_error_returns() {
    if !ready() {
        return;
    }
    let root = project("legacy");
    run(
        &root,
        &["bridge", ".", "arithmetic/arithmetic.go", "--out", "native"],
    );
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
    assert_eq!(old.len(), 16);
    assert!(old.iter().all(|c| c.get("go_tuple").is_none()
        && c.get("partial").is_none()
        && c.get("go_error").is_none()));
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
        err.contains("fresh recording with complete result tuples") && err.contains("record"),
        "{err}"
    );
    assert_eq!(fs::read_to_string(dest).unwrap(), original);
    assert_eq!(
        fs::read_to_string(native.join("cases.jsonl")).unwrap(),
        original
    );
}

#[test]
fn strict_go_selftest_requires_all_controls_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    let result = report(&root, &["selftest", "--lang", "go", "--strict", "--json"]);
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "integer-precision",
        "floor-division",
        "integer-overflow",
        "wrong-float",
        "wrong-bool",
        "wrong-arity",
        "zeroed-partial",
        "wrong-sentinel",
        "error-text",
        "worker-failure",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "Go to Python");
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
