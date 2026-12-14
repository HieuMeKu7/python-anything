//! Opt-in Python-to-Python verification. Neither the recordings nor their
//! fingerprints are supplied by the test: only the live original writes them.
mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use python_anything::bridge::{Kind, Manifest};
use python_anything::{lang::Lang, py_worker};
use serde_json::{Value, json};

const SOURCE: &str = r#"def checked(n: int) -> int:
    if n < 0:
        raise ValueError("negative score")
    return n


def mirror(x: float) -> float:
    return x * 1.0


def flip(flags: list[bool]) -> list[bool]:
    return [not item for item in flags]


def backward(text: str | None) -> str:
    return "missing" if text is None else text[::-1]
"#;
const GOOD: &str = r#"def checked(n: int) -> int:
    if n >= 0:
        return n
    raise ValueError("negative score")


def mirror(x: float) -> float:
    return x


def flip(flags: list[bool]) -> list[bool]:
    return [flag is False for flag in flags]


def backward(text: str | None) -> str:
    if text is None:
        return "missing"
    return "".join(reversed(text))
"#;
const INPUTS: &str = r#"{"fn":"checked","args":[9007199254740993]}
{"fn":"checked","args":[1]}
{"fn":"checked","args":[-3]}
{"fn":"mirror","args":[-0.0]}
{"fn":"flip","args":[[true,false]]}
{"fn":"flip","args":[[]]}
{"fn":"backward","args":[null]}
{"fn":"backward","args":["é😀"]}
"#;
const PORT: &str = "port/scores_py/port.py";
const BRIDGE: &[&str] = &[
    "bridge",
    ".",
    "algorithms.py",
    "--kind",
    "py-worker",
    "--name",
    "scores-py",
    "--out",
    "port",
];

fn fixture(label: &str, source: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-python-source-{label}-{}",
        std::process::id()
    )));
    fs::write(
        root.join("pyproject.toml"),
        "[project]\nname = \"source\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    fs::write(root.join("algorithms.py"), source).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn cli(root: &Path, args: &[&str]) -> Output {
    let cache = root.join(".cache");
    common::cli()
        .current_dir(root)
        .env("XDG_CACHE_HOME", &cache)
        .env("RUFF_CACHE_DIR", cache.join("ruff"))
        .env("MYPY_CACHE_DIR", cache.join("mypy"))
        .args(args)
        .output()
        .unwrap()
}

fn run(root: &Path, args: &[&str]) {
    let out = cli(root, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
}

fn report(root: &Path, args: &[&str], status: i32) -> Value {
    let out = cli(root, args);
    assert_eq!(out.status.code(), Some(status), "{args:?}: {out:?}");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {out:?}"))
}

fn bridge(root: &Path) -> Manifest {
    run(root, BRIDGE);
    let dir = root.join("port");
    let m = Manifest::load(&dir).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    assert_eq!(m.language, Lang::Python);
    assert_eq!(m.exports.len(), 4);
    assert!(m.js_only.is_empty());
    assert!(!dir.join("Cargo.toml").exists() && !dir.join("index.cjs").exists());
    let pins = m.py_runtime.as_ref().unwrap();
    assert_eq!(pins.protocol, 4);
    for rel in [
        "bridge/worker.py",
        "bridge/python_driver.py",
        "scores_py/_pyjs/__init__.py",
        "scores_py/_pyjs/VERSION",
    ] {
        let file = fs::read_to_string(dir.join(rel)).unwrap();
        assert_eq!(
            pins.digests[rel],
            py_worker::digest(file.replace("\r\n", "\n").as_bytes()),
            "{rel}"
        );
    }
    m
}

#[test]
fn native_python_still_defaults_to_pyo3() {
    let root = fixture("native", "def checked(n: int) -> int:\n    return n\n");
    run(&root, &["bridge", ".", "algorithms.py", "--out", "native"]);
    let dir = root.join("native");
    assert_eq!(Manifest::load(&dir).unwrap().kind, Kind::Pyo3);
    assert!(dir.join("src/port.rs").is_file());
    assert!(!dir.join("bridge/worker.py").exists());
}

#[test]
fn python_source_records_real_calls_and_passes_a_fresh_gate() {
    if !common::python_gate_tools() {
        return;
    }
    let root = fixture("gate", SOURCE);
    bridge(&root);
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
    let evidence = fs::read_to_string(root.join("port/cases.jsonl")).unwrap();
    let fingerprint = fs::read(root.join("port/recorded-from.json")).unwrap();
    let n = evidence.lines().count();
    assert!(n > INPUTS.lines().count());
    for line in evidence.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["python_source"], 1, "{row}");
        assert!(row.get("failure").is_none(), "{row}");
    }
    fs::write(root.join(PORT), GOOD).unwrap();
    run(&root, &["build", "port"]);
    let diff = report(&root, &["diff", "port", "--json"], 0);
    assert_eq!(diff["total"], n, "{diff}");
    assert_eq!(diff["passed"], n, "{diff}");
    assert_eq!(diff["failed"], 0, "{diff}");
    let gate = report(
        &root,
        &["gate", "port", "--held-out-seed", "7", "--json"],
        0,
    );
    assert_eq!(gate["passed"], true, "{gate}");
    assert_eq!(gate["behavior"], json!({"matched": n, "total": n}));
    assert_eq!(gate["comparison"]["messages"], true);
    for key in ["dropped", "known_diffs", "unchecked_messages"] {
        assert_eq!(gate["comparison"][key], 0, "{gate}");
    }
    let checks = gate["checks"].as_array().unwrap();
    let detail = |name: &str| {
        checks
            .iter()
            .find(|c| c["name"] == name && c["passed"] == true)
            .unwrap_or_else(|| panic!("missing {name}: {gate}"))["detail"]
            .as_str()
            .unwrap()
    };
    for check in ["generated", "isolated", "types", "tests", "recording"] {
        detail(check);
    }
    let held = detail("held-out");
    assert!(
        regex::Regex::new(r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed")
            .unwrap()
            .is_match(held),
        "{held}"
    );
    assert_eq!(
        fs::read_to_string(root.join("algorithms.py")).unwrap(),
        SOURCE
    );
    assert_eq!(
        fs::read_to_string(root.join("port/cases.jsonl")).unwrap(),
        evidence
    );
    assert_eq!(
        fs::read(root.join("port/recorded-from.json")).unwrap(),
        fingerprint
    );
}

#[test]
fn python_source_preserves_exact_types_signed_zero_and_builtin_exceptions() {
    if common::python().is_none() {
        return;
    }
    let root = fixture("exact", SOURCE);
    bridge(&root);
    run(
        &root,
        &["record", "port", "--count", "0", "--inputs", "inputs.jsonl"],
    );
    let path = root.join("port/cases.jsonl");
    let evidence = fs::read_to_string(&path).unwrap();
    let rows: Vec<Value> = evidence
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), INPUTS.lines().count());
    for (line, row) in INPUTS.lines().zip(&rows) {
        let input: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["fn"], input["fn"]);
        assert_eq!(row["args"], input["args"]);
    }
    assert_eq!(rows[0]["ok"], 9_007_199_254_740_993_i64);
    assert_eq!(rows[1]["ok"], 1);
    assert_eq!(rows[2]["error"], "ValueError: negative score");
    assert_eq!(rows[2]["exception"], "ValueError");
    assert_eq!(rows[2]["exception_args"], json!(["negative score"]));
    assert!(rows[2].get("ok").is_none());
    assert_eq!(
        rows[3]["ok"].as_f64().unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(rows[4]["ok"], json!([false, true]));
    assert_eq!(rows[5]["ok"], json!([]));
    assert_eq!(rows[6]["ok"], "missing");
    assert_eq!(rows[7]["ok"], "😀é");

    let diff = ["diff", "port", "--json", "--all"];
    let port = root.join(PORT);
    fs::write(&port, GOOD).unwrap();
    run(&root, &["build", "port"]);
    assert_eq!(report(&root, &diff, 0)["passed"], rows.len());
    for (from, to, name) in [
        ("return n", "return int(float(n))", "checked"),
        ("return n", "return True if n == 1 else n", "checked"),
        ("ValueError", "TypeError", "checked"),
        ("negative score", "wrong message", "checked"),
        ("return x", "return abs(x)", "mirror"),
        ("flag is False", "int(not flag)", "flip"),
        // The values match for every call, but the empty result aliases its input.
        (
            "return [flag is False for flag in flags]",
            "return [not flag for flag in flags] if flags else flags",
            "flip",
        ),
        ("return \"missing\"", "return \"\"", "backward"),
    ] {
        fs::write(&port, GOOD.replace(from, to)).unwrap();
        let wrong = report(&root, &diff, 1);
        assert_eq!(wrong["failed"], 1, "{to}: {wrong}");
        assert_eq!(wrong["passed"], rows.len() - 1, "{to}: {wrong}");
        assert_eq!(wrong["mismatches"][0]["fn"], name, "{to}: {wrong}");
    }
    assert_eq!(fs::read_to_string(path).unwrap(), evidence);
}

#[test]
fn an_exception_with_identical_text_but_different_arguments_is_not_just_wording() {
    if common::python().is_none() {
        return;
    }
    let source = SOURCE.replace("ValueError(\"negative score\")", "ValueError(1)");
    let root = fixture("exception", &source);
    bridge(&root);
    run(
        &root,
        &["record", "port", "--count", "0", "--inputs", "inputs.jsonl"],
    );
    let saved = fs::read(root.join("port/cases.jsonl")).unwrap();
    for (replacement, cause) in [
        ("ValueError(\"1\")", "exception arguments"),
        ("TypeError(1)", "error class"),
    ] {
        fs::write(
            root.join(PORT),
            GOOD.replace("ValueError(\"negative score\")", replacement),
        )
        .unwrap();
        let wrong = report(&root, &["diff", "port", "--json"], 1);
        assert_eq!(wrong["failed"], 1, "{wrong}");
        assert_eq!(wrong["wording_only"], 0, "{wrong}");
        assert_eq!(wrong["groups"][0]["cause"], cause, "{wrong}");
    }
    assert_eq!(fs::read(root.join("port/cases.jsonl")).unwrap(), saved);
}

fn staged_calls(root: &Path, manifest: &Manifest, requests: &[Value]) -> Vec<Value> {
    let dir = common::Scratch(py_worker::stage(&root.join("port"), manifest).unwrap());
    assert!(!dir.join("algorithms.py").exists());
    assert!(!dir.join("cases.jsonl").exists());
    let mut child = Command::new(common::python().unwrap())
        .current_dir(&dir)
        .env("PYTHONPATH", root)
        .args(["-I", "-S", "-B", "bridge/worker.py", "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for request in requests {
        writeln!(stdin, "{request}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let mut lines = out
        .stdout
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|line| serde_json::from_slice::<Value>(line).unwrap());
    assert_eq!(lines.next().unwrap()["ready"], 1, "{out:?}");
    let rows: Vec<_> = lines.collect();
    assert_eq!(rows.len(), requests.len(), "{out:?}");
    for (row, request) in rows.iter().zip(requests) {
        assert_eq!(row["id"], request["id"]);
    }
    rows
}

#[test]
fn isolated_port_never_needs_the_source_or_confuses_an_import_failure_with_a_throw() {
    if common::python().is_none() {
        return;
    }
    let root = fixture("isolated", SOURCE);
    let m = bridge(&root);
    run(
        &root,
        &["record", "port", "--count", "0", "--inputs", "inputs.jsonl"],
    );
    let port = root.join(PORT);
    fs::write(&port, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let source = root.join("algorithms.py");
    let hidden = root.join("not-importable.txt");
    fs::rename(&source, &hidden).unwrap();
    let diff = report(&root, &["diff", "port", "--json"], 0);
    assert_eq!(diff["passed"], INPUTS.lines().count());
    let verified = python_anything::recording::verify(
        &root.join("port"),
        &m,
        python_anything::recording::VerifyOptions {
            per_export: true,
            ..Default::default()
        },
    );
    assert!(
        verified.problems.iter().any(|p| p.contains("unavailable")),
        "{verified:?}"
    );
    let error = json!({"id":2, "fn":"checked", "args":[-3]});
    let rows = staged_calls(
        &root,
        &m,
        &[
            json!({"id":1, "fn":"checked", "args":[123]}),
            error.clone(),
            json!({"id":3, "fn":"absent", "args":[]}),
            json!({"id":4, "fn":"checked", "args":[true]}),
        ],
    );
    assert_eq!(rows[0]["ok"], 123);
    assert_eq!(rows[1]["exception"], "ValueError");
    assert_eq!(rows[1]["exception_args"], json!(["negative score"]));
    assert!(rows[1].get("failure").is_none());
    assert_eq!(rows[2]["failure"], "protocol", "{rows:?}");
    assert_eq!(rows[3]["failure"], "bridge", "{rows:?}");
    fs::rename(hidden, source).unwrap();

    // A missing import or a top-level failure with the exact exception type
    // and text of a recorded error cannot pass as that function's answer.
    fs::write(root.join("outside_package.py"), "present = True\n").unwrap();
    for prefix in [
        "import algorithms",
        "import outside_package",
        "raise ValueError(\"negative score\")",
    ] {
        fs::write(&port, format!("{prefix}\n\n{GOOD}")).unwrap();
        let rows = staged_calls(&root, &m, std::slice::from_ref(&error));
        assert_eq!(rows[0]["failure"], "import", "{prefix}: {rows:?}");
        let build = common::cli()
            .current_dir(&root)
            .env("PYTHONPATH", &root.0)
            .args(["build", "port"])
            .output()
            .unwrap();
        assert!(!build.status.success(), "{prefix}: {build:?}");
    }
    fs::write(&port, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let init = root.join("port/scores_py/__init__.py");
    let original = fs::read_to_string(&init).unwrap();
    fs::write(
        &init,
        format!(
            "{original}
checked, mirror = mirror, checked
"
        ),
    )
    .unwrap();
    assert!(!cli(&root, &["build", "port"]).status.success());
    fs::write(&init, original).unwrap();
    for rel in ["bridge/python_driver.py", "bridge/worker.py"] {
        let file = root.join("port").join(rel);
        let bytes = fs::read_to_string(&file).unwrap();
        fs::write(&file, format!("{bytes}\n# changed\n")).unwrap();
        let out = cli(&root, &["build", "port"]);
        assert!(!out.status.success(), "accepted changed {rel}: {out:?}");
        fs::write(file, bytes).unwrap();
    }

    // This adapter has no legacy recordings. Even a legacy flag cannot
    // excuse a missing fingerprint on an otherwise valid set of cases.
    let dir = root.join("port");
    let manifest = dir.join("python-anything.json");
    let mut old: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    old["legacy_recording"] = json!(true);
    fs::write(manifest, old.to_string()).unwrap();
    fs::rename(dir.join("recorded-from.json"), dir.join("absent.json")).unwrap();
    let verified = python_anything::recording::verify(&dir, &m, Default::default());
    assert!(!verified.legacy && !verified.problems.is_empty());
}

#[test]
fn incomplete_or_unrepresentable_observations_never_publish_partial_evidence() {
    if common::python().is_none() {
        return;
    }
    for body in [
        "return flags", // alias
        "raise NotImplementedError()",
        "return [1]",
        "return [float('nan')]",
    ] {
        // Generate one valid original call before the unsupported observation.
        let source = SOURCE.replace("return [not item for item in flags]", body);
        let root = fixture("unsupported-outcome", &source);
        bridge(&root);
        let out = cli(
            &root,
            &["record", "port", "--count", "0", "--inputs", "inputs.jsonl"],
        );
        assert!(!out.status.success(), "{body}: {out:?}");
        assert!(!root.join("port/cases.jsonl").exists());
        assert!(!root.join("port/recorded-from.json").exists());
    }
}

#[test]
fn unsupported_signatures_and_bad_input_are_not_treated_as_valid_recordings() {
    if common::python().is_none() {
        return;
    }
    for source in [
        "def f(x):\n    return x\n",
        "async def f(x: int) -> int:\n    return x\n",
        "def f(x: int = 3) -> int:\n    return x\n",
        "def f(x: list[list[int]]) -> int:\n    return len(x)\n",
    ] {
        let root = fixture("unsupported", source);
        let out = cli(&root, BRIDGE);
        assert!(!out.status.success(), "{source}: {out:?}");
        assert!(!root.join("port/python-anything.json").exists());
    }
    let root = fixture("refuse", SOURCE);
    let mut batch = BRIDGE.to_vec();
    batch.extend(["--batch", "flip:flags"]);
    assert!(!cli(&root, &batch).status.success());
    bridge(&root);
    assert!(
        !cli(&root, &["refresh", "port", "--batch", "flip:flags"])
            .status
            .success()
    );
    let args = [
        "record",
        "port",
        "--count",
        "0",
        "--inputs",
        "invalid.jsonl",
    ];
    for bad in [
        json!({"fn":"checked","args":[true]}),
        json!({"fn":"checked","args":[9_223_372_036_854_775_808_u64]}),
        json!({"fn":"flip","args":[[1]]}),
        json!({"fn":"checked","args":[],"kwargs":{"n":1}}),
    ] {
        fs::write(
            root.join("invalid.jsonl"),
            format!("{}\n{bad}\n", INPUTS.lines().next().unwrap()),
        )
        .unwrap();
        let out = cli(&root, &args);
        assert!(!out.status.success(), "{bad}: {out:?}");
        assert!(!root.join("port/cases.jsonl").exists());
        assert!(!root.join("port/recorded-from.json").exists());
    }
    let out = cli(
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
    assert!(!out.status.success(), "{out:?}");
    assert!(!root.join("port/cases.jsonl").exists());
}
