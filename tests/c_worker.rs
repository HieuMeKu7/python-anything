//! Fresh fixed-width C recordings. Replay through the generated adapter, never the original library.
mod common;

use python_anything::bridge::{Kind, Manifest};
use python_anything::py_worker::{digest, package};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "src/scalar.c";
const LOADER: &str = "c/wrapper.c.in";
const ORIGINAL: &str = include_str!("fixtures/lib/c-scalar/src/scalar.c");
const INPUTS: &str = include_str!("fixtures/lib/c-scalar/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/c-scalar/ports/scalar.py");

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-c-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join(UNIT), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn ready() -> bool {
    let have =
        common::have(if cfg!(windows) { "gcc" } else { "cc" }) && common::python_gate_tools();
    assert!(
        !cfg!(windows) || have,
        "Windows C worker tests require MinGW-w64 GCC and Python gate tools"
    );
    have
}

fn runtime_tools(root: &Path) {
    // On the required Linux lane restrict PATH to the C toolchain and
    // Ruff. Apple compiler launchers may also require xcrun on other hosts.
    if cfg!(target_os = "linux") {
        common::worker_tools(root, &["cc", "as", "ld", "ruff"]);
    }
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::worker_cli(root);
    cmd.env_remove("CFLAGS");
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
    assert_eq!(m.language, python_anything::lang::Lang::C);
    assert_eq!(m.exports.len(), 2);
    let wrapper = fs::read_to_string(port.join(LOADER)).unwrap();
    let implementation = port.join(package(&m)).join("port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    for (name, ty) in [("bump", "uint32_t"), ("mirror", "int32_t")] {
        let f = m.exports.iter().find(|f| f.name == name).unwrap();
        assert_eq!(f.params.len(), 1);
        assert_eq!(f.params[0].native_type.as_deref(), Some(ty));
        assert_eq!(f.native_return.as_deref(), Some(ty));
        assert!(
            wrapper.contains(&format!("{ty} {name}({ty} x)")),
            "{wrapper}"
        );
        assert!(
            stub.contains(&format!("def {name}(x: int) -> int:")),
            "{stub}"
        );
    }
    assert!(wrapper.contains("python_anything_bind_worker"));
    assert!(m.js_only.is_empty());
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    implementation
}

#[test]
fn c_adapter_is_pinned_and_refresh_preserves_the_port() {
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
    for c in &cases {
        assert_eq!(c["c_scalar"], 1, "{c}");
        for field in ["failure", "error", "panic"] {
            assert!(c.get(field).is_none(), "{c}");
        }
        let args = c["args"].as_array().unwrap();
        assert_eq!(args.len(), 1, "{c}");
        let input = &args[0];
        let expected = match c["fn"].as_str().unwrap() {
            "bump" => {
                let x = u32::try_from(input.as_u64().unwrap()).unwrap();
                json!(x.wrapping_add(1))
            }
            "mirror" => json!(i32::try_from(input.as_i64().unwrap()).unwrap()),
            other => panic!("unknown C fixture function {other}"),
        };
        assert_eq!(c.get("ok"), Some(&expected), "{c}");
        if c["from"]["source"] == "inputs" {
            manual.push(c);
        }
    }
    manual.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(manual.len(), 11);
    for (index, input) in INPUTS.lines().enumerate() {
        let supplied: Value = serde_json::from_str(input).unwrap();
        assert_eq!(manual[index]["from"]["line"], index + 1);
        assert_eq!(manual[index]["fn"], supplied["fn"]);
        assert_eq!(manual[index]["args"], supplied["args"]);
    }
    cases.len()
}

#[test]
fn c_replays_real_signed_and_unsigned_values_without_the_original_library() {
    if !ready() {
        return;
    }
    let root = project("oracle with spaces");
    runtime_tools(&root);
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
        ],
    );
    let evidence = fs::read_to_string(port.join("cases.jsonl")).unwrap();
    let fingerprint = fs::read(port.join("recorded-from.json")).unwrap();
    let n = check_recording(&evidence);
    // The worker must not load or silently rebuild the original for diff.
    // Keep its source intact for gate's fresh calls.
    let original = port.join(if cfg!(windows) {
        ".python-anything/original.dll"
    } else {
        ".python-anything/original.so"
    });
    fs::rename(&original, original.with_file_name("record-only")).unwrap();
    fs::write(implementation, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let diff = report(&root, &["diff", "port", "--json"]);
    assert_eq!(diff["passed"], n, "{diff:#}");
    assert_eq!(diff["total"], n);
    assert_eq!(diff["failed"], 0);
    assert!(!original.exists(), "diff rebuilt the original C library");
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
            String::from_utf8_lossy(&out.stderr).contains("C Python worker"),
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
fn malformed_c_arguments_are_rejected_before_narrowing() {
    if !ready() {
        return;
    }
    let root = project("binding");
    runtime_tools(&root);
    bridge(&root);
    for (name, input, kind) in [
        ("bump", json!(-1), "c_uint32"),
        ("bump", json!(4294967296_i64), "c_uint32"),
        ("bump", json!(false), "c_uint32"),
        ("bump", json!(0.0), "c_uint32"),
        ("mirror", json!(2147483648_i64), "c_int32"),
        ("mirror", json!(-2147483649_i64), "c_int32"),
    ] {
        let bad = json!({"fn":name,"args":[input]});
        fs::write(
            root.join("invalid.jsonl"),
            format!("{}\n{bad}\n", INPUTS.lines().next().unwrap()),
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
        assert!(!out.status.success(), "{bad}: {out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("expected an exact {kind} value")),
            "{bad}: {stderr}"
        );
        assert!(!root.join("port/cases.jsonl").exists());
        assert!(!root.join("port/recorded-from.json").exists());
    }
}

#[test]
fn c_native_remains_default_but_its_untagged_evidence_cannot_qualify() {
    let root = project("native");
    run(&root, &["bridge", ".", UNIT, "--out", "rust/native"]);
    let native = root.join("rust/native");
    let manifest = Manifest::load(&native).unwrap();
    assert_eq!(manifest.kind, Kind::CAbi);
    let header =
        fs::read_to_string(native.join(format!("include/{}.h", manifest.lib_name()))).unwrap();
    assert!(
        header.contains("uint32_t bump(uint32_t x);")
            && header.contains("int32_t mirror(int32_t x);")
    );
    assert!(native.join("src/port.rs").is_file());
    if !ready() {
        return;
    }
    let args = [
        "record",
        "rust/native",
        "--count",
        "0",
        "--inputs",
        "inputs.jsonl",
    ];
    let old = if cfg!(windows) {
        // The separate native CAbi driver still requires fork. Check that
        // refusal explicitly and use a disposable untagged negative control.
        let out = cli(&root).args(args).output().unwrap();
        assert!(!out.status.success(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("Windows has no fork"),
            "{out:?}"
        );
        assert!(!native.join("cases.jsonl").exists());
        concat!(r#"{"fn":"mirror","args":[0],"ok":0}"#, "\n").to_owned()
    } else {
        run(&root, &args);
        let old = fs::read_to_string(native.join("cases.jsonl")).unwrap();
        assert_eq!(old.lines().count(), 11);
        for line in old.lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            assert!(row.get("c_scalar").is_none());
        }
        old
    };
    let fresh = project("untagged");
    runtime_tools(&fresh);
    let implementation = bridge(&fresh);
    fs::write(implementation, GOOD).unwrap();
    let dest = fresh.join("port/cases.jsonl");
    assert!(!dest.exists());
    // A new disposable destination, never rewriting or marking the native record.
    fs::write(&dest, &old).unwrap();
    run(&fresh, &["build", "port"]);
    let out = cli(&fresh).args(["diff", "port"]).output().unwrap();
    assert!(!out.status.success(), "{out:?}");
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(
        error.contains("C worker needs a fresh recording"),
        "{error}"
    );
    assert_eq!(fs::read_to_string(dest).unwrap(), old);
    if !cfg!(windows) {
        assert_eq!(fs::read_to_string(native.join("cases.jsonl")).unwrap(), old);
    }
}

#[test]
fn incomplete_c_recording_is_never_committed_after_an_exit_or_timeout() {
    if !ready() {
        return;
    }
    let (header, delay) = if cfg!(windows) {
        ("#include <windows.h>", "Sleep(6000);")
    } else {
        ("#include <unistd.h>", "sleep(6);")
    };
    for (name, problem) in [
        ("exit", "_Exit(0);"),
        ("crash", "_Exit(71);"),
        ("timeout", delay),
    ] {
        let root = project(name);
        runtime_tools(&root);
        let source = format!("#include <stdlib.h>\n{header}\n{ORIGINAL}").replace(
            "return x + UINT32_C(1);",
            &format!("if (x == 1) {{ {problem} }} return x + UINT32_C(1);"),
        );
        fs::write(root.join(UNIT), source).unwrap();
        bridge(&root);
        // Start with a successful call to ensure partial evidence is rejected.
        fs::write(
            root.join("two.jsonl"),
            INPUTS.lines().take(2).collect::<Vec<_>>().join("\n") + "\n",
        )
        .unwrap();
        let out = cli(&root)
            .env("PYTHON_ANYTHING_CASE_TIMEOUT", "2")
            .args(["record", "port", "--count", "0", "--inputs", "two.jsonl"])
            .output()
            .unwrap();
        assert!(!out.status.success(), "{name}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("refusing incomplete worker evidence"),
            "{name}: {out:?}"
        );
        assert!(!root.join("port/cases.jsonl").exists());
        assert!(!root.join("port/recorded-from.json").exists());
    }
}

#[test]
fn worker_exit_and_timeout_cannot_be_zero_and_do_not_poison_the_next_case() {
    if !ready() {
        return;
    }
    let root = project("child failures");
    runtime_tools(&root);
    let implementation = bridge(&root);
    fs::write(
        root.join("two.jsonl"),
        concat!(
            r#"{"fn":"mirror","args":[0]}"#,
            "\n",
            r#"{"fn":"bump","args":[4294967295]}"#,
            "\n",
        ),
    )
    .unwrap();
    run(
        &root,
        &["record", "port", "--count", "0", "--inputs", "two.jsonl"],
    );
    let cases = root.join("port/cases.jsonl");
    let before = fs::read(&cases).unwrap();
    for (kind, body) in [
        ("exit", "import os; os._exit(0)"),
        ("timeout", "import time; time.sleep(4); return x"),
    ] {
        fs::write(
            &implementation,
            GOOD.replace("return x\n", &format!("{body}\n")),
        )
        .unwrap();
        run(&root, &["build", "port"]);
        let out = cli(&root)
            .env("PYTHON_ANYTHING_CALL_MS", "500")
            .args(["diff", "port", "--json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let d: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(d["total"], 2, "{d:#}");
        assert_eq!(d["passed"], 1, "{d:#}");
        let mismatch = &d["mismatches"][0];
        assert_eq!(mismatch["fn"], "mirror", "{d:#}");
        assert_eq!(mismatch["expected"]["ok"], 0, "{d:#}");
        assert_eq!(mismatch["actual"]["failure"], kind, "{d:#}");
        assert!(mismatch["actual"].get("ok").is_none());
        assert_eq!(fs::read(&cases).unwrap(), before);
    }
}

#[test]
fn strict_c_selftest_requires_every_control_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    runtime_tools(&root);
    let result = report(&root, &["selftest", "--lang", "c", "--strict", "--json"]);
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "saturate",
        "sign-bit",
        "unsigned-wide",
        "unsigned-negative",
        "signed-wide",
        "signed-low",
        "wrong-bool",
        "wrong-float",
        "missing-value",
        "worker-failure",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "C to Python");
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
