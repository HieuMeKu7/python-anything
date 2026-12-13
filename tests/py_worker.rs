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
        || !common::python_gate_tools()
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
        "format", "lint", "types", "tests", "spawns", "runtime", "literals", "size",
    ] {
        assert!(
            good.checks.iter().any(|c| c.name == name),
            "no {name} check: {:#?}",
            good.checks
        );
    }

    // D5: a lazy dependency is never reached by the recording or the worker ping.
    // A dependency used in an uncalled path must not silently pass the gate.
    let good_source = std::fs::read_to_string(&port).unwrap();
    let lazy = format!(
        "{good_source}\n\ndef optional_feature() -> object:\n    import pa_missing_dep as feature\n\n    return feature\n"
    );
    std::fs::write(&port, &lazy).unwrap();
    let missing = failed(&dir);
    assert!(missing.contains(&"dependencies"), "{missing:?}");

    // A declaration alone neither approves a dependency nor exposes host packages.
    let pyproject = dir.join("pyproject.toml");
    let original = std::fs::read_to_string(&pyproject).unwrap();
    let declared = original.replace(
        "dependencies = []",
        "dependencies = [\"pa-missing-dep==1.0\"]",
    );
    for (project, why) in [
        (declared.clone(), "dependency-decisions"),
        (
            format!(
                "{declared}\n[tool.python-anything.dependency-decisions]\npa_missing_dep = \"required for optional formatting\"\n"
            ),
            "not available under python -I -S",
        ),
    ] {
        std::fs::write(&pyproject, project).unwrap();
        let outcome = python_anything::gate::gate(&dir, &[]).unwrap();
        assert!(
            outcome
                .checks
                .iter()
                .any(|c| c.name == "dependencies" && !c.passed && c.detail.contains(why)),
            "{:?}",
            outcome.checks
        );
    }
    std::fs::write(&pyproject, original).unwrap();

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

    // Hides the table in the pinned `pyjs`, which the other checks skip.
    std::fs::write(&port, port_py("return text.upper() + \"!\"", "RangeError")).unwrap();
    let pyjs = dir.join("text_py/_pyjs/__init__.py");
    let original = std::fs::read_to_string(&pyjs).unwrap();
    std::fs::write(&pyjs, format!("{original}\nANSWERS = {{\n{table}}}\n")).unwrap();
    let hidden = failed(&dir);
    assert!(hidden.contains(&"generated"), "{hidden:?}");
    std::fs::write(&pyjs, original).unwrap();
    std::fs::write(dir.join("text_py/_pyjs/answers.py"), "X = 1\n").unwrap();
    let added = failed(&dir);
    assert!(added.contains(&"generated"), "{added:?}");
}

/// M3: values beyond JSON (bigint, Map, Set, bytes, `-0`, NaN), arguments the original changes,
/// printed output and classes through handles. A correct Python port passes `diff` and `gate`,
/// held-out included; a port that forgets a mutation, prints nothing or loses a class's state
/// fails `diff`.
#[test]
fn values_effects_and_classes_pass_diff_and_gate() {
    if !common::have("node")
        || common::python().is_none()
        || !common::have("mkfifo")
        || !common::python_gate_tools()
    {
        return;
    }
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-py-worker-m3-{}",
        std::process::id()
    )));
    for (path, text) in [
        ("package.json", r#"{"name":"m3","version":"0.1.0"}"#),
        (
            "src/vals.ts",
            include_str!("fixtures/py-worker/src/vals.ts"),
        ),
        (
            "src/stats.ts",
            include_str!("fixtures/classes/src/stats.ts"),
        ),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    for (unit, out, port, good) in [
        (
            "src/vals.ts",
            "vals",
            "vals_py/port.py",
            include_str!("fixtures/py-worker/ports/vals.py"),
        ),
        (
            "src/stats.ts",
            "stats",
            "stats_py/port.py",
            include_str!("fixtures/py-worker/ports/stats.py"),
        ),
    ] {
        let dir = root.join(out);
        bridge::bridge(&bridge::Options {
            root: &root,
            unit,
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
        let port = dir.join(port);
        std::fs::write(&port, good).unwrap();
        harness::build(&dir).unwrap();
        let outcome = diff(&dir);
        assert_eq!(
            (outcome.failed, outcome.passed),
            (0, outcome.total),
            "{unit}: {:#?}",
            outcome.mismatches
        );
        let gate = python_anything::gate::gate(&dir, &[]).unwrap();
        assert!(
            gate.passed,
            "{unit}: {:#?}",
            gate.checks.iter().filter(|c| !c.passed).collect::<Vec<_>>()
        );
        assert!(
            gate.checks.iter().any(|c| c.name == "held-out" && c.passed),
            "{unit}: {:#?}",
            gate.checks
        );

        // Each planted bug is a mismatch in the function or method it is in.
        let bugs: &[(&str, &str, &str)] = if out == "vals" {
            &[
                (
                    "    list.append(x)\n    list.append(x)\n",
                    "    list.append(x)\n    list.append(x)\n    list.append(x)\n",
                    "pushTwice",
                ),
                ("    print(\"hi \" + name)\n", "    _ = name\n", "greet"),
                (
                    "    return pyjs.BigInt(a + b)\n",
                    "    return pyjs.BigInt(a + b + 1)\n",
                    "addBig",
                ),
                (
                    "    return pyjs.JSSet(xs)\n",
                    "    return pyjs.JSSet(reversed(xs))\n",
                    "unique",
                ),
                (
                    "    return pyjs.sort(list(xs))\n",
                    "    return list(builtins_sorted(xs))\n",
                    "sorted",
                ),
            ]
        } else {
            &[
                (
                    "    def reset(self) -> None:\n        self.words = 0\n",
                    "    def reset(self) -> None:\n        self.words = 1\n",
                    "TextStats",
                ),
                ("            evicted.append(oldest)\n", "", "LruCache"),
            ]
        };
        for (from, to, name) in bugs {
            assert!(good.contains(from), "{unit}: no {from:?}");
            let mut bad = good.replacen(from, to, 1);
            if bad.contains("builtins_sorted") {
                bad = bad.replace(
                    "import math\n",
                    "import math\nfrom builtins import sorted as builtins_sorted\n",
                );
            }
            std::fs::write(&port, bad).unwrap();
            let outcome = diff(&dir);
            assert!(
                outcome.failed > 0,
                "{unit}: planted bug in {name} not caught"
            );
            assert!(
                outcome
                    .mismatches
                    .iter()
                    .any(|m| m.to_string().contains(name)),
                "{unit}: {name}: {:#?}",
                outcome.mismatches
            );
        }
        std::fs::write(&port, good).unwrap();
    }
}

/// Exercise the isolated probe against a synthetic, preinstalled distribution. Its
/// distribution name is intentionally different from the module import name.
#[test]
fn dependency_probe_requires_the_right_provider_version_and_working_import() {
    let Some(python) = common::python() else {
        return;
    };
    let root = project("dependency-probe");
    let dist = root.join("sample_dist-1.0.dist-info");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(
        dist.join("METADATA"),
        "Metadata-Version: 2.1\nName: sample-dist\nVersion: 1.0\n",
    )
    .unwrap();
    std::fs::write(dist.join("top_level.txt"), "sample_import\n").unwrap();
    let module = root.join("sample_import.py");
    std::fs::write(&module, "VALUE = 1\n").unwrap();
    let probe = |requirement: &str, decisions: &[&str], table: &[&str]| {
        let input =
            serde_json::json!([{"sample_import": "port.py:5"}, [requirement], decisions, table]);
        let script = format!(
            "import sys\nsys.path.append(sys.argv.pop())\n{}",
            include_str!("../src/gate/dependencies.py")
        );
        std::process::Command::new(python)
            .args(["-I", "-S", "-B", "-c", &script, &input.to_string()])
            .arg(root.as_ref())
            .output()
            .unwrap()
    };
    let good = probe("sample-dist==1.0", &[], &["Sample_Dist"]);
    assert!(
        good.status.success(),
        "{}",
        String::from_utf8_lossy(&good.stderr)
    );
    assert!(probe("sample-dist", &["sample-dist"], &[]).status.success());
    assert!(
        !probe("sample-dist==1.1", &["sample-dist"], &[])
            .status
            .success()
    );
    assert!(!probe("sample-dist", &[], &[]).status.success());
    assert!(
        !probe("sample-dist>=0", &["sample-dist"], &[])
            .status
            .success()
    );
    std::fs::write(module, "raise ImportError('unavailable')\n").unwrap();
    assert!(!probe("sample-dist", &["sample-dist"], &[]).status.success());
}

/// Nothing observable changes in JS. The gate must still reject a bad annotation
/// and name the failing check in machine-readable CLI output.
#[test]
fn strict_types_are_required_even_when_behavior_matches() {
    if !common::have("node") || !common::have("mkfifo") || !common::python_gate_tools() {
        return;
    }
    let root = project("mypy");
    let run = |args: &[&str]| {
        common::cli()
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        &[
            "bridge",
            ".",
            "src/text.ts",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ][..],
        &["record", "port", "--count", "30"][..],
    ] {
        let out = run(args);
        assert!(out.status.success(), "{args:?}: {out:?}");
    }
    let file = root.join("port/text_py/port.py");
    let good = port_py("return text.upper() + \"!\"", "RangeError");
    // Omit the annotation: mypy's default mode would not flag this.
    std::fs::write(
        &file,
        good.replace("shout(text: str) -> str", "shout(text: str)"),
    )
    .unwrap();
    let out = run(&["gate", "port", "--json"]);
    assert!(!out.status.success(), "{out:?}");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["failed"], serde_json::json!(["types"]), "{report:#}");
    let types = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "types")
        .unwrap();
    let detail = types["detail"].as_str().unwrap();
    assert!(
        detail.contains("mypy --strict") && detail.contains("port.py"),
        "{detail}"
    );
    assert!(types["fix"].as_str().unwrap().contains("mypy --strict"));
}
