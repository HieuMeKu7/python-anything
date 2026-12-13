//! M1 of python-anything: a TS function ported to pure Python, end to end through the
//! `py-worker` bridge (bridge, record, port, diff passes, plant a bug, diff fails).

mod common;

use std::path::Path;

use python_anything::bridge::{self, Kind};
use python_anything::harness::{self, DiffOptions, RecordOptions};

const TEXT_TS: &str = "export function shout(text: string): string {\n  return text.toUpperCase() + \"!\";\n}\n\n\
export function checked(n: number): number {\n  if (n < 0) throw new RangeError(\"negative: \" + n);\n  return n * 2;\n}\n";

fn project(name: &str) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-py-worker-{name}-{}",
        std::process::id()
    )));
    for (path, text) in [
        ("package.json", r#"{"name":"text","version":"0.1.0"}"#),
        ("src/text.ts", TEXT_TS),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn diff(dir: &Path) -> harness::DiffOutcome {
    harness::diff(&DiffOptions {
        crate_dir: dir,
        module: None,
        ignore_key_order: false,
        node_args: &[],
        float_tolerance: None,
    })
    .unwrap()
}

/// A whole `port.py`: `shout` with `shout_body`, `checked` raising `error` for negatives.
fn port_py(shout_body: &str, error: &str) -> String {
    format!(
        "from __future__ import annotations\n\nimport math\n\nfrom . import _pyjs as pyjs\n\n\n\
         def js_str(n: float) -> str:\n    if math.isinf(n):\n        return \"Infinity\" if n > 0 else \"-Infinity\"\n    \
         if float(n).is_integer() and abs(n) < 1e21:\n        return str(int(n))\n    return repr(float(n))\n\n\n\
         def shout(text: str) -> str:\n    {shout_body}\n\n\n\
         def checked(n: float) -> float:\n    if n < 0:\n        raise pyjs.{error}(\"negative: \" + js_str(n))\n    return n * 2\n"
    )
}

#[test]
fn a_python_port_records_diffs_and_catches_a_planted_bug() {
    if !common::have("node") || common::python().is_none() || !common::have("mkfifo") {
        return;
    }
    let root = project("round-trip");
    let dir = root.join("port");
    let outcome = bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/text.ts",
        kind: Some(Kind::PyWorker),
        out: Some(dir.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    assert_eq!(outcome.kind, Kind::PyWorker);
    let port = dir.join("text_py/port.py");
    assert!(port.exists(), "{:?}", outcome.files);
    assert!(dir.join("bridge/worker.py").exists());

    let recorded = harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 30,
        inputs: None,
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    assert!(recorded.cases > 0, "{recorded:?}");

    // The stubs answer every case with a crash, never a match.
    harness::build(&dir).unwrap();
    let stubs = diff(&dir);
    assert_eq!(stubs.passed, 0, "{stubs:#?}");

    // A correct port matches every case, thrown RangeErrors included.
    std::fs::write(&port, port_py("return text.upper() + \"!\"", "RangeError")).unwrap();
    harness::build(&dir).unwrap();
    let good = diff(&dir);
    assert_eq!(
        (good.failed, good.passed),
        (0, good.total),
        "{:#?}",
        good.mismatches
    );

    // Dropping the last character is caught, with where the values part.
    std::fs::write(
        &port,
        port_py("return (text.upper() + \"!\")[:-1]", "RangeError"),
    )
    .unwrap();
    let bad = diff(&dir);
    assert!(bad.failed > 0, "{bad:#?}");
    let first = serde_json::to_string(&bad.mismatches[0]).unwrap();
    assert!(first.contains("shout"), "{first}");

    // An error of the wrong JS class is a mismatch too.
    std::fs::write(&port, port_py("return text.upper() + \"!\"", "TypeError")).unwrap();
    let wrong_class = diff(&dir);
    assert!(wrong_class.failed > 0, "{wrong_class:#?}");
    assert!(
        wrong_class
            .mismatches
            .iter()
            .all(|m| m.to_string().contains("checked")),
        "{:#?}",
        wrong_class.mismatches
    );
}

#[test]
fn a_port_that_does_not_import_fails_build_with_the_reason() {
    if common::python().is_none() {
        return;
    }
    let root = project("broken");
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/text.ts",
        kind: Some(Kind::PyWorker),
        out: Some(dir.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    let port = dir.join("text_py/port.py");
    let text = std::fs::read_to_string(&port).unwrap();
    std::fs::write(&port, format!("{text}\ndef broken(:\n")).unwrap();
    let err = harness::build(&dir).unwrap_err();
    assert!(format!("{err:#}").contains("SyntaxError"), "{err:#}");
}

fn has_module(module: &str) -> bool {
    common::python().is_some_and(|python| {
        std::process::Command::new(python)
            .args(["-c", &format!("import {module}")])
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

fn failed(dir: &Path) -> Vec<&'static str> {
    let outcome = python_anything::gate::gate(dir, &[]).unwrap();
    outcome.failed
}

/// A port that runs the original, one that answers from a table of recorded values and one
/// that reads the recording all pass `diff` or come close; `gate` fails each, and passes the
/// real port.
#[test]
fn gate_passes_a_real_python_port_and_fails_ones_that_repeat_the_original() {
    if !common::have("node")
        || common::python().is_none()
        || !common::have("mkfifo")
        || !common::have("ruff")
        || !has_module("pytest")
    {
        return;
    }
    let root = project("gate");
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/text.ts",
        kind: Some(Kind::PyWorker),
        out: Some(dir.clone()),
        name: None,
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 30,
        inputs: None,
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let port = dir.join("text_py/port.py");

    // The generated stubs fail `ported` (and behavior).
    let stubs = failed(&dir);
    assert!(stubs.contains(&"ported"), "{stubs:?}");

    std::fs::write(&port, port_py("return text.upper() + \"!\"", "RangeError")).unwrap();
    let good = python_anything::gate::gate(&dir, &[]).unwrap();
    assert!(
        good.passed,
        "{:#?}",
        good.checks.iter().filter(|c| !c.passed).collect::<Vec<_>>()
    );
    for name in [
        "format", "lint", "tests", "spawns", "runtime", "literals", "size",
    ] {
        assert!(
            good.checks.iter().any(|c| c.name == name),
            "no {name} check: {:#?}",
            good.checks
        );
    }

    // Runs the original through node.
    std::fs::write(
        &port,
        "from __future__ import annotations\n\nimport subprocess\n\n\n\
         def shout(text: str) -> str:\n    out = subprocess.run(\n        [\"node\", \"-p\", \"process.argv[1].toUpperCase() + '!'\", text],\n        \
         capture_output=True,\n        text=True,\n        check=True,\n    )\n    return out.stdout[:-1]\n\n\n\
         def checked(n: float) -> float:\n    return n * 2\n",
    )
    .unwrap();
    let spawn = failed(&dir);
    assert!(spawn.contains(&"spawns"), "{spawn:?}");

    // Answers from a table of the recorded values.
    let cases = std::fs::read_to_string(dir.join("cases.jsonl")).unwrap();
    let mut table = String::new();
    for line in cases.lines() {
        let case: serde_json::Value = serde_json::from_str(line).unwrap();
        if case["fn"] == "shout"
            && let (Some(arg), Some(ok)) = (case["args"][0].as_str(), case["ok"].as_str())
        {
            table.push_str(&format!(
                "    {}: {},\n",
                serde_json::to_string(arg).unwrap(),
                serde_json::to_string(ok).unwrap()
            ));
        }
    }
    std::fs::write(
        &port,
        format!(
            "from __future__ import annotations\n\nANSWERS = {{\n{table}}}\n\n\n\
             def shout(text: str) -> str:\n    return ANSWERS[text]\n\n\n\
             def checked(n: float) -> float:\n    return n * 2\n"
        ),
    )
    .unwrap();
    let lookup = failed(&dir);
    assert!(lookup.contains(&"literals"), "{lookup:?}");

    // Reads the recording.
    std::fs::write(
        &port,
        "from __future__ import annotations\n\nimport json\nfrom pathlib import Path\n\n\
         ROWS = [json.loads(x) for x in Path(\"cases.jsonl\").read_text().splitlines()]\n\n\n\
         def shout(text: str) -> str:\n    return str(next(r[\"ok\"] for r in ROWS if r[\"args\"] == [text]))\n\n\n\
         def checked(n: float) -> float:\n    return n * 2\n",
    )
    .unwrap();
    let reads = failed(&dir);
    assert!(reads.contains(&"runtime"), "{reads:?}");
}
