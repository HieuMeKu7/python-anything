//! Exercise the real TS/JS loader on Windows and POSIX. No shell, mocked worker, or FIFO.
//! The Windows CI lane runs this target explicitly and requires all four tests.
#[path = "windows_worker/budget.rs"]
mod budget;
mod common;

use python_anything::bridge::{Kind, Manifest};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn ready() -> bool {
    let have = common::have("node") && common::python_gate_tools();
    assert!(
        !cfg!(windows) || have,
        "the Windows worker suite requires Node, Python, Ruff, pytest and mypy"
    );
    have
}

fn run(cmd: &mut Command, code: i32) -> String {
    let out = python_anything::process::output(cmd, Duration::from_secs(90)).unwrap();
    assert_eq!(
        out.status.code(),
        Some(code),
        "{cmd:?}\n{}\n{}",
        out.stderr_text(),
        String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn cli(root: &Path, args: &[&str]) {
    run(common::cli().current_dir(root).args(args), 0);
}

fn report(root: &Path, args: &[&str], code: i32, python: Option<&Path>) -> Value {
    let mut cmd = common::cli();
    if let Some(exe) = python {
        cmd.env("PYTHON_ANYTHING_PYTHON", exe);
    }
    let text = run(cmd.current_dir(root).args(args).arg("--json"), code);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn project(tag: &str, source: &str) -> common::Scratch {
    // Also catch shell quoting, Unicode and file:// URL mistakes on Windows.
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("pa Đêm {tag}-{}", std::process::id())),
    );
    fs::write(
        root.join("package.json"),
        r#"{"name":"demo","type":"module"}"#,
    )
    .unwrap();
    fs::write(root.join("probe.ts"), source).unwrap();
    cli(
        &root,
        &[
            "bridge",
            ".",
            "probe.ts",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    );
    let port = root.join("port");
    let m = Manifest::load(&port).unwrap();
    assert_eq!(m.kind, Kind::PyWorker);
    let pin = m.py_runtime.unwrap();
    assert_eq!(pin.protocol, 5);
    assert_eq!(pin.pyjs, "0.4.0");
    assert_eq!(pin.digests.len(), 4);
    assert!(port.join("index.cjs").is_file());
    assert!(port.join("bridge/worker.py").is_file());
    assert!(!port.join("Cargo.toml").exists());
    root
}

#[test]
fn cli_gates_a_real_port_and_flags_wrong_benchmark_rows() {
    if !ready() {
        return;
    }
    const TS: &str = "export function sum(n: number, m: number): number { return n + m }\n";
    let root = project("cli", TS);
    fs::write(
        root.join("inputs.jsonl"),
        "{\"fn\":\"sum\",\"args\":[7,2]}\n",
    )
    .unwrap();
    cli(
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
    let proof = root.join("port/cases.jsonl");
    let meta = root.join("port/recorded-from.json");
    let cases = fs::read_to_string(&proof).unwrap();
    let provenance = fs::read(&meta).unwrap();
    let total = cases.lines().count();
    assert!(total > 1);
    assert!(cases.lines().any(|s| {
        let row: Value = serde_json::from_str(s).unwrap();
        row["args"] == json!([7, 2]) && row["ok"] == 9
    }));

    // Baseline only: the target is still an unimplemented stub.
    let baseline = report(
        &root,
        &["bench", "port", "--baseline", "--min-ms", "1"],
        0,
        Some(Path::new("missing/python.exe")),
    );
    assert_eq!(baseline[0]["cases"], total);
    assert!(baseline[0]["original_ns"].as_f64().unwrap() > 0.);
    assert!(baseline[0].get("rust_ns").is_none());

    let port = root.join("port/probe_py/port.py");
    fs::write(
        &port,
        "def sum(n: float, m: float) -> float:\n    return n + m\n",
    )
    .unwrap();
    // The CLI resolves this against the caller, not the empty driver cwd
    // or the worker stage. Use native path separators, including on Windows.
    let venv = Path::new("Chọn Python");
    run(
        Command::new(common::python().unwrap())
            .current_dir(&root)
            .args(["-I", "-m", "venv", "--without-pip"])
            .arg(venv),
        0,
    );
    let selected = if cfg!(windows) {
        venv.join("Scripts").join("python.exe")
    } else {
        venv.join("bin").join("python")
    };
    run(
        common::cli()
            .current_dir(&root)
            .env("PYTHON_ANYTHING_PYTHON", &selected)
            .args(["build", "port"]),
        0,
    );
    let diff = report(&root, &["diff", "port"], 0, Some(&selected));
    assert_eq!(diff["passed"], total, "{diff:#}");
    assert_eq!(diff["failed"], 0);
    // The original interpreter has the required gate tools, unlike the empty venv.
    let gate = report(&root, &["gate", "port", "--held-out-seed", "7"], 0, None);
    assert_eq!(gate["passed"], true, "{gate:#}");
    assert_eq!(gate["behavior"], json!({"matched":total, "total":total}));
    for field in ["dropped", "unchecked_messages", "known_diffs"] {
        assert_eq!(gate["comparison"][field], 0, "{gate:#}");
    }
    let checks = gate["checks"].as_array().unwrap();
    for name in [
        "recording",
        "generated",
        "types",
        "tests",
        "isolated",
        "coverage",
        "held-out",
    ] {
        assert!(
            checks
                .iter()
                .any(|c| c["name"] == name && c["passed"] == true),
            "{gate:#}"
        );
    }
    let held = checks.iter().find(|c| c["name"] == "held-out").unwrap();
    assert!(
        regex::Regex::new(
            r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original"
        )
        .unwrap()
        .is_match(held["detail"].as_str().unwrap()),
        "{held:#}"
    );

    budget::check(&root, &selected, total);

    // Legacy JSON names are public, even for a Python worker. No speed threshold.
    let bench = || {
        report(
            &root,
            &["bench", "port", "--min-ms", "1"],
            0,
            Some(&selected),
        )
    };
    let good = bench();
    assert_eq!(good[0]["fn"], "sum");
    assert_eq!(good[0]["cases"], total);
    assert!(good[0]["rust_ns"].as_f64().unwrap() > 0.);
    assert_ne!(good[0]["failing"], true);
    cli(&root, &["enable", "port"]);
    assert_ne!(fs::read_to_string(root.join("probe.ts")).unwrap(), TS);
    cli(&root, &["disable", "port"]);
    assert_eq!(fs::read_to_string(root.join("probe.ts")).unwrap(), TS);

    fs::write(
        &port,
        "def sum(n: float, m: float) -> float:\n    return n - m\n",
    )
    .unwrap();
    cli(&root, &["build", "port"]);
    let wrong = report(&root, &["diff", "port"], 1, None);
    assert!(wrong["failed"].as_u64().unwrap() > 0, "{wrong:#}");
    assert!(
        wrong["mismatches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["fn"] == "sum"
                && m["expected"]["ok"].is_number()
                && m["actual"]["ok"].is_number()
                && m["expected"]["ok"] != m["actual"]["ok"]),
        "{wrong:#}"
    );
    assert_eq!(bench()[0]["failing"], true);
    budget::wrong(&root, total);

    // The Rust watchdog stops Node without letting its exit hook run.
    // Capture the live stage from inside Python before it blocks.
    let marker = root.join("watchdog-stage");
    fs::write(
        &port,
        r#"import os, time

def sum(n: float, m: float) -> float:
    with open(os.environ["PA_TEST_STAGE"], "w", encoding="utf-8") as f:
        f.write(os.getcwd())
    time.sleep(60)
    return n + m
"#,
    )
    .unwrap();
    let stopped = python_anything::process::output(
        common::cli()
            .current_dir(&root)
            .env("PA_TEST_STAGE", &marker)
            .env("PYTHON_ANYTHING_CASE_TIMEOUT", "3")
            .env("PYTHON_ANYTHING_CALL_MS", "60000")
            .args(["diff", "port"]),
        Duration::from_secs(30),
    )
    .unwrap();
    let error = stopped.stderr_text();
    assert_eq!(stopped.status.code(), Some(2), "{error}");
    assert!(error.contains("and diff was stopped"), "{error}");
    let stage = fs::read_to_string(marker).unwrap();
    let stage = Path::new(&stage);
    assert!(
        stage
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("py-port-")
    );
    assert!(!stage.try_exists().unwrap(), "leaked stage: {stage:?}");
    assert_eq!(fs::read_to_string(proof).unwrap(), cases);
    assert_eq!(fs::read(meta).unwrap(), provenance);
}

fn probe(tag: &str) -> common::Scratch {
    let root = project(tag, include_str!("fixtures/lib/ts-stdio/probe.ts"));
    fs::write(
        root.join("port/probe_py/port.py"),
        include_str!("fixtures/lib/ts-stdio/probe.py"),
    )
    .unwrap();
    root
}

/// Launch real executables by absolute path, then take every external helper off PATH.
/// Give this process its own temporary directory so leaked stages are observable.
fn node(root: &Path, script: &str, settings: &[(&str, &str)], expected: &str) {
    let exe = run(Command::new("node").args(["-p", "process.execPath"]), 0);
    let py = run(
        Command::new(common::python().unwrap()).args([
            "-I",
            "-S",
            "-c",
            "import sys; sys.stdout.buffer.write(sys.executable.encode('utf-8'))",
        ]),
        0,
    );
    let empty = root.join("empty");
    let tmp = root.join("runs");
    fs::create_dir_all(&empty).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    fs::write(root.join("check.cjs"), script).unwrap();
    let mut cmd = Command::new(exe.trim());
    for key in std::env::vars_os().map(|(k, _)| k) {
        if key.to_string_lossy().starts_with("PYTHON_ANYTHING_") {
            cmd.env_remove(key);
        }
    }
    cmd.current_dir(root)
        .args(["--no-warnings", "check.cjs"])
        .env("PATH", empty)
        .env_remove("NODE_PATH")
        .env_remove("NODE_OPTIONS")
        .env("PYTHON_ANYTHING_PYTHON", py.trim())
        .env("TMPDIR", &tmp)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .envs(settings.iter().copied());
    assert_eq!(run(&mut cmd, 0).trim(), expected);
    let stages = || {
        fs::read_dir(&tmp)
            .unwrap()
            .map(|p| p.unwrap().file_name())
            .filter(|s| s.to_string_lossy().starts_with("py-port-"))
            .collect::<Vec<_>>()
    };
    for _ in 0..100 {
        if stages().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(stages().is_empty(), "worker leaked stages: {:?}", stages());
}

#[test]
fn sync_async_unicode_and_instance_identity_use_an_isolated_worker() {
    if !ready() {
        return;
    }
    let root = probe("identity");
    node(
        &root,
        include_str!("fixtures/lib/ts-stdio/identity.cjs"),
        &[],
        "identity passed",
    );
    // Do not give the event loop a turn to clean up. Record the exact live
    // stage synchronously before exit, then verify it from the parent too.
    node(
        &root,
        r#"
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const mod = require('./port/index.cjs')
const [pid, stage] = JSON.parse(mod.echo('identity'))
assert.ok(Number.isSafeInteger(pid) && pid > 0 && pid !== process.pid)
assert.equal(fs.realpathSync(path.dirname(stage)), fs.realpathSync('./runs'))
assert.ok(fs.existsSync(path.join(stage, 'bridge', 'worker.py')))
fs.writeFileSync('active-stage', stage)
assert.equal(mod.echo('ok'), 'ok')
process.exit(0)
"#,
        &[],
        "",
    );
    let stage = fs::read_to_string(root.join("active-stage")).unwrap();
    assert!(
        !Path::new(&stage).try_exists().unwrap(),
        "leaked stage: {stage}"
    );
}

#[test]
fn deadlines_zero_exit_and_reply_limits_retire_the_worker() {
    if !ready() {
        return;
    }
    let root = probe("restart");
    node(
        &root,
        include_str!("fixtures/lib/ts-stdio/restart.cjs"),
        &[
            ("PYTHON_ANYTHING_CALL_MS", "2000"),
            ("PYTHON_ANYTHING_MAX_REPLY_BYTES", "100000"),
        ],
        "restart passed",
    );
    // A missing executable must report a startup failure without a fallback.
    // Run before replacing the disposable worker below, so its code is valid.
    let missing = root.join("empty/missing python.exe");
    assert!(!missing.try_exists().unwrap());
    node(
        &root,
        r#"
const assert = require('node:assert/strict')
const mod = require('./port/index.cjs')
assert.throws(() => mod.echo('ok'), e => e.failure === 'start' && /ENOENT/.test(e.message))
console.log('missing passed')
"#,
        &[("PYTHON_ANYTHING_PYTHON", missing.to_str().unwrap())],
        "missing passed",
    );
    fs::write(
        root.join("port/bridge/worker.py"),
        "import time\ntime.sleep(30)\n",
    )
    .unwrap();
    node(
        &root,
        r#"
const assert = require('node:assert/strict')
const mod = require('./port/index.cjs')
assert.throws(() => mod.echo('ok'), { failure: 'start', message: /did not start within 1\.5s/ })
console.log('start passed')
"#,
        &[("PYTHON_ANYTHING_START_MS", "1500")],
        "start passed",
    );
}

#[test]
fn shadow_leaves_a_lazy_sibling_in_javascript_and_observes_the_python_answer() {
    if !ready() {
        return;
    }
    let source = "export function twice(n: number): number { return n * 2 }\n\
        export function* steps(n: number): Generator<number> { yield n; yield n + 1 }\n";
    let root = project("mirror", source);
    let m = Manifest::load(&root.join("port")).unwrap();
    assert!(
        m.js_only
            .iter()
            .any(|e| e.name == "steps" && e.reason.contains("lazy iterator"))
    );
    fs::write(
        root.join("port/probe_py/port.py"),
        "def twice(n: float) -> float:\n    return n * 3\n",
    )
    .unwrap();
    cli(&root, &["shadow", "port", "--out", "mirror.ts"]);
    node(
        &root,
        r#"
const assert = require('node:assert/strict')
async function main () {
  const shadow = await import('./mirror.ts')
  const original = await import('./probe.ts')
  assert.equal(shadow.steps, original.steps)
  assert.deepEqual([...shadow.steps(3)], [3, 4])
  assert.equal(shadow.shadowStats.calls, 0)
  const changes = []
  shadow.onMismatch(m => changes.push(m))
  assert.equal(shadow.twice(7), 14)
  assert.equal(changes.length, 1)
  assert.equal(changes[0].actual.ok, 21)
  console.log('shadow passed')
}
main().catch(e => { console.error(e); process.exitCode = 1 })
"#,
        &[("PYTHON_ANYTHING_MODE", "shadow")],
        "shadow passed",
    );
    assert_eq!(fs::read_to_string(root.join("probe.ts")).unwrap(), source);
}
