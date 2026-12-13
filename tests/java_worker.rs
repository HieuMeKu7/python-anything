//! Record a real Java class, then replay its calls through the generated
//! Python worker. The restricted PATH has no Cargo, Node or named pipe tools.
#![cfg(unix)]
mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "units/TextUnits.java";
const ORIGINAL: &str = include_str!("fixtures/lib/java/units/TextUnits.java");
const INPUTS: &str = include_str!("fixtures/lib/java/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/java/ports/text_units.py");

fn ready() -> bool {
    common::have("java") && common::have("javac") && common::python_gate_tools()
}

fn find(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no {name}"))
}

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-java-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("units")).unwrap();
    fs::write(root.join(UNIT), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    let bin = root.join(".tools");
    fs::create_dir(&bin).unwrap();
    for tool in ["java", "javac", "ruff"] {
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

fn check_supplied(evidence: &str) -> usize {
    let cases = rows(evidence);
    assert!(cases.len() > INPUTS.lines().count(), "no generated inputs");
    for c in &cases {
        assert_eq!(c["post"], true, "{c}");
        assert!(c.get("failure").is_none(), "{c}");
        if let Some(ok) = c.get("ok") {
            assert!(ok.as_i64().is_some_and(|v| i32::try_from(v).is_ok()), "{c}");
            assert!(c.get("error").is_none() && c.get("error_type").is_none());
        } else {
            assert_eq!(c["error_type"], "IllegalArgumentException", "{c}");
            assert_eq!(c["error"], "empty text is not allowed", "{c}");
            assert_eq!(c["args"], json!([""]));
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
    // Observe the actual high and low units as well as lengths: substituting
    // U+FFFD for a lone surrogate would still preserve every length.
    for (line, n) in [
        (1_usize, 3),
        (2, 2),
        (3, 4),
        (4, 1),
        (5, 1),
        (7, 0xd800),
        (8, 0xdc00),
        (9, 0xd83d),
        (10, 65),
        (12, 0),
        (13, 0xffff),
        (14, 2),
        (15, 3),
        (16, 0xdc00),
    ] {
        assert_eq!(supplied[line - 1]["ok"], n, "manual row {line}");
    }
    for line in [6, 11] {
        let c = supplied[line - 1];
        assert_eq!(c["error_type"], "IllegalArgumentException");
        assert_eq!(c["error"], "empty text is not allowed");
    }
    cases.len()
}

fn bridge(root: &Path) -> PathBuf {
    run(
        root,
        &["bridge", ".", UNIT, "--kind", "py-worker", "--out", "port"],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.exports.len(), 2);
    assert!(m.js_only.is_empty());
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    assert!(port.join("java/units/TextUnits.java").is_file());
    let implementation = port
        .join(python_anything::py_worker::package(&m))
        .join("port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    for signature in [
        "class IllegalArgumentException(Exception):",
        "def width(text: str) -> int:",
        "def first_unit(text: str) -> int:",
    ] {
        assert!(stub.contains(signature), "{stub}");
    }
    implementation
}

#[test]
fn java_replays_utf16_units_and_checks_held_out_calls_without_jni() {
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
    assert!(detail("generated").contains("java/"));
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
            String::from_utf8_lossy(&out.stderr).contains("Java Python worker"),
            "{out:?}"
        );
    }
    let out = cli(&root)
        .args(["shadow", "port", "--out", "manual-shadow"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Java Python worker"),
        "{out:?}"
    );
    assert!(!root.join("manual-shadow").exists());
    assert_eq!(fs::read_to_string(root.join(UNIT)).unwrap(), ORIGINAL);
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
fn java_keeps_jni_as_default_and_does_not_silently_select_an_overload() {
    if !ready() {
        return;
    }
    let root = project("overload");
    // The source contains a second overload before either bridge is made.
    let overloaded = ORIGINAL.replace(
        "public static int firstUnit",
        "public static int width(int n) { return n; }\n\n    public static int firstUnit",
    );
    fs::write(root.join(UNIT), &overloaded).unwrap();
    run(&root, &["bridge", ".", UNIT, "--out", "native"]);
    run(
        &root,
        &["bridge", ".", UNIT, "--kind", "py-worker", "--out", "port"],
    );
    for (name, kind) in [("native", Kind::Ffi), ("port", Kind::PyWorker)] {
        let m = Manifest::load(&root.join(name)).unwrap();
        assert_eq!(m.kind, kind);
        assert_eq!(m.exports.len(), 1);
        assert_eq!(m.exports[0].name, "firstUnit");
        assert_eq!(m.js_only.len(), 1);
        assert_eq!(m.js_only[0].name, "width");
        assert_eq!(m.js_only[0].reason, python_anything::lang::OVERLOADED);
    }
    assert!(root.join("native/src/port.rs").is_file());
    let wrapper = fs::read_to_string(root.join("port/java/units/TextUnits.java")).unwrap();
    assert!(wrapper.contains("int firstUnit("));
    assert!(!wrapper.contains("int width("));
    assert_eq!(fs::read_to_string(root.join(UNIT)).unwrap(), overloaded);
}

#[test]
fn strict_java_selftest_requires_all_controls_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    let result = report(&root, &["selftest", "--lang", "java", "--strict", "--json"]);
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "code-points",
        "first-code-point",
        "replace-surrogate",
        "wrong-bool",
        "wrong-float",
        "integer-overflow",
        "wrong-error-message",
        "worker-failure",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "Java to Python");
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
