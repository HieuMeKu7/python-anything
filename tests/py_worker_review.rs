//! Regressions from the review of the `py-worker` bridge. Each finding is a planted bug that
//! `diff` (or `gate`) has to refuse, or a value the bridge has to reject by name instead of
//! passing it on changed:
//! - P0-01: a bridge failure (an argument or result that does not cross, a Python exception that
//!   is not a JS error) is a crash, never an agreeing `TypeError`.
//! - P0-02: a class method is compared on what it printed and on the arguments it changed.
//! - P0-04: a result that is one of the original's arguments must be that object, not a copy, and
//!   a result that holds an argument or one object twice cannot pass as copies. Two arguments
//!   that are one object are refused by the wrapper.
//! - P1-05: `true`, `1` and `1n` stay three keys of a Set.
//! - P1-06: an array hole is refused, not read as `null`.
//! - P1-07: a typed array retains its kind.
//! - P1-09: a disposed instance is dropped in the worker, and a handle from a worker that exited
//!   is refused.
//! - P0-03: the worker imports the package and the standard library only: not a module next to
//!   the package nor one on `PYTHONPATH`, and `gate` fails on code it cannot read.
//! - P1-10: a worker that never gets ready, a call that never returns and a reply too large to
//!   hold each end in a crash within their limits, and the next call starts a fresh worker.
//! - P1-11, P1-12, P1-13: `gate` reads the port with Python's `ast` (aliases resolved, a mark is a
//!   comment with a reason), allows files, network, environment and command line one by one as
//!   the original uses them, counts recorded values together and fails what it cannot read.
//! - P2-18: the manifest pins the protocol, `pyjs` and the generated files' digests, so an
//!   upgrade of the tool does not fail an unchanged port, and `refresh` asks for a new `diff`.

mod common;

use std::path::{Path, PathBuf};

use python_anything::bridge::{self, Kind};
use python_anything::harness::{self, DiffOptions, RecordOptions};
use serde_json::Value;

const GOOD: &str = include_str!("fixtures/py-worker/ports/edge.py");

fn ready() -> bool {
    common::have("node") && common::python().is_some() && common::have("mkfifo")
}

/// The bridged, recorded `edge.ts` with the correct port built, and the path of `port.py`.
fn edge(name: &str) -> (common::Scratch, PathBuf, PathBuf) {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-py-review-{name}-{}",
        std::process::id()
    )));
    for (path, text) in [
        ("package.json", r#"{"name":"edge","version":"0.1.0"}"#),
        (
            "src/edge.ts",
            include_str!("fixtures/py-worker/src/edge.ts"),
        ),
        (
            "inputs.jsonl",
            include_str!("fixtures/py-worker/edge-inputs.jsonl"),
        ),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/edge.ts",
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
    let inputs = root.join("inputs.jsonl");
    harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 8,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let port = dir.join("edge_py/port.py");
    std::fs::write(&port, GOOD).unwrap();
    harness::build(&dir).unwrap();
    (root, dir, port)
}

fn mismatches(dir: &Path) -> Vec<Value> {
    let outcome = harness::diff(&DiffOptions {
        crate_dir: dir,
        module: None,
        ignore_key_order: false,
        node_args: &[],
        float_tolerance: None,
    })
    .unwrap();
    // The first mismatches, and one example of every distinct difference past them.
    let mut all = outcome.mismatches.clone();
    for group in &outcome.groups {
        let group = serde_json::to_value(group).unwrap();
        all.push(group["example"].clone());
    }
    all
}

fn name(m: &Value) -> &str {
    m["fn"].as_str().or(m["class"].as_str()).unwrap_or_default()
}

/// The mismatches of the correct port: only the values the bridge cannot carry, each refused by
/// name; never a silent pass.
fn expected_refusals(all: &[Value]) {
    for m in all {
        let text = m.to_string();
        let explained = match name(m) {
            // P0-04: the port returns a copy of its argument.
            "bump" => m["actual"]["returns_arg"] == "a copy, not the argument",
            // P0-04: the result shares objects a copy splits: the argument, one object twice.
            "wrap" => {
                m["actual"]["shares"] == "nothing: the parts are copies"
                    && m["expected"]["shares"] == "holds argument 1"
            }
            "twice" => {
                m["actual"]["shares"] == "nothing: the parts are copies"
                    && m["expected"]["shares"] == "holds one object at two places"
            }
            // P1-06: the hole is refused before the call.
            "present" => text.contains("array with holes"),
            _ => false,
        };
        assert!(explained, "unexpected mismatch: {m:#}");
    }
    for (unit, at_least) in [("bump", 1), ("present", 1), ("wrap", 1), ("twice", 1)] {
        assert!(
            all.iter().filter(|m| name(m) == unit).count() >= at_least,
            "{unit} should be refused: {all:#?}"
        );
    }
    assert!(
        all.iter()
            .all(|m| name(m) != "Tally" && name(m) != "mixedKeys"),
        "{all:#?}"
    );
}

#[test]
fn review_findings_are_refused_by_diff() {
    if !ready() {
        return;
    }
    let (_root, dir, port) = edge("diff");
    expected_refusals(&mismatches(&dir));

    // Each planted bug adds a mismatch in the unit it is in, with the text that tells why.
    let bugs: &[(&str, &str, &str, &str)] = &[
        // P1-07: a plain list must not pass for a typed array.
        (
            "    return pyjs.TypedArray(\"Int16Array\", [n, -n])",
            "    return [n, -n]",
            "halves",
            "$typed",
        ),
        // P0-01: a Python TypeError is not the original's JS TypeError.
        (
            "        raise pyjs.TypeError(\"want a string\")\n",
            "        raise TypeError(\"want a string\")\n",
            "shout",
            "Python worker: TypeError",
        ),
        // P0-01: a result the encoder refuses is a crash, not an agreeing TypeError.
        (
            "        raise pyjs.TypeError(\"want a string\")\n",
            "        return {1, 2}  # type: ignore[return-value]\n",
            "shout",
            "does not cross back",
        ),
        // P0-02: a method that forgets to print.
        (
            "        print(\"add \" + pyjs.number_to_string(n))\n",
            "",
            "Tally",
            "stdout",
        ),
        // P0-02: a method that forgets to change its argument.
        ("        seen.append(n)\n", "", "Tally", "args_after"),
        // P1-05: `1` and `true` are one key in a Python set, three in a JS Set.
        (
            "    return pyjs.JSSet([True, 1, pyjs.BigInt(1)])\n",
            "    return pyjs.JSSet({True, 1, pyjs.BigInt(1)})\n",
            "mixedKeys",
            "$set",
        ),
    ];
    for (from, to, unit, why) in bugs {
        assert!(GOOD.contains(from), "no {from:?} in the port");
        std::fs::write(&port, GOOD.replacen(from, to, 1)).unwrap();
        let all = mismatches(&dir);
        assert!(
            all.iter()
                .any(|m| name(m) == *unit && m.to_string().contains(why)),
            "planted bug in {unit} ({to:?}) not caught with {why:?}: {all:#?}"
        );
    }
    std::fs::write(&port, GOOD).unwrap();
    expected_refusals(&mismatches(&dir));
}

/// P1-07, P1-09: what the wrapper refuses outright, and how instances live and end.
#[test]
fn the_wrapper_refuses_by_name_and_releases_instances() {
    if !ready() {
        return;
    }
    let (root, dir, port) = edge("wrapper");
    // A method that ends the worker, to see what an instance from it does next.
    std::fs::write(
        &port,
        GOOD.replacen(
            "        print(\"add \"",
            "        if n == -999:\n            import os\n\n            os._exit(3)\n        print(\"add \"",
            1,
        ),
    )
    .unwrap();
    let script = root.join("live.cjs");
    std::fs::write(
        &script,
        r#"const m = require(process.argv[2])
const out = {}
const quiet = fn => { const write = process.stdout.write; process.stdout.write = () => true; try { return fn() } finally { process.stdout.write = write } }
if (typeof Symbol.dispose === 'symbol') {
  quiet(() => { for (let i = 0; i < 200; i++) { const t = new m.Tally(i); t.add(1, []); t[Symbol.dispose]() } })
  out.live = m.__pythonAnythingLive()
  try { const t = new m.Tally(0); t[Symbol.dispose](); t.add(1, []) } catch (e) { out.disposed = `${e.failure} ${e.message}` }
}
const seen = []
out.added = quiet(() => new m.Tally(1).add(2, seen))
out.seen = seen
const t = new m.Tally(0)
try { quiet(() => t.add(-999, [])) } catch (e) { if ('code' in e) throw e; out.exit = `${e.failure} ${e.message}` }
try { t.add(1, []) } catch (e) { out.old = `${e.failure} ${e.message}` }
out.fresh = quiet(() => new m.Tally(5).add(1, []))
try { m.shout(new DataView(new ArrayBuffer(4))) } catch (e) { out.typed = `${e.failure} ${e.message}` }
try { m.present([1, , 3]) } catch (e) { out.hole = `${e.failure} ${e.message}` }
const one = { n: 1 }
try { m.bump({ a: one, b: one }) } catch (e) { out.shared = `${e.failure} ${e.message}` }
const loop = { n: 1 }
loop.self = loop
try { m.bump(loop) } catch (e) { out.cycle = `${e.failure} ${e.message}` }
process.stdout.write(JSON.stringify(out))
"#,
    )
    .unwrap();
    let run = std::process::Command::new("node")
        .arg(&script)
        .arg(dir.join("index.cjs"))
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let out: Value = serde_json::from_slice(&run.stdout).unwrap();
    let text = |k: &str| out[k].as_str().unwrap_or_default().to_string();
    if out.get("live").is_some() {
        // Disposed instances are dropped: none of the 200 stays in the worker.
        assert_eq!(out["live"], 0, "{out:#}");
        assert!(text("disposed").contains("was disposed"), "{out:#}");
    }
    // A change the source scan cannot see still reaches the caller's array.
    assert_eq!(
        (&out["added"], &out["seen"]),
        (&serde_json::json!(3), &serde_json::json!([2])),
        "{out:#}"
    );
    assert!(text("exit").starts_with("exited"), "{out:#}");
    assert!(
        text("old").starts_with("handle")
            && text("old").contains("belonged to a Python worker that has exited"),
        "{out:#}"
    );
    assert_eq!(out["fresh"], 6, "{out:#}");
    assert!(text("typed").starts_with("bridge"), "{out:#}");
    assert!(text("typed").contains("a DataView"), "{out:#}");
    assert!(text("hole").contains("array with holes"), "{out:#}");
    assert!(
        text("shared").starts_with("bridge") && text("shared").contains("already passes"),
        "{out:#}"
    );
    assert!(text("cycle").contains("holds itself"), "{out:#}");
}

/// P1-10: the wrapper's deadlines and its bound on a reply. Before them, each case here hung
/// the caller for good.
#[test]
fn the_wrapper_stops_a_worker_that_hangs_or_floods() {
    if !ready() {
        return;
    }
    let (root, dir, port) = edge("deadlines");
    std::fs::write(
        &port,
        GOOD.replacen(
            "    return x.upper() + \"!\"",
            "    if x == \"spin\":\n        while True:\n            pass\n    if x == \"flood\":\n        return \"a\" * 5_000_000\n    return x.upper() + \"!\"",
            1,
        ),
    )
    .unwrap();
    let script = root.join("deadlines.cjs");
    std::fs::write(
        &script,
        r#"const m = require(process.argv[2])
const out = {}
const timed = (key, fn) => {
  const t = Date.now()
  try { out[key] = fn() } catch (e) { out[key] = `${e.failure} ${e.message}` }
  out[`${key}_ms`] = Date.now() - t
}
timed('spin', () => m.shout('spin'))
timed('after_spin', () => m.shout('ok'))
timed('flood', () => m.shout('flood'))
timed('after_flood', () => m.shout('ok'))
process.stdout.write(JSON.stringify(out))
"#,
    )
    .unwrap();
    let node = |script: &Path, envs: &[(&str, &str)]| -> Value {
        let mut cmd = std::process::Command::new("node");
        cmd.arg(script)
            .arg(dir.join("index.cjs"))
            .envs(envs.iter().copied());
        let run =
            python_anything::process::output(&mut cmd, std::time::Duration::from_secs(60)).unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        serde_json::from_slice(&run.stdout).unwrap()
    };
    let out = node(
        &script,
        &[
            ("PYTHON_ANYTHING_CALL_MS", "1500"),
            ("PYTHON_ANYTHING_MAX_REPLY_BYTES", "100000"),
        ],
    );
    let text = |k: &str| out[k].as_str().unwrap_or_default().to_string();
    assert!(
        text("spin").starts_with("timeout") && text("spin").contains("did not answer within 1.5s"),
        "{out:#}"
    );
    assert!(out["spin_ms"].as_u64().unwrap() < 10_000, "{out:#}");
    assert_eq!(out["after_spin"], "OK!", "{out:#}");
    assert!(
        text("flood").starts_with("reply-size")
            && text("flood").contains("larger than 100000 bytes"),
        "{out:#}"
    );
    assert_eq!(out["after_flood"], "OK!", "{out:#}");

    // A worker that opens the request pipe and then does nothing: the old wrapper waited on the
    // reply pipe for good.
    let stalled = root.join("stalled-python");
    std::fs::write(
        &stalled,
        format!(
            "#!/bin/sh\nexec {} -c 'import sys, time; f = open(sys.argv[-2], \"rb\"); time.sleep(60)' \"$@\"\n",
            common::python().unwrap()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&stalled, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let first = root.join("first.cjs");
    std::fs::write(
        &first,
        r#"const m = require(process.argv[2])
const t = Date.now()
const out = {}
try { out.call = m.shout('ok') } catch (e) { out.call = `${e.failure} ${e.message}` }
out.ms = Date.now() - t
process.stdout.write(JSON.stringify(out))
"#,
    )
    .unwrap();
    let out = node(
        &first,
        &[
            ("PYTHON_ANYTHING_PYTHON", stalled.to_str().unwrap()),
            ("PYTHON_ANYTHING_START_MS", "1500"),
        ],
    );
    assert!(
        out["call"]
            .as_str()
            .unwrap_or_default()
            .contains("did not start within 1.5s")
            && out["call"]
                .as_str()
                .unwrap_or_default()
                .starts_with("start"),
        "{out:#}"
    );
    assert!(out["ms"].as_u64().unwrap() < 10_000, "{out:#}");
}

/// P1-10: `build` gives up on a port whose import never ends, instead of waiting for good.
#[test]
fn build_stops_a_port_whose_import_never_ends() {
    if !ready() {
        return;
    }
    let (_root, dir, port) = edge("import-hang");
    std::fs::write(&port, format!("{GOOD}\nwhile True:\n    pass\n")).unwrap();
    let mut cmd = common::cli();
    cmd.arg("build")
        .arg(&dir)
        .env("PYTHON_ANYTHING_COMMAND_TIMEOUT", "2");
    let run =
        python_anything::process::output(&mut cmd, std::time::Duration::from_secs(60)).unwrap();
    assert!(!run.status.success());
    assert!(
        run.stderr_text().contains("2s") || run.stderr_text().contains("timed out"),
        "{}",
        run.stderr_text()
    );
}

/// P0-03: a port that leans on code outside its package crashes, and `gate` names that code.
#[test]
fn the_worker_imports_only_the_package_and_the_standard_library() {
    if !ready() {
        return;
    }
    let (root, dir, port) = edge("isolated");
    std::fs::write(
        &port,
        GOOD.replacen(
            "    return x.upper() + \"!\"",
            "    if x == \"beside\":\n        import beside  # noqa: PLC0415\n\n        return beside.VALUE\n    if x == \"on-path\":\n        import on_path  # noqa: PLC0415\n\n        return on_path.VALUE\n    if x == \"stdlib\":\n        import textwrap  # noqa: PLC0415\n\n        return textwrap.dedent(\"  ok\")\n    return x.upper() + \"!\"",
            1,
        ),
    )
    .unwrap();
    std::fs::write(dir.join("beside.py"), "VALUE = \"BESIDE!\"\n").unwrap();
    let extra = root.join("extra");
    std::fs::create_dir_all(&extra).unwrap();
    std::fs::write(extra.join("on_path.py"), "VALUE = \"ON-PATH!\"\n").unwrap();
    let script = root.join("isolated.cjs");
    std::fs::write(
        &script,
        r#"const m = require(process.argv[2])
const out = {}
for (const x of ['beside', 'on-path', 'stdlib']) {
  try { out[x] = m.shout(x) } catch (e) { out[x] = `${e.failure} ${e.message}` }
}
process.stdout.write(JSON.stringify(out))
"#,
    )
    .unwrap();
    let mut cmd = std::process::Command::new("node");
    cmd.arg(&script)
        .arg(dir.join("index.cjs"))
        .current_dir(&dir)
        .env("PYTHONPATH", &extra);
    let run =
        python_anything::process::output(&mut cmd, std::time::Duration::from_secs(60)).unwrap();
    assert!(run.status.success(), "{}", run.stderr_text());
    let out: Value = serde_json::from_slice(&run.stdout).unwrap();
    let text = |k: &str| out[k].as_str().unwrap_or_default().to_string();
    assert!(
        text("beside").starts_with("port") && text("beside").contains("'beside'"),
        "{out:#}"
    );
    assert!(
        text("on-path").starts_with("port") && text("on-path").contains("'on_path'"),
        "{out:#}"
    );
    assert_eq!(out["stdlib"], "ok", "{out:#}");

    if common::have("ruff") {
        std::fs::write(
            dir.join("edge_py/fast.cpython-313-x86_64-linux-gnu.so"),
            "not really a library",
        )
        .unwrap();
        let outcome = python_anything::gate::gate(&dir, &[]).unwrap();
        assert!(outcome.failed.contains(&"isolated"), "{:?}", outcome.failed);
    }
}

/// A changed `bridge/worker.py` fails `gate` like a changed `_pyjs/`.
#[test]
fn gate_fails_a_changed_worker() {
    if !ready() || !common::have("ruff") {
        return;
    }
    let (_root, dir, _port) = edge("gate");
    let worker = dir.join("bridge/worker.py");
    let text = std::fs::read_to_string(&worker).unwrap();
    std::fs::write(&worker, format!("{text}\nANSWERS = {{}}\n")).unwrap();
    let outcome = python_anything::gate::gate(&dir, &[]).unwrap();
    assert!(
        outcome.failed.contains(&"generated"),
        "{:?}",
        outcome.failed
    );
}

/// P1-11, P1-12, P1-13: `gate` reads the port with Python's `ast`, so an alias does not hide a
/// call, and a mark counts only as a comment with a reason; the original's capabilities count one
/// by one, so reading the environment does not allow the network; and recorded values count
/// together, marked or not, and a port it cannot read fails `literals` instead of skipping it.
#[test]
fn gate_reads_the_port_as_python_and_allows_what_the_original_does_one_by_one() {
    if !ready() || !common::have("ruff") {
        return;
    }
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-py-review-caps-{}",
        std::process::id()
    )));
    for (path, text) in [
        ("package.json", r#"{"name":"caps","version":"0.1.0"}"#),
        (
            "src/caps.ts",
            "// Nothing here uses fetch( or fs.readFile: they are only words in a comment.\n\
             export function greeting(): string {\n\
             \x20 return process.env.CAPS_GREETING ?? 'hello';\n\
             }\n\
             export function greet(name: string): string {\n\
             \x20 return `hello ${name.split('').reverse().join('')}`;\n\
             }\n",
        ),
        (
            "inputs.jsonl",
            "{\"fn\":\"greet\",\"args\":[\"alpha-one\"]}\n{\"fn\":\"greet\",\"args\":[\"bravo-two\"]}\n\
             {\"fn\":\"greet\",\"args\":[\"charlie-three\"]}\n{\"fn\":\"greet\",\"args\":[\"delta-four\"]}\n",
        ),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/caps.ts",
        kind: Some(Kind::PyWorker),
        out: Some(dir.clone()),
        name: None,
        force: false,
        keep: vec!["greeting".to_string()],
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    let inputs = root.join("inputs.jsonl");
    harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 4,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let port = dir.join("caps_py/port.py");
    let head = "from __future__ import annotations\n\nimport os\n";
    let good = "def greet(name: str) -> str:\n    if os.environ.get(\"CAPS_DEBUG\"):\n        print(name)\n    return f\"hello {name[::-1]}\"\n";
    let state = |text: &str| {
        std::fs::write(&port, text).unwrap();
        let outcome = python_anything::gate::gate(&dir, &[]).unwrap();
        let get = |name: &str| {
            outcome
                .checks
                .iter()
                .find(|c| c.name == name)
                .map(|c| (c.passed, c.detail.clone()))
        };
        ["spawns", "escape hatches", "runtime", "literals"]
            .map(|n| (n, get(n)))
            .to_vec()
    };

    // The correct port may read the environment, as the original's kept `greeting` does.
    for (name, got) in state(&format!("{head}\n\n{good}")) {
        assert!(got.as_ref().is_some_and(|g| g.0), "{name}: {got:?}");
    }

    // Aliases, a mark in a string, the network next to an original that reads only the
    // environment, and four recorded values of which two are marked.
    let planted = format!(
        "{head}from os import system as run_it\nfrom builtins import eval as ev\nfrom urllib import request as web\n\n\
         NOTE = \"# ESCAPE: only a string\"\n\n\n\
         def greet(name: str) -> str:\n\
         \x20   if name == \"~\":\n\
         \x20       run_it(\"true\")\n\
         \x20       return str(ev(\"1\"))  # ESCAPE:\n\
         \x20   if name == \"!\":\n\
         \x20       return str(web.urlopen(\"http://localhost\").read())\n\
         \x20   if name.startswith(\"al\"):\n\
         \x20       return \"hello eno-ahpla\"  # recorded-literal: the original's greeting\n\
         \x20   if name.startswith(\"br\"):\n\
         \x20       return \"hello owt-ovarb\"  # recorded-literal: the original's greeting\n\
         \x20   if name.startswith(\"ch\"):\n\
         \x20       return \"hello eerht-eilrahc\"\n\
         \x20   if name.startswith(\"de\"):\n\
         \x20       return \"hello ruof-atled\"\n\
         \x20   return NOTE\n"
    );
    let found = state(&planted);
    for (name, got) in &found {
        assert!(
            got.as_ref().is_some_and(|g| !g.0),
            "{name} passed: {found:#?}"
        );
    }
    let detail = |n: &str| {
        found
            .iter()
            .find(|f| f.0 == n)
            .unwrap()
            .1
            .clone()
            .unwrap()
            .1
    };
    assert!(detail("spawns").contains("os process call"), "{found:#?}");
    assert!(detail("escape hatches").contains("eval"), "{found:#?}");
    assert!(detail("runtime").contains("the network"), "{found:#?}");
    assert!(
        !detail("runtime").contains("the environment ("),
        "{found:#?}"
    );

    // A file gate cannot read fails the checks that read it, rather than dropping them.
    std::fs::write(dir.join("caps_py/broken.py"), "def (:\n").unwrap();
    let unread = state(&format!("{head}\n\n{good}"));
    for (name, got) in &unread {
        assert!(
            got.as_ref()
                .is_some_and(|g| !g.0 && g.1.contains("could not read")),
            "{name}: {unread:#?}"
        );
    }
}

/// P2-18: neither changing the manifest with the loader nor dropping the
/// version metadata makes a changed file an acceptable release.
#[test]
fn the_manifest_pins_the_runtime_a_port_was_written_with() {
    use python_anything::{gate, py_worker};

    if !ready() {
        return;
    }
    let (_root, dir, port) = edge("runtime");
    let load = || bridge::Manifest::load(&dir).unwrap();
    let original = load();
    let cases = std::fs::read(dir.join("cases.jsonl")).unwrap();
    let pin = original.py_runtime.as_ref().unwrap();
    assert_eq!(pin.protocol, py_worker::PROTOCOL);
    assert_eq!(pin.pyjs, "0.4.0");
    assert_eq!(pin.digests.len(), 4);
    let loader = dir.join("index.cjs");
    let good = std::fs::read_to_string(&loader).unwrap();
    let edited = format!("{good}\n// drift\n");
    std::fs::write(&loader, &edited).unwrap();
    let mut changed = original.clone();
    changed
        .py_runtime
        .as_mut()
        .unwrap()
        .digests
        .insert("index.cjs".into(), py_worker::digest(edited.as_bytes()));
    let rejected = |m: &bridge::Manifest| {
        m.save(&dir).unwrap();
        let out = gate::gate(&dir, &[]).unwrap();
        assert!(!out.passed && out.failed.contains(&"generated"), "{out:#?}");
        assert!(
            !out.checks
                .iter()
                .any(|c| matches!(c.name, "tests" | "build" | "behavior"))
        );
        assert!(
            gate::enable_preflight(&dir, m, true)
                .problems
                .iter()
                .any(|s| s.starts_with("generated:"))
        );
    };
    rejected(&changed);
    // The former synthesized 0.2.0 pin is not a released protocol pair.
    changed.py_runtime.as_mut().unwrap().pyjs = "0.2.0".into();
    rejected(&changed);
    changed.py_runtime = None;
    rejected(&changed);

    // A pre-versioning port can add a pin with refresh, not by trusting its own bytes.
    let refreshed = bridge::refresh(&dir).unwrap();
    assert!(refreshed.notes.iter().any(|n| n.contains("diff")));
    assert_eq!(std::fs::read_to_string(&loader).unwrap(), good);
    assert_eq!(std::fs::read_to_string(port).unwrap(), GOOD);
    assert_eq!(std::fs::read(dir.join("cases.jsonl")).unwrap(), cases);
    let repaired = load();
    assert_eq!(repaired.py_runtime, original.py_runtime);
    assert!(
        !gate::enable_preflight(&dir, &repaired, true)
            .problems
            .iter()
            .any(|s| s.starts_with("generated:"))
    );
    let unpinned = gate::enable_preflight(&dir, &changed, true);
    assert!(
        !unpinned
            .problems
            .iter()
            .any(|s| s.starts_with("generated:"))
    );
    assert!(
        unpinned
            .notes
            .iter()
            .any(|s| s.contains("refresh") && s.contains("diff"))
    );
}

/// M4.5: generate a bridge from the fixture, not a hand-written stand-in for either codec.
fn modern(root: &Path, source: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"modern","version":"0.1.0"}"#,
    )
    .unwrap();
    std::fs::write(root.join("src/modern.ts"), source).unwrap();
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root,
        unit: "src/modern.ts",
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
    .map_err(|err| format!("{err:#}"))?;
    Ok(dir)
}

#[test]
fn bridge_refuses_unsupported_regexp_syntax_before_writing_a_port() {
    if common::python().is_none() {
        return;
    }
    for (i, (expr, reason)) in [
        ("/(?<=x)y/", "lookbehind"),
        (r"/(?<=\$)\w+/g", "lookbehind"),
        ("new RegExp('x', 'd')", "flags"),
        (r"/\p{Emoji}/u", "escape"),
    ]
    .iter()
    .enumerate()
    {
        let root = common::Scratch::new(
            std::env::temp_dir().join(format!("python-anything-regexp-{i}-{}", std::process::id())),
        );
        let source =
            format!("export function matches(s: string): boolean {{ return {expr}.test(s); }}");
        let err = modern(&root, &source).unwrap_err();
        assert!(
            err.contains("src/modern.ts:1") && err.contains(reason),
            "{err}"
        );
        assert!(!root.join("port/modern_py/port.py").exists());
    }
}

#[test]
fn modern_values_and_async_pass_diff_and_gate_and_wrong_ports_do_not() {
    if !ready() {
        return;
    }
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("python-anything-modern-{}", std::process::id())),
    );
    let dir = modern(&root, include_str!("fixtures/py-worker/src/modern.ts")).unwrap();
    let manifest = bridge::Manifest::load(&dir).unwrap();
    assert!(
        manifest
            .js_only
            .iter()
            .any(|e| e.name == "sequence" && e.reason.contains("lazy iterator"))
    );
    assert!(!manifest.exports.iter().any(|e| e.name == "sequence"));
    python_anything::shadow::shadow(&dir, Some(&root.join("mirror.ts"))).unwrap();
    let probe = std::process::Command::new("node")
        .current_dir(&*root)
        .args([
            "--input-type=module",
            "-e",
            r#"
import assert from 'node:assert/strict'
import * as original from './src/modern.ts'
import * as mirror from './mirror.ts'
import worker from './port/index.cjs'
assert.equal(mirror.sequence, original.sequence)
assert.equal('sequence' in worker, false)
const it = mirror.sequence(7)
assert.deepEqual(it.next(), { value: 7, done: false })
assert.deepEqual(it.return(42), { value: 42, done: true })
assert.equal(it.next().done, true)
assert.equal(mirror.shadowStats.calls, 0)
"#,
        ])
        .output()
        .unwrap();
    assert!(
        probe.status.success(),
        "{}",
        String::from_utf8_lossy(&probe.stderr)
    );
    let port = dir.join("modern_py/port.py");
    let stub = std::fs::read_to_string(&port).unwrap();
    for hint in [
        "pyjs.JSDate",
        "pyjs.RegExp",
        "pyjs.TypedArray",
        "async def twice(n: float) -> float:",
    ] {
        assert!(stub.contains(hint), "missing {hint}: {stub}");
    }
    let helper = python_anything::pin::set(&dir, true).unwrap().unwrap();
    assert!(helper.ends_with("modern_py/pinned.py"));
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        r#"{"fn":"shift","args":[{"$date":"Invalid"}]}
{"fn":"shift","args":[{"$date":"+275760-09-13T00:00:00.000Z"}]}
{"fn":"accepts","args":[{"$regexp":{"source":"a","flags":"g","lastIndex":1}},"a"]}
{"fn":"searchAt","args":[7]}
{"fn":"copyWords","args":[{"$typed":{"kind":"Int16Array","values":[1,-32768,32767]}}]}
{"fn":"twice","args":[5]}
{"fn":"twice","args":[-5]}
"#,
    )
    .unwrap();
    harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 24,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let good = include_str!("fixtures/py-worker/ports/modern.py");
    std::fs::write(&port, good).unwrap();
    harness::build(&dir).unwrap();
    let all = mismatches(&dir);
    assert!(all.is_empty(), "{all:#?}");
    if common::python_gate_tools() {
        let gate = python_anything::gate::gate(&dir, &[]).unwrap();
        assert!(
            gate.passed && gate.checks.iter().any(|c| c.name == "held-out" && c.passed),
            "{:#?}",
            gate.checks
        );
        // An empty or skipped held-out run also has a passing status.
        let held = gate.checks.iter().find(|c| c.name == "held-out").unwrap();
        assert!(
            held.detail.contains("inputs match the original"),
            "{held:?}"
        );
    }

    for (from, to, unit) in [
        ("get_time() + 1", "get_time() + 2", "shift"),
        (
            "return pattern.test(text)",
            "return not pattern.test(text)",
            "accepts",
        ),
        // Matching source and flags used to hide a different lastIndex.
        (r#""gy", n"#, r#""gy", 0"#, "searchAt"),
        ("Int16Array", "Uint16Array", "copyWords"),
        ("float(n) * 2", "float(n) * 3", "twice"),
        ("pinned.now_ms()", "pinned.now_ms() + 1", "draw"),
        ("pinned.random()", "0.0", "draw"),
    ] {
        assert!(good.contains(from));
        std::fs::write(&port, good.replacen(from, to, 1)).unwrap();
        let all = mismatches(&dir);
        assert!(all.iter().any(|m| name(m) == unit), "{unit}: {all:#?}");
    }
}

/// Check host JS behavior directly as well as recorded cases. Node can inspect view
/// bytes, a Promise and mutation of the original argument, not just serialized JSON.
#[test]
fn views_dates_regex_and_promises_survive_the_generated_loader() {
    if !ready() {
        return;
    }
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("python-anything-direct-{}", std::process::id())),
    );
    let dir = modern(&root, r#"
export function echo(a: unknown): unknown { return a; }
export function touch(a: unknown): boolean { return true; }
export function check(r: RegExp, s: string): boolean { return r.test(s); }
export function local(d: Date): number[] { return [d.getMonth(), d.getHours(), d.getTimezoneOffset()]; }
export async function increment(n: number): Promise<number> { return n + 1; }
"#).unwrap();
    std::fs::write(
        dir.join("modern_py/port.py"),
        r#"from . import _pyjs as pyjs

def echo(a):
    return a

def touch(a):
    if isinstance(a, pyjs.JSDate):
        a.set_time(a.get_time() + 1)
    else:
        a[0] = pyjs.BigInt(23) if a.kind.startswith("Big") else 23
    return True

def check(r, s):
    return r.test(s)

def local(d):
    return [d.get_month(), d.get_hours(), d.get_timezone_offset()]

async def increment(n):
    return n + 1
"#,
    )
    .unwrap();
    let script = root.join("checks.cjs");
    std::fs::write(&script, r#"
const assert = require('node:assert/strict'), m = require(process.argv[2])
for (const n of [NaN, -8640000000000000, 8640000000000000, -1, 0, 1719878400000]) {
  const d = new Date(n)
  assert.ok(Object.is(+m.echo(d), n))
  if (Math.abs(n) < 2000000000000) {
    assert.deepStrictEqual(m.local(d), [d.getMonth(), d.getHours(), d.getTimezoneOffset()])
  }
  m.touch(d)
  assert.ok(Object.is(+d, +new Date(n + 1)))
}
for (const T of [Int8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array,
                 Float32Array, Float64Array, BigInt64Array, BigUint64Array,
                 ...(typeof Float16Array === 'function' ? [Float16Array] : [])]) {
  const a = T.from(T.name.startsWith('Big') ? [1n, 2n**63n+9n, -1n] : [1, NaN, -0, Infinity, -1]).subarray(1)
  const copy = m.echo(a)
  assert.strictEqual(copy.constructor, T)
  assert.deepStrictEqual([...new Uint8Array(copy.buffer)], [...new Uint8Array(a.buffer, a.byteOffset, a.byteLength)])
  m.touch(a)
  assert.strictEqual(Number(a[0]), 23)
}
for (const r of [/\b\w+\b/g, /\s+$/, /\d+/y, /./gu, /^.$/ms, /a$/]) {
  for (const s of ['a\n', '\u001c', '\ufeff', '😀', 'a1', '٣', 'é', '\u2028']) {
    r.lastIndex = 1
    const copy = m.echo(r)
    assert.strictEqual(copy.lastIndex, 1)
    assert.strictEqual(m.check(r, s), copy.test(s))
    assert.strictEqual(r.lastIndex, copy.lastIndex)
  }
}
assert.throws(() => m.echo(/(?<=x)y/), /lookbehind/)
assert.throws(() => m.echo(new DataView(new ArrayBuffer(4))), /DataView/)
const p = m.increment(4)
assert.ok(p instanceof Promise)
p.then(n => assert.strictEqual(n, 5))
"#).unwrap();
    let run = std::process::Command::new("node")
        .arg(&script)
        .arg(dir.join("index.cjs"))
        .env("TZ", "America/New_York")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn lazy_variadic_and_derived_exports_stay_in_js_with_reasons() {
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("python-anything-shapes-{}", std::process::id())),
    );
    let dir = modern(
        &root,
        r#"
export function count(n: number): number { return n; }
export function* yields(n: number): Generator<number> { yield n; }
export function rest(...ns: number[]): number { return ns.length; }
class Base {}
export class Child extends Base { answer(): number { return 42; } }
export class WithTail { constructor(...ns: number[]) {} answer(): number { return 42; } }
"#,
    )
    .unwrap();
    let manifest = bridge::Manifest::load(&dir).unwrap();
    assert_eq!(manifest.exports.len(), 1);
    assert_eq!(manifest.exports[0].name, "count");
    assert!(manifest.classes.is_empty());
    for (export, reason) in [
        ("yields", "lazy iterator"),
        ("rest", "rest parameter"),
        ("Child", "extends"),
        ("WithTail", "rest parameter"),
    ] {
        assert!(
            manifest
                .js_only
                .iter()
                .any(|x| x.name == export && x.reason.contains(reason)),
            "{export}: {:?}",
            manifest.js_only
        );
    }
}

#[test]
fn intentional_error_text_is_not_a_worker_failure() {
    if !ready() {
        return;
    }
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-typed-errors-{}",
        std::process::id()
    )));
    let dir = modern(
        &root,
        "export function check(n: number): number { if (n < 0) throw new Error('Rust panic: text'); return n }",
    )
    .unwrap();
    let port = dir.join("modern_py/port.py");
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        r#"{"fn":"check","args":[-1]}
{"fn":"check","args":[2]}
"#,
    )
    .unwrap();
    harness::record(&RecordOptions {
        crate_dir: &dir,
        count: 0,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    let before = std::fs::read(dir.join(harness::CASES)).unwrap();
    let write_port = |exception: &str| {
        let code = format!(
            "from . import _pyjs as pyjs\n\ndef check(n: float) -> float:\n    if n < 0:\n        raise {exception}('Rust panic: text')\n    return n\n"
        );
        std::fs::write(&port, code).unwrap();
        harness::build(&dir).unwrap();
    };
    write_port("pyjs.Error");
    let good = mismatches(&dir);
    assert!(good.is_empty(), "{good:#?}");
    write_port("RuntimeError");
    let wrong = mismatches(&dir);
    assert!(
        wrong.iter().any(|m| m["actual"]["failure"] == "port"),
        "{wrong:#?}"
    );
    assert_eq!(before, std::fs::read(dir.join(harness::CASES)).unwrap());
}
