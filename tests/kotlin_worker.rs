//! Kotlin Int? requires a real null or a signed Integer, including in result position.
#![cfg(unix)]
mod common;

use python_anything::bridge::{Kind, Manifest};
use python_anything::py_worker::{digest, package};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "units/IntStep.kt";
const LOADER: &str = "kotlin/units/IntStep.java";
const TRANSPORT: &str = "kotlin/pythonanything/KotlinWorker.java";
const JVM: &str = "java/pythonanything/JvmWorker.java";
const ORIGINAL: &str = include_str!("fixtures/lib/kotlin/units/IntStep.kt");
const INPUTS: &str = include_str!("fixtures/lib/kotlin/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/kotlin/ports/int_step.py");

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-kotlin-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("units")).unwrap();
    fs::write(root.join(UNIT), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn ready() -> bool {
    common::have("java")
        && common::have("javac")
        && common::have("kotlinc")
        && common::python_gate_tools()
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
    // The official kotlinc launcher is a Bash script. Keep its path helpers,
    // but no Rust compiler, Node, named pipe tools, Gradle or Maven.
    for tool in [
        "java", "javac", "kotlinc", "ruff", "bash", "uname", "readlink", "basename", "dirname",
    ] {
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
    assert_eq!(m.language, python_anything::lang::Lang::Kotlin);
    assert_eq!(m.exports.len(), 1);
    assert_eq!(
        m.exports[0].prototype.as_deref(),
        Some("units.IntStep.increment(Int? value)")
    );
    assert!(m.js_only.is_empty());
    assert!(!port.join("index.cjs").exists());
    assert!(!port.join("Cargo.toml").exists());
    let wrapper = fs::read_to_string(port.join(LOADER)).unwrap();
    assert!(
        wrapper.contains("static Integer increment(Integer value)"),
        "{wrapper}"
    );
    let implementation = port.join(package(&m)).join("port.py");
    let stub = fs::read_to_string(&implementation).unwrap();
    assert!(
        stub.contains("def increment(value: int | None) -> int | None:"),
        "{stub}"
    );
    implementation
}

#[test]
fn native_stays_default_and_kotlin_refresh_keeps_java_transport_independent() {
    let root = project("native");
    run(&root, &["bridge", ".", UNIT, "--out", "native"]);
    let native = root.join("native");
    assert_eq!(Manifest::load(&native).unwrap().kind, Kind::Ffi);
    assert!(native.join("src/port.rs").is_file());
    let root = project("pins");
    let implementation = bridge(&root);
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    let pins = &m.py_runtime.as_ref().unwrap().digests;
    assert_eq!(pins.len(), 5);
    assert!(pins.contains_key(LOADER));
    assert!(!pins.contains_key(JVM) && !port.join(JVM).exists());
    // Independent SHA-256 anchors: the boxed Kotlin transport, and the Java
    // (String) -> int release that must not change when adding Kotlin.
    assert_eq!(
        pins[TRANSPORT],
        "ccc61cc989b1c6842aec9b6ba29a7c7326fe4a9a43f91a8a50b8634cbd73b329"
    );
    for (file, hash) in pins {
        let text = fs::read_to_string(port.join(file)).unwrap();
        assert_eq!(
            &digest(text.replace("\r\n", "\n").as_bytes()),
            hash,
            "{file}"
        );
    }
    fs::write(&implementation, GOOD).unwrap();
    fs::write(port.join(TRANSPORT), "// stale\n").unwrap();
    run(&root, &["refresh", "port"]);
    assert_eq!(fs::read_to_string(implementation).unwrap(), GOOD);
    assert_eq!(
        digest(&fs::read(port.join(TRANSPORT)).unwrap()),
        pins[TRANSPORT]
    );
    assert_eq!(Manifest::load(&port).unwrap().py_runtime, m.py_runtime);

    // Bridge discovers a project's language from its sources, not --lang.
    // Exercise Java in its own project, not in the Kotlin unit.
    let java = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-kotlin-java-pin-{}",
        std::process::id()
    )));
    fs::create_dir(java.join("units")).unwrap();
    fs::write(
        java.join("units/TextUnits.java"),
        include_str!("fixtures/lib/java/units/TextUnits.java"),
    )
    .unwrap();
    run(
        &java,
        &[
            "bridge",
            ".",
            "units/TextUnits.java",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    );
    let folder = java.join("port");
    let runtime = Manifest::load(&folder).unwrap().py_runtime.unwrap();
    assert_eq!(
        runtime.digests[JVM],
        "7e2bddd61dfa7dca3bb0df1ef9a8df5bb0a63d2a29bd2b064c4b524486578e49"
    );
    assert_eq!(
        digest(&fs::read(folder.join(JVM)).unwrap()),
        runtime.digests[JVM]
    );
    assert!(!runtime.digests.contains_key(TRANSPORT) && !folder.join(TRANSPORT).exists());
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
        assert_eq!(c["fn"], "increment");
        assert_eq!(c["post"], true);
        assert!(
            c.get("failure").is_none() && c.get("error").is_none(),
            "{c}"
        );
        let args = c["args"].as_array().unwrap();
        assert_eq!(args.len(), 1);
        let expected = if args[0].is_null() {
            Value::Null
        } else {
            let n = i32::try_from(args[0].as_i64().unwrap()).unwrap();
            json!(n.wrapping_add(1))
        };
        // A missing result must never count as a returned null.
        assert_eq!(c.get("ok"), Some(&expected), "{c}");
        if c["from"]["source"] == "inputs" {
            manual.push(c);
        }
    }
    manual.sort_by_key(|c| c["from"]["line"].as_u64().unwrap());
    assert_eq!(manual.len(), 5);
    let inputs = [
        Value::Null,
        json!(0),
        json!(-1),
        json!(i32::MAX),
        json!(i32::MIN),
    ];
    for (index, input) in inputs.into_iter().enumerate() {
        assert_eq!(manual[index]["from"]["line"], index + 1);
        assert_eq!(manual[index]["args"], json!([input]));
    }
    cases.len()
}

#[test]
fn kotlin_replays_boxed_null_zero_and_signed_wrap_with_nonempty_held_out_inputs() {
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
    for file in [LOADER, TRANSPORT] {
        assert!(detail("generated").contains(file));
    }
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
            String::from_utf8_lossy(&out.stderr).contains("Kotlin Python worker"),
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
fn strict_kotlin_selftest_requires_every_control_and_the_real_gate() {
    if !ready() {
        return;
    }
    let root = project("strict");
    runtime_tools(&root);
    let result = report(
        &root,
        &["selftest", "--lang", "kotlin", "--strict", "--json"],
    );
    assert_eq!(result["passed"], true, "{result:#}");
    assert_eq!(result["not_run"], json!([]));
    let expected = [
        "null-to-zero",
        "zero-to-null",
        "saturating-add",
        "integer-overflow",
        "wrong-bool",
        "wrong-float",
        "worker-failure",
        "wrong-types",
        "good-port",
    ];
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, id) in rows.iter().zip(expected) {
        assert_eq!(row["language"], "Kotlin to Python");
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
