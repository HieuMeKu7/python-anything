//! Scoped 64-bit Swift verification. Never count a trap or missing result as a throw.
#![cfg(all(any(unix, windows), target_pointer_width = "64"))]
mod common;

use python_anything::bridge::{Kind, Manifest};
use python_anything::py_worker::digest;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "Sources/Scores/Scores.swift";
const LOADER: &str = "swift/ScoresPy.swift";
const ORIGINAL: &str = include_str!("fixtures/lib/swift/Sources/Scores/Scores.swift");
const PACKAGE: &str = include_str!("fixtures/lib/swift/Package.swift");
const INPUTS: &str = include_str!("fixtures/lib/swift/inputs.jsonl");
const DEFAULTS: &str = include_str!("fixtures/lib/swift/defaults/main.swift");
const GOOD: &str = include_str!("fixtures/lib/swift/ports/scores.py");

fn project(name: &str, source: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-swift-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir_all(root.join("Sources/Scores")).unwrap();
    fs::write(root.join(UNIT), source).unwrap();
    fs::write(root.join("Package.swift"), PACKAGE).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn ready() -> bool {
    common::have("swiftc") && common::python_gate_tools()
}

fn python_executable() -> String {
    let python = Command::new(common::python().unwrap())
        .args([
            "-I",
            "-S",
            "-Xutf8",
            "-c",
            "import sys; print(sys.executable)",
        ])
        .output()
        .unwrap();
    assert!(python.status.success());
    let python = String::from_utf8(python.stdout).unwrap();
    python.trim().to_owned()
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root).env("SWIFT_BACKTRACE", "enable=no");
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
        &[
            "bridge",
            ".",
            UNIT,
            "--kind",
            "py-worker",
            "--name",
            "scores-py",
            "--out",
            "port",
        ],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.language, python_anything::lang::Lang::Swift);
    assert_eq!(m.exports.len(), 1);
    assert_eq!(m.exports[0].name, "checkedScore");
    let wrapper = fs::read_to_string(port.join(LOADER)).unwrap();
    assert!(
        wrapper.contains("public func checkedScore(_ n: Int?, max limit: Int = 100) throws -> Int")
    );
    assert!(!wrapper.contains("ScoresPyNative"));
    let implementation = port.join("scores_py/port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    assert!(
        stub.contains("def checked_score(n: int | None, limit: int = 100) -> int:"),
        "{stub}"
    );
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    implementation
}

#[test]
fn swift_staged_files_are_pinned_and_refresh_keeps_the_port() {
    let root = project("pin", ORIGINAL);
    let implementation = bridge(&root);
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    let pins = &m.py_runtime.as_ref().unwrap().digests;
    assert_eq!(pins.len(), 4);
    for file in [
        LOADER,
        "bridge/worker.py",
        "scores_py/_pyjs/__init__.py",
        "scores_py/_pyjs/VERSION",
    ] {
        let text = fs::read_to_string(port.join(file)).unwrap();
        assert_eq!(
            digest(text.replace("\r\n", "\n").as_bytes()),
            pins[file],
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

fn check_recording(text: &str) -> usize {
    let cases: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut manual = Vec::new();
    for c in &cases {
        assert_eq!(c["fn"], "checkedScore");
        assert!(c.get("failure").is_none(), "{c}");
        let args = c["args"].as_array().unwrap();
        assert_eq!(args.len(), 2, "omitted inputs are not recorded: {c}");
        let limit = args[1].as_i64().unwrap();
        let error = if args[0].is_null() {
            Some("missing".to_string())
        } else {
            let n = args[0].as_i64().unwrap();
            (n > limit).then(|| format!("tooHigh({n})"))
        };
        if let Some(expected) = error {
            assert!(c.get("ok").is_none());
            assert_eq!(c["error_type"], "ScoreError");
            assert_eq!(c["error"], expected);
        } else {
            assert_eq!(c["ok"], args[0], "{c}");
            assert!(c.get("error").is_none() && c.get("error_type").is_none());
        }
        if c["from"]["source"] == "inputs" {
            manual.push(c);
        }
    }
    manual.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(manual.len(), 11);
    for (index, line) in INPUTS.lines().enumerate() {
        let supplied: Value = serde_json::from_str(line).unwrap();
        assert_eq!(manual[index]["from"]["line"], index + 1);
        assert_eq!(manual[index]["args"], supplied["args"]);
    }
    cases.len()
}

#[test]
fn swift_replays_nil_int_and_enum_payloads_and_passes_a_seeded_gate() {
    if !ready() {
        return;
    }
    let root = project("oracle", ORIGINAL);
    let implementation = bridge(&root);
    let port = root.join("port");
    run(
        &root,
        &[
            "record",
            "port",
            "--count",
            "20",
            "--inputs",
            "inputs.jsonl",
            "--messages",
        ],
    );
    let evidence = fs::read_to_string(port.join("cases.jsonl")).unwrap();
    let fingerprint = fs::read(port.join("recorded-from.json")).unwrap();
    let n = check_recording(&evidence);
    assert!(n > 11, "missing generated inputs");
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
            String::from_utf8_lossy(&out.stderr).contains("Swift Python worker"),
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
fn swift_no_messages_cannot_hide_a_changed_enum_case_or_integer() {
    if !ready() {
        return;
    }
    let root = project("exact", ORIGINAL);
    let implementation = bridge(&root);
    let port = root.join("port");
    run(
        &root,
        &[
            "record",
            "port",
            "--count",
            "0",
            "--inputs",
            "inputs.jsonl",
            "--no-messages",
        ],
    );
    let evidence = fs::read_to_string(port.join("cases.jsonl")).unwrap();
    assert_eq!(check_recording(&evidence), 11);
    assert!(Manifest::load(&port).unwrap().no_messages);
    let wrong = GOOD
        .replace("\"tooHigh\", n", "\"tooHigh\", limit")
        .replace("ScoreError(\"missing\")", "ScoreError(\"tooHigh\", 0)");
    fs::write(implementation, wrong).unwrap();
    run(&root, &["build", "port"]);
    let out = cli(&root)
        .args(["diff", "port", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let d: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(d["failed"], 5, "{d:#}");
    assert_eq!(d["comparison"]["unchecked_messages"], 0, "{d:#}");
    let errors = d["mismatches"].as_array().unwrap();
    for (want, got) in [
        ("missing", "tooHigh(0)"),
        ("tooHigh(101)", "tooHigh(100)"),
        (
            "tooHigh(9223372036854775807)",
            "tooHigh(9223372036854775806)",
        ),
    ] {
        assert!(
            errors
                .iter()
                .any(|row| row["expected"]["error_type"] == "ScoreError"
                    && row["expected"]["error"] == want
                    && row["actual"]["error_type"] == "ScoreError"
                    && row["actual"]["error"] == got),
            "{d:#}"
        );
    }
    assert_eq!(
        fs::read_to_string(port.join("cases.jsonl")).unwrap(),
        evidence
    );
}

#[test]
fn swift_default_is_exercised_by_compiled_callers_not_injected_by_record() {
    if !ready() {
        return;
    }
    let root = project("defaults", ORIGINAL);
    let implementation = bridge(&root);
    fs::write(implementation, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let python = python_executable();
    let port = root.join("port");
    fs::write(root.join("main.swift"), DEFAULTS).unwrap();
    for (name, source) in [("original", root.join(UNIT)), ("replay", port.join(LOADER))] {
        let exe = root.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let compiled = Command::new(std::env::var_os("SWIFTC").unwrap_or_else(|| "swiftc".into()))
            .arg(source)
            .arg(root.join("main.swift"))
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(compiled.status.success(), "{compiled:?}");
        let out = Command::new(exe)
            .env("PYTHON_ANYTHING_PYTHON", &python)
            .env(
                "PYTHON_ANYTHING_SWIFT_WORKER",
                port.join("bridge/worker.py"),
            )
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(
            text.replace("\r\n", "\n"),
            "100\ntooHigh(101)\nmissing\n",
            "{name}"
        );
    }
    assert!(!port.join("cases.jsonl").exists());
}

/// Exercise the compiled loader directly with disposable peers, not a modified
/// staged worker. No transport failure may become a score or a typed throw.
#[test]
fn swift_pipe_crashes_protocol_and_deadlines_are_distinct() {
    if !ready() {
        return;
    }
    let root = project("pipe with spaces", ORIGINAL);
    bridge(&root);
    let exe = root.join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    fs::write(
        root.join("main.swift"),
        r#"do {
    print(try checkedScore(nil))
} catch let failure as SwiftPortFailure {
    print(failure.kind)
} catch {
    print("unexpected throw")
}
closeScoreWorker()
"#,
    )
    .unwrap();
    let compiled = Command::new(std::env::var_os("SWIFTC").unwrap_or_else(|| "swiftc".into()))
        .arg(root.join("port").join(LOADER))
        .arg(root.join("main.swift"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(compiled.status.success(), "{compiled:?}");
    let python = python_executable();
    let peer = root.join("probe peer.py");
    let handshake = r#"import json, os, time
print('{"ready":1}', flush=True)
assert json.loads(input()) == {"id":0, "ping":True}
print('{"id":0, "ok":"pong"}', flush=True)
assert json.loads(input()) == {"id":1, "fn":"checkedScore", "args":[None,100]}
"#;
    for (response, kind) in [
        ("os._exit(3)", "exited"),
        ("os._exit(0)", "exited"),
        (r#"print('{"id":2,"ok":1}')"#, "protocol"),
        (r#"print('{"id":1,"id":1,"ok":1}')"#, "protocol"),
        ("print('x' * 200)", "reply-size"),
        ("time.sleep(3)", "timeout"),
    ] {
        fs::write(&peer, format!("{handshake}{response}\n")).unwrap();
        let out = Command::new(&exe)
            .env("PYTHON_ANYTHING_PYTHON", &python)
            .env("PYTHON_ANYTHING_SWIFT_WORKER", &peer)
            .env("PYTHON_ANYTHING_CALL_MS", "500")
            .env("PYTHON_ANYTHING_MAX_REPLY_BYTES", "128")
            .output()
            .unwrap();
        assert!(out.status.success(), "{response}: {out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().trim(),
            kind,
            "{response}"
        );
    }
}

#[test]
fn swift_native_traps_still_restart_but_worker_source_and_replay_refuse_them() {
    if !ready() {
        return;
    }
    // An optimized Int.max ternary can return Int.min instead of trapping.
    // Exercise the driver boundary with an unconditional trap on that input.
    let trapped = ORIGINAL.replace(
        "return n",
        "if n == Int.max { fatalError(\"expected native trap\") }\n    return n",
    );
    let input = concat!(
        "{\"fn\":\"checkedScore\",\"args\":[9223372036854775807,9223372036854775807]}\n",
        "{\"fn\":\"checkedScore\",\"args\":[0,100]}\n"
    );
    let native = project("native", &trapped);
    fs::write(native.join("inputs.jsonl"), input).unwrap();
    run(&native, &["bridge", ".", UNIT, "--out", "rust/native"]);
    let native_port = native.join("rust/native");
    assert_eq!(Manifest::load(&native_port).unwrap().kind, Kind::Ffi);
    assert!(native_port.join("src/port.rs").is_file());
    run(
        &native,
        &[
            "record",
            "rust/native",
            "--count",
            "0",
            "--inputs",
            "inputs.jsonl",
        ],
    );
    let original = fs::read_to_string(native_port.join("cases.jsonl")).unwrap();
    let rows: Vec<Value> = original
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["error_type"], "trap");
    assert_eq!(rows[1]["ok"], 0);

    let worker = project("trap", &trapped);
    fs::write(worker.join("inputs.jsonl"), input).unwrap();
    let implementation = bridge(&worker);
    let port = worker.join("port");
    let record = cli(&worker)
        .args(["record", "port", "--count", "0", "--inputs", "inputs.jsonl"])
        .output()
        .unwrap();
    assert!(!record.status.success(), "{record:?}");
    assert!(
        String::from_utf8_lossy(&record.stderr).contains("Swift driver (worker source) failed"),
        "{record:?}"
    );
    assert!(!port.join("cases.jsonl").exists());
    assert!(!port.join("recorded-from.json").exists());
    // A fresh disposable copy of real native evidence, never the worker's own recording.
    fs::copy(native_port.join("cases.jsonl"), port.join("cases.jsonl")).unwrap();
    fs::write(implementation, GOOD).unwrap();
    run(&worker, &["build", "port"]);
    let out = cli(&worker).args(["diff", "port"]).output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("unsupported Swift worker observation"),
        "{out:?}"
    );
    assert_eq!(
        fs::read_to_string(port.join("cases.jsonl")).unwrap(),
        original
    );
    assert_eq!(
        fs::read_to_string(native_port.join("cases.jsonl")).unwrap(),
        original
    );
}

#[test]
fn swift_invalid_inputs_must_not_result_in_a_partial_recording() {
    if !ready() {
        return;
    }
    let root = project("invalid", ORIGINAL);
    bridge(&root);
    let mut inputs = String::new();
    for args in [
        json!([0, 100]),
        json!([101]),
        json!([null, null]),
        json!([false, 100]),
        json!([0, 1.0]),
        json!([0, u64::MAX]),
    ] {
        inputs.push_str(&format!("{}\n", json!({"fn":"checkedScore","args":args})));
    }
    fs::write(root.join("invalid.jsonl"), inputs).unwrap();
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
        String::from_utf8_lossy(&out.stderr).contains("invalid Swift worker arguments"),
        "{out:?}"
    );
    assert!(!root.join("port/cases.jsonl").exists());
    assert!(!root.join("port/recorded-from.json").exists());
}

#[test]
fn strict_swift_selftest_proves_typed_controls_and_a_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict", ORIGINAL);
    let result = report(
        &root,
        &["selftest", "--lang", "swift", "--strict", "--json"],
    );
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "zero-is-nil",
        "zero-limit",
        "wrong-case",
        "wrong-payload",
        "malformed-payload",
        "unrelated-error",
        "precision",
        "wide-result",
        "wrong-bool",
        "missing-value",
        "exit-zero",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "Swift to Python");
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
