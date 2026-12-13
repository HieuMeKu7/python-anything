//! Record with the real checked C# method; replay against a separate Python adapter.
#![cfg(unix)]
mod common;

use python_anything::bridge::{Kind, Manifest};
use python_anything::py_worker::{digest, package};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "src/Scores.cs";
const LOADER: &str = "cs/Wrapper.cs.in";
const ORIGINAL: &str = include_str!("fixtures/lib/csharp/src/Scores.cs");
const INPUTS: &str = include_str!("fixtures/lib/csharp/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/csharp/ports/scores.py");

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-csharp-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join(UNIT), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn ready() -> bool {
    common::have("dotnet") && common::python_gate_tools()
}

fn find(name: &str) -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|d| d.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no {name}"))
}

fn runtime_tools(root: &Path) {
    let bin = root.join(".tools");
    fs::create_dir(&bin).unwrap();
    // No Cargo, Node or named pipe tools. The .NET SDK must compile and
    // run both drivers without resolving any third-party packages.
    for tool in ["dotnet", "ruff"] {
        symlink(find(tool), bin.join(tool)).unwrap();
    }
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root);
    if root.join(".tools").is_dir() {
        cmd.env("PATH", root.join(".tools"))
            .env("PYTHON_ANYTHING_PYTHON", find(common::python().unwrap()));
    }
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

fn bridge(root: &Path) -> PathBuf {
    run(
        root,
        &["bridge", ".", UNIT, "--kind", "py-worker", "--out", "port"],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.language, python_anything::lang::Lang::Csharp);
    assert_eq!(m.exports.len(), 1);
    assert_eq!(
        m.exports[0].prototype.as_deref(),
        Some("Scores.Add(int? n, int step)")
    );
    assert_eq!(m.exports[0].params[1].default.as_deref(), Some("1"));
    assert!(m.js_only.is_empty());
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    let wrapper = fs::read_to_string(port.join(LOADER)).unwrap();
    assert!(
        wrapper.contains("public static int? Add(int? n, int step = 1)")
            && !wrapper.contains("DllImport"),
        "{wrapper}"
    );
    let implementation = port.join(package(&m)).join("port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    assert!(
        stub.contains("def add(n: int | None, step: int) -> int | None:"),
        "{stub}"
    );
    implementation
}

#[test]
fn csharp_adapter_is_pinned_and_refresh_preserves_the_port() {
    let root = project("pins");
    let implementation = bridge(&root);
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    let pins = &m.py_runtime.as_ref().unwrap().digests;
    assert_eq!(pins.len(), 4);
    assert!(pins.contains_key(LOADER));
    assert!(pins.contains_key("bridge/worker.py"));
    for (file, hash) in pins {
        let text = fs::read_to_string(port.join(file)).unwrap();
        assert_eq!(
            &digest(text.replace("\r\n", "\n").as_bytes()),
            hash,
            "{file}"
        );
    }
    fs::write(&implementation, GOOD).unwrap();
    fs::write(port.join(LOADER), "// stale\n").unwrap();
    run(&root, &["refresh", "port"]);
    assert_eq!(fs::read_to_string(implementation).unwrap(), GOOD);
    assert_eq!(digest(&fs::read(port.join(LOADER)).unwrap()), pins[LOADER]);
    assert_eq!(Manifest::load(&port).unwrap().py_runtime, m.py_runtime);
}

fn int32(n: &Value) -> i32 {
    i32::try_from(n.as_i64().unwrap()).unwrap()
}

fn check_recording(evidence: &str) -> usize {
    let cases: Vec<Value> = evidence
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert!(
        cases.len() > INPUTS.lines().count(),
        "missing generated inputs"
    );
    let mut manual = Vec::new();
    let omitted = json!({"$undefined":true});
    for c in &cases {
        assert_eq!(c["fn"], "Add");
        assert_eq!(c["post"], true);
        assert_eq!(c["cs_int"], 1);
        assert!(c.get("failure").is_none(), "{c}");
        let args = c["args"].as_array().unwrap();
        assert!((1..=2).contains(&args.len()), "{c}");
        let step = match args.get(1) {
            None => 1,
            Some(v) if *v == omitted => 1,
            Some(v) => int32(v),
        };
        let expected = if args[0].is_null() {
            Some(Value::Null)
        } else {
            int32(&args[0]).checked_add(step).map(Value::from)
        };
        // An explicit null is a value. Missing output is never a successful null.
        assert_eq!(c.get("ok"), expected.as_ref(), "{c}");
        if expected.is_none() {
            assert_eq!(c["error_type"], "System.OverflowException");
            assert!(c["error"].as_str().is_some_and(|s| !s.is_empty()));
        } else {
            assert!(
                c.get("error").is_none() && c.get("error_type").is_none(),
                "{c}"
            );
        }
        if c["from"]["source"] == "inputs" {
            manual.push(c);
        }
    }
    manual.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(manual.len(), 12);
    for (index, input) in INPUTS.lines().enumerate() {
        let supplied: Value = serde_json::from_str(input).unwrap();
        assert_eq!(manual[index]["from"]["line"], index + 1);
        assert_eq!(manual[index]["args"], supplied["args"]);
    }
    cases.len()
}

#[test]
fn csharp_checks_nullable_binding_and_signed_overflow_with_real_held_out_inputs() {
    if !ready() {
        return;
    }
    let root = project("oracle");
    runtime_tools(&root);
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
    let n = check_recording(&evidence);
    let original = port.join(".python-anything/cs-worker-source");
    let project = fs::read_to_string(original.join("Driver.csproj")).unwrap();
    assert!(project.contains("Scores.cs") && !project.contains("Wrapper.cs.in"));
    assert!(!project.contains("PackageReference"));
    let compiled = fs::read_to_string(original.join("Driver.cs")).unwrap();
    assert!(compiled.contains("worker-source") && !compiled.contains("NativeLibrary"));
    // No source driver assembly is needed for diff. Keep the original source
    // untouched for gate's fresh calls, and keep the DLL for diagnostics.
    fs::rename(original.join("bin"), original.join("record-only")).unwrap();
    fs::write(implementation, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let diff = report(&root, &["diff", "port", "--json"]);
    assert_eq!(diff["passed"], n, "{diff:#}");
    assert_eq!(diff["total"], n);
    assert_eq!(diff["failed"], 0);
    let gate = report(&root, &["gate", "port", "--held-out-seed", "7", "--json"]);
    assert_eq!(gate["passed"], true, "{gate:#}");
    assert_eq!(gate["behavior"], json!({"matched":n, "total":n}));
    for key in ["dropped", "known_diffs", "unchecked_messages"] {
        assert_eq!(gate["comparison"][key], 0);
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
    assert!(detail("generated").contains(LOADER));
    assert!(
        regex::Regex::new(
            r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original"
        )
        .unwrap()
        .is_match(detail("held-out")),
        "{gate:#}"
    );
    for args in [
        &["enable", "port"][..],
        &["shadow", "port", "--out", "manual-shadow"][..],
    ] {
        let out = cli(&root).args(args).output().unwrap();
        assert!(!out.status.success(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("C# Python worker"),
            "{out:?}"
        );
    }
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
fn csharp_refuses_a_partial_recording_instead_of_defaulting_missing_or_invalid_arguments() {
    if !ready() {
        return;
    }
    let root = project("binding");
    runtime_tools(&root);
    bridge(&root);
    fs::write(
        root.join("invalid.jsonl"),
        r#"{"fn":"Add","args":[0]}
{"fn":"Add","args":[]}
{"fn":"Add","args":[0,null]}
{"fn":"Add","args":[2147483648]}
{"fn":"Add","args":[true]}
"#,
    )
    .unwrap();
    let out = cli(&root)
        .args([
            "record",
            "port",
            "--count",
            "0",
            "--inputs",
            "invalid.jsonl",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("refused incomplete worker evidence"),
        "{out:?}"
    );
    assert!(!root.join("port/cases.jsonl").exists());
    assert!(!root.join("port/recorded-from.json").exists());
}

#[test]
fn csharp_native_remains_default_but_its_untagged_evidence_cannot_qualify() {
    let root = project("native");
    run(&root, &["bridge", ".", UNIT, "--out", "rust/native"]);
    let native = root.join("rust/native");
    assert_eq!(Manifest::load(&native).unwrap().kind, Kind::Ffi);
    assert!(native.join("src/port.rs").is_file());
    if !ready() {
        return;
    }
    run(
        &root,
        &[
            "record",
            "rust/native",
            "--messages",
            "--count",
            "0",
            "--inputs",
            "inputs.jsonl",
        ],
    );
    let old = fs::read_to_string(native.join("cases.jsonl")).unwrap();
    assert_eq!(old.lines().count(), 12);
    for line in old.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert!(row.get("cs_int").is_none());
    }
    let fresh = project("untagged");
    runtime_tools(&fresh);
    let implementation = bridge(&fresh);
    fs::write(implementation, GOOD).unwrap();
    let dest = fresh.join("port/cases.jsonl");
    assert!(!dest.exists());
    // A new disposable destination, never rewriting or marking the native record.
    fs::copy(native.join("cases.jsonl"), &dest).unwrap();
    run(&fresh, &["build", "port"]);
    let out = cli(&fresh).args(["diff", "port"]).output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(
        error.contains("C# worker requires fresh evidence"),
        "{error}"
    );
    assert_eq!(fs::read_to_string(dest).unwrap(), old);
    assert_eq!(fs::read_to_string(native.join("cases.jsonl")).unwrap(), old);
}

#[test]
fn strict_csharp_selftest_requires_every_control_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    runtime_tools(&root);
    let result = report(
        &root,
        &["selftest", "--lang", "csharp", "--strict", "--json"],
    );
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "null-to-zero",
        "zero-to-null",
        "step-zero",
        "positive-wrap",
        "negative-wrap",
        "unbounded-result",
        "wrong-bool",
        "wrong-float",
        "worker-failure",
        "overflow-message",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "C# to Python");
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
