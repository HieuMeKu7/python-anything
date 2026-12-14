//! Real, typed PHP calls. On Unix the CLI sees only php -n and ruff on PATH,
//! plus an absolute interpreter: no FFI extension, Node, mkfifo or Cargo.
mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

const ORIGINAL: &str = include_str!("fixtures/lib/php/src/totals.php");
const INPUTS: &str = include_str!("fixtures/lib/php/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/php/ports/totals.py");

fn ready() -> bool {
    common::have_with(
        "php",
        &[
            "-r",
            "exit(PHP_VERSION_ID >= 80000 && PHP_INT_SIZE === 8 && function_exists('proc_open') ? 0 : 1);",
        ],
        "needs 64-bit PHP 8+ CLI with proc_open",
    ) && common::python_gate_tools()
}

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-php-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/totals.php"), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let bin = root.join(".tools");
        let find = |prog: &str| {
            std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|p| p.join(prog))
                .find(|p| p.is_file())
                .unwrap_or_else(|| panic!("no {prog}"))
        };
        if !bin.exists() {
            fs::create_dir(&bin).unwrap();
            symlink(find("ruff"), bin.join("ruff")).unwrap();
            symlink(find("php"), bin.join("php-real")).unwrap();
            let php = bin.join("php");
            fs::write(
                &php,
                "#!/bin/sh\nexec \"${0%/*}/php-real\" -n -d ffi.enable=0 \"$@\"\n",
            )
            .unwrap();
            fs::set_permissions(&php, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(
                Command::new(&php)
                    .args(["-r", "exit(ini_get('ffi.enable') ? 1 : 0);"])
                    .status()
                    .unwrap()
                    .success()
            );
        }
        cmd.env("PATH", bin)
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

fn check_supplied(evidence: &str) -> usize {
    let cases: Vec<Value> = evidence
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(
        cases.len() > INPUTS.lines().count(),
        "missing generated cases"
    );
    let mut supplied: Vec<_> = cases
        .iter()
        .filter(|c| c["from"]["source"] == "inputs")
        .collect();
    supplied.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(supplied.len(), 16);
    for (i, (case, input)) in supplied.iter().zip(INPUTS.lines()).enumerate() {
        let mut args: Value = serde_json::from_str(input).unwrap();
        if i == 2 {
            // PHP decodes both {} and [] to its single empty array.
            args["args"][0] = json!([]);
        }
        assert_eq!(case["from"]["line"], i + 1);
        assert_eq!(case["fn"], "totals");
        assert_eq!(case["args"], args["args"]);
        assert_eq!(case["post"], true);
        assert!(case.get("failure").is_none());
    }
    // Serialized keys and scalar types are part of the result. Map equality alone
    // cannot detect "b, a" changing to "a, b".
    for (line, ok) in [
        (1_usize, r#"{"b":2,"a":1,"z":1}"#),
        (2, r#"{"x":1}"#),
        (3, r#"{"z":9007199254740993}"#),
        (5, r#"{"b":7,"a":1}"#),
        (6, r#"{"neg":-9007199254740993}"#),
        (
            7,
            r#"{"y":9007199254740993,"b":-9007199254740993,"added":11}"#,
        ),
        (8, r#"{"z":-1}"#),
        (9, r#"{"blank":0}"#),
        (10, r#"{"":0}"#),
        (11, r#"{"x":11}"#),
        (14, r#"{"min":-9223372036854775808}"#),
        (
            16,
            r#"{"label":"08","available":false,"optional":null,"ratio":2.5,"added":1}"#,
        ),
    ] {
        assert_eq!(
            supplied[line - 1]["ok"].to_string(),
            ok,
            "manual row {line}"
        );
    }
    for i in [3, 11] {
        assert_eq!(supplied[i]["error_type"], "InvalidArgumentException");
        assert_eq!(supplied[i]["error"], "negative step");
    }
    let overflow = &supplied[12]["ok"]["max"];
    assert!(overflow.is_f64());
    assert_eq!(overflow.as_f64(), Some(9_223_372_036_854_775_808.0));
    assert_eq!(supplied[14]["error_type"], "TypeError");
    let binding = supplied[14]["error"].as_str().unwrap();
    assert!(
        binding.contains("$counts") && binding.contains("driver.php"),
        "{binding}"
    );
    cases.len()
}

#[test]
fn php_worker_records_the_original_and_passes_held_out_without_ffi() {
    if !ready() {
        return;
    }
    let root = project("oracle");
    run(
        &root,
        &[
            "bridge",
            ".",
            "src/totals.php",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.exports.len(), 1);
    assert!(m.js_only.is_empty());
    assert!(!m.exports[0].params[1].optional);
    assert!(
        port.join(python_anything::codegen_php::wrapper_path(&m))
            .is_file()
    );
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    let implementation = port
        .join(python_anything::py_worker::package(&m))
        .join("port.py");
    let signature = fs::read_to_string(&implementation).unwrap();
    assert!(
        signature.contains("int | None") && !signature.contains("pyjs.UNDEFINED"),
        "{signature}"
    );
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
    assert_eq!(gate["behavior"], json!({"matched":n,"total":n}));
    let comparison = &gate["comparison"];
    assert_eq!(comparison["messages"], true);
    assert_eq!(comparison["ignore_key_order"], false);
    assert_eq!(comparison["dropped"], 0);
    assert_eq!(comparison["known_diffs"], 0);
    assert_eq!(comparison["unchecked_messages"], 0);
    let checks = gate["checks"].as_array().unwrap();
    for name in [
        "generated",
        "recording",
        "types",
        "tests",
        "isolated",
        "held-out",
    ] {
        let c = checks
            .iter()
            .find(|c| c["name"] == name && c["passed"] == true)
            .unwrap_or_else(|| panic!("missing {name}: {gate:#}"));
        if name == "generated" {
            assert!(c["detail"].as_str().unwrap().contains("php/"), "{c}");
        }
    }
    let held = checks.iter().find(|c| c["name"] == "held-out").unwrap()["detail"]
        .as_str()
        .unwrap();
    assert!(
        regex::Regex::new(
            r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original"
        )
        .unwrap()
        .is_match(held),
        "{held}"
    );
    for op in ["enable", "shadow"] {
        let out = cli(&root).args([op, "port"]).output().unwrap();
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("PHP Python worker"),
            "{out:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(root.join("src/totals.php")).unwrap(),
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
fn php_selftest_catches_typed_mismatches_before_passing_the_good_port() {
    if !ready() {
        return;
    }
    let root = project("strict");
    let result = report(&root, &["selftest", "--lang", "php", "--strict", "--json"]);
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        ("integer-precision", "diff"),
        ("wrong-float", "diff"),
        ("wrong-bool", "diff"),
        ("key-order", "diff"),
        ("integer-overflow", "diff"),
        ("wrong-error-message", "diff"),
        ("worker-failure", "diff"),
        ("wrong-types", "gate: types"),
        ("good-port", "gate passed"),
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, (id, by)) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "PHP to Python");
        assert_eq!(row["id"], id);
        assert_eq!(row["by"], by);
        assert_eq!(
            row["status"],
            if id == "good-port" {
                "passed"
            } else {
                "caught"
            }
        );
    }
}

#[test]
fn php_keeps_the_native_ffi_default() {
    let root = project("native");
    let out = common::cli()
        .current_dir(&root)
        .args(["bridge", ".", "src/totals.php", "--out", "native"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let port = root.join("native");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::Ffi);
    assert!(port.join("Cargo.toml").is_file());
    assert!(port.join("src/port.rs").is_file());
    assert!(!port.join("bridge/worker.py").exists());
    assert_eq!(
        fs::read_to_string(root.join("src/totals.php")).unwrap(),
        ORIGINAL
    );
}

#[test]
fn php_worker_loopback_authenticates_and_enforces_limits() {
    if !ready() {
        return;
    }
    let root = project("transport");
    run(
        &root,
        &[
            "bridge",
            ".",
            "src/totals.php",
            "--kind",
            "py-worker",
            "--name",
            "totals-py",
            "--out",
            "test port",
        ],
    );
    let stage = root.join("test port");
    let m = Manifest::load(&stage).unwrap();
    let wrapper = stage.join(python_anything::codegen_php::wrapper_path(&m));
    let implementation = stage.join("totals_py/port.py");
    fs::write(&implementation, GOOD).unwrap();
    let python = Command::new(common::python().unwrap())
        .args([
            "-I",
            "-S",
            "-c",
            "import sys; sys.stdout.buffer.write(sys.executable.encode())",
        ])
        .output()
        .unwrap();
    assert!(python.status.success());
    let interpreter = String::from_utf8(python.stdout).unwrap();

    // Also exercise the actual Windows channel on Unix, without a production
    // switch or a test-only environment variable in the generated wrapper.
    let probe = root.join("probe.php");
    fs::write(
        &probe,
        r#"<?php
require $argv[1];
$worker = \PythonAnything\WorkerTotalsPy::class;
$start = new ReflectionMethod($worker, 'start');
if (PHP_VERSION_ID < 80100) $start->setAccessible(true);
try {
    $start->invoke(null, true);
    if (\Fx\totals(['b' => 2, 'a' => 1], 9007199254740993, 0)
        !== ['b' => 2, 'a' => 1, 'z' => 9007199254740993]) exit(1);
    $key = str_repeat("\u{1ebf}", 36000);
    if (\Fx\totals([], null, 7, $key) !== [$key => 7]) exit(2);
    try {
        \Fx\totals([], null, -1);
        exit(3);
    } catch (InvalidArgumentException $e) {
        if ($e->getMessage() !== 'negative step') exit(4);
    }
    echo 'ok';
} catch (\PythonAnything\PhpWorkerFailure $e) {
    echo $e->kind, ':', $e->getMessage();
} finally {
    $worker::close();
}
"#,
    )
    .unwrap();
    let check = |limits: &[(&str, &str)], expected: &str| {
        let out = Command::new("php")
            .args(["-n", "-d", "ffi.enable=0"])
            .arg(&probe)
            .arg(&wrapper)
            .env("PYTHON_ANYTHING_PYTHON", &interpreter)
            .envs(limits.iter().copied())
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    };
    check(&[], "ok");
    check(
        &[("PYTHON_ANYTHING_MAX_REPLY_BYTES", "128")],
        "reply-size:oversize worker reply",
    );
    fs::write(
        &implementation,
        "import time\ndef totals(*args): time.sleep(3)\n",
    )
    .unwrap();
    check(
        &[("PYTHON_ANYTHING_CALL_MS", "200")],
        "timeout:Python worker deadline exceeded",
    );

    // No recording here. Use disposable peers to test the pre-request channel.
    let worker = stage.join("bridge/worker.py");
    fs::write(
        &worker,
        r#"import os, socket, sys
port, child, parent = sys.stdin.buffer.readline(160).split()
assert len(child) == len(parent) == 64 and child != parent
for token in child, parent:
    assert token.decode() not in repr((sys.argv, dict(os.environ)))
with socket.create_connection(("127.0.0.1", int(port)), timeout=5) as sock:
    sock.sendall(b"!" * 64 + b"\n")
    sock.recv(1)
"#,
    )
    .unwrap();
    check(&[], "protocol:PHP worker authentication failed");
    fs::write(&worker, "import time\ntime.sleep(3)\n").unwrap();
    check(
        &[("PYTHON_ANYTHING_START_MS", "200")],
        "timeout:Python worker deadline exceeded",
    );
}
