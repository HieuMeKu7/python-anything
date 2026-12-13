//! M7: record real Ruby, then compare a pure Python implementation without Node,
//! mkfifo, Cargo or a native extension on the worker's PATH.

mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

const ORIGINAL: &str = include_str!("fixtures/lib/ruby/lib/arithmetic.rb");
const INPUTS: &str = include_str!("fixtures/lib/ruby/inputs.jsonl");
const GOOD: &str = include_str!("fixtures/lib/ruby/ports/arithmetic.py");

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-ruby-worker-{name}-{}",
        std::process::id()
    )));
    fs::create_dir(root.join("lib")).unwrap();
    fs::write(root.join("lib/arithmetic.rb"), ORIGINAL).unwrap();
    fs::write(root.join("inputs.jsonl"), INPUTS).unwrap();
    root
}

fn cli(root: &Path) -> Command {
    let mut cmd = common::cli();
    cmd.current_dir(root);
    #[cfg(unix)]
    {
        let bin = root.join(".tools");
        let find = |prog: &str| {
            std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|p| p.join(prog))
                .find(|p| p.is_file())
                .unwrap_or_else(|| panic!("no {prog}"))
        };
        if !bin.exists() {
            fs::create_dir(&bin).unwrap();
            for program in ["ruby", "ruff"] {
                std::os::unix::fs::symlink(find(program), bin.join(program)).unwrap();
            }
        }
        // Keep the virtual environment's executable path, not its realpath.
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

#[test]
fn ruby_worker_records_original_answers_and_passes_a_nonempty_gate() {
    if !common::have_ruby_3() || !common::python_gate_tools() {
        return;
    }
    let root = project("oracle");
    run(
        &root,
        &[
            "bridge",
            ".",
            "lib/arithmetic.rb",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    let wrapper = python_anything::harness_ruby::wrapper_path(&m);
    assert!(port.join(&wrapper).is_file());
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
    let cases: Vec<Value> = evidence
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    // The expected values check the recorder; only the live Ruby run writes cases.
    let answers = [
        25_i64,
        19,
        25,
        20,
        14,
        45,
        41,
        33,
        49,
        7,
        18_014_398_509_481_997,
        -18_014_398_509_481_975,
    ];
    for (i, line) in INPUTS.lines().enumerate() {
        let input: Value = serde_json::from_str(line).unwrap();
        let case = cases
            .iter()
            .find(|c| c["from"]["source"] == "inputs" && c["from"]["line"] == i + 1)
            .unwrap_or_else(|| panic!("no recorded input {}: {evidence}", i + 1));
        assert_eq!(case["fn"], input["fn"]);
        assert_eq!(case["args"], input["args"]);
        assert_eq!(case["kwargs"], input["kwargs"]);
        assert_eq!(case["post"], true);
        assert!(case.get("failure").is_none());
        if let Some(answer) = answers.get(i) {
            assert_eq!(case["ok"], *answer);
        } else {
            assert_eq!(case["error_type"], "ArgumentError");
            assert_eq!(
                case["error"],
                if i == 14 {
                    "unknown keyword: :bogus"
                } else {
                    "scale must be positive"
                }
            );
        }
    }

    fs::write(&implementation, GOOD).unwrap();
    run(&root, &["build", "port"]);
    let diff = report(&root, &["diff", "port", "--json"]);
    assert_eq!(diff["passed"], cases.len(), "{diff:#}");
    assert_eq!(diff["total"], cases.len());
    assert_eq!(diff["failed"], 0);
    let gate = report(&root, &["gate", "port", "--held-out-seed", "7", "--json"]);
    assert_eq!(gate["passed"], true, "{gate:#}");
    assert_eq!(
        gate["behavior"],
        json!({"matched":cases.len(),"total":cases.len()})
    );
    assert_eq!(gate["comparison"]["messages"], true);
    assert_eq!(gate["comparison"]["dropped"], 0);
    let check = |name: &str| {
        gate["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name && c["passed"] == true)
            .unwrap_or_else(|| panic!("missing {name}: {gate:#}"))["detail"]
            .as_str()
            .unwrap()
    };
    for name in ["generated", "recording", "types", "tests", "isolated"] {
        check(name);
    }
    let held = check("held-out");
    assert!(
        regex::Regex::new(
            r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original"
        )
        .unwrap()
        .is_match(held),
        "{held}"
    );

    for op in ["shadow", "enable"] {
        let out = cli(&root).args([op, "port"]).output().unwrap();
        assert!(
            !out.status.success(),
            "{op} unexpectedly switched the source"
        );
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("Ruby Python worker"),
            "{out:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(root.join("lib/arithmetic.rb")).unwrap(),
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
fn ruby_selftest_catches_each_wrong_port_for_the_right_reason() {
    if !common::have_ruby_3() || !common::python_gate_tools() {
        return;
    }
    let root = project("selftest");
    let report = report(&root, &["selftest", "--lang", "ruby", "--strict", "--json"]);
    assert_eq!(report["passed"], true, "{report:#}");
    assert_eq!(report["not_run"], json!([]));
    let want = [
        ("wrong-return", "diff"),
        ("integer-precision", "diff"),
        ("wrong-error-message", "diff"),
        ("worker-failure", "diff"),
        ("wrong-types", "gate: types"),
        ("good-port", "gate passed"),
    ];
    let rows = report["rows"].as_array().unwrap();
    assert_eq!(rows.len(), want.len());
    for (row, (id, by)) in rows.iter().zip(want) {
        assert_eq!(row["language"], "Ruby to Python");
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
fn ruby_still_defaults_to_the_native_bridge() {
    let root = project("native");
    let out = common::cli()
        .current_dir(&root)
        .args(["bridge", ".", "lib/arithmetic.rb", "--out", "native"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let port = root.join("native");
    assert_eq!(Manifest::load(&port).unwrap().kind, Kind::Ffi);
    assert!(port.join("Cargo.toml").exists());
    assert!(port.join("src/port.rs").exists());
    assert!(!port.join("bridge/worker.py").exists());
    assert_eq!(
        fs::read_to_string(root.join("lib/arithmetic.rb")).unwrap(),
        ORIGINAL
    );
}

#[test]
fn a_ruby_worker_requires_its_own_pinned_loader() {
    if !common::have_ruby_3() || common::python().is_none() {
        return;
    }
    let root = project("pins");
    let out = common::cli()
        .current_dir(&root)
        .args([
            "bridge",
            ".",
            "lib/arithmetic.rb",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    let fails_generated = |manifest: &Manifest| {
        python_anything::gate::enable_preflight(&port, manifest, false)
            .problems
            .iter()
            .any(|s| s.starts_with("generated:"))
    };
    assert!(!fails_generated(&m));
    let mut altered = m.clone();
    for (protocol, pyjs) in [(2, "0.3.0"), (3, "0.4.0")] {
        let pin = altered.py_runtime.as_mut().unwrap();
        pin.protocol = protocol;
        pin.pyjs = pyjs.into();
        assert!(fails_generated(&altered));
    }
    altered.py_runtime = None;
    assert!(fails_generated(&altered));
    fs::write(port.join("index.cjs"), "").unwrap();
    assert!(fails_generated(&m));
}
