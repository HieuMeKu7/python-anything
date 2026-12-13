//! Python-worker rollout through public commands on a temporary application. The app's two
//! servers deliberately use the same entry point; only the shadow's build must see the port.
mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn ready() -> bool {
    common::have("node") && common::python().is_some() && common::have("mkfifo")
}

fn ok(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn cli(root: &Path, args: &[&str]) -> Output {
    common::cli().current_dir(root).args(args).output().unwrap()
}

fn project(tag: &str, source: &str, port: &str) -> common::Scratch {
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("python-anything-m5-{tag}-{}", std::process::id())),
    );
    fs::write(
        root.join("package.json"),
        r#"{"name":"demo","type":"module"}"#,
    )
    .unwrap();
    fs::write(root.join("demo.ts"), source).unwrap();
    ok(cli(
        &root,
        &[
            "bridge",
            ".",
            "demo.ts",
            "--kind",
            "py-worker",
            "--out",
            "port",
        ],
    ));
    fs::write(root.join("port/demo_py/port.py"), port).unwrap();
    root
}

fn node(root: &Path, script: &str) -> Command {
    let mut cmd = Command::new("node");
    cmd.current_dir(root)
        .args(["--no-warnings", "--input-type=module", "-e", script])
        .env_remove("PYTHON_ANYTHING_MODE")
        .env_remove("PYTHON_ANYTHING_UNIT_DEMO_PY")
        .env_remove("PYTHON_ANYTHING_SHADOW_JOURNAL");
    cmd
}

const TS: &str = "export function twice(n: number): number { return n * 2 }";
const GOOD: &str = "def twice(n: float) -> float:\n    return n * 2\n";
const BAD: &str = "def twice(n: float) -> float:\n    return n * 3\n";
const CALL: &str = "import {twice} from './demo.ts'; console.log(twice(5))";

#[test]
fn shadow_isolates_unexpected_writes_and_reports_failures_without_changing_the_answer() {
    if !ready() {
        return;
    }
    let root = project(
        "mirror",
        r#"
export function count(xs: number[]): number { return xs.length }
export function fail(): number { throw new Error('original') }
export function slow(): number { return 12 }
export function skip(): number { return 0 }
export function echo(xs: number[]): number[] { return xs }
export class Counter {
  constructor(seed: number[]) { const x = seed; x.push(1) }
  add(xs: number[]): number { return xs.length }
}
"#,
        r#"
def count(xs):
    n = len(xs)
    xs.append(9)
    print("wrong")
    return n

def fail():
    raise ValueError("port")

def slow():
    import time
    time.sleep(3)
    return 12

def skip():
    return 1

def echo(xs):
    return xs

class Counter:
    def __init__(self, seed):
        seed.append(1)

    def add(self, xs):
        n = len(xs)
        xs.append(9)
        print("wrong")
        return n
"#,
    );
    ok(cli(
        &root,
        &[
            "shadow",
            "port",
            "--out",
            "mirror.ts",
            "--side-effects",
            "skip",
        ],
    ));
    let script = r#"
import assert from 'node:assert/strict'
import * as s from './mirror.ts'
const changes = []
s.onMismatch(m => { changes.push(m); throw new Error('reporting error') })
const xs = [1]
assert.equal(s.count(xs), 1)
assert.deepEqual(xs, [1])
assert.equal(s.skip(), 0)
assert.equal(s.echo(xs), xs)
assert.throws(() => s.fail(), /original/)
const c = new s.Counter(xs)
assert.deepEqual(xs, [1, 1])
assert.equal(c.add(xs), 2)
assert.deepEqual(xs, [1, 1])
assert.equal(s.slow(), 12)
assert.equal(s.count(xs), 2) // the deadline killed the last worker; a fresh one answers
assert.deepEqual(xs, [1, 1])
assert.deepEqual(changes.map(m => m.fn), ['count','echo','fail','Counter.add','slow','count'])
assert.equal(changes[2].actual.failure, 'port')
assert.equal(changes[4].actual.failure, 'timeout')
console.log(s.shadowStats.mismatches)
"#;
    let mut cmd = node(&root, script);
    cmd.env("PYTHON_ANYTHING_CALL_MS", "500").env(
        "PYTHON_ANYTHING_SHADOW_JOURNAL",
        root.join("mismatch.jsonl"),
    );
    assert_eq!(ok(cmd.output().unwrap()).trim(), "6");
    let entries: Vec<serde_json::Value> = fs::read_to_string(root.join("mismatch.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(entries.len(), 5); // method calls need full scenarios, not journal rows
    assert_eq!(entries[0]["args"], serde_json::json!([[1]]));
    assert_eq!(entries[0]["actual"]["stdout"], "wrong\n");
    assert_eq!(
        entries[0]["actual"]["args_after"],
        serde_json::json!([[1, 9]])
    );
    let start = "import {count,onMismatch} from './mirror.ts'; onMismatch(m => console.log(m.actual.failure)); console.log(count([1]))";
    assert_eq!(
        ok(node(&root, start)
            .env("PYTHON_ANYTHING_START_MS", "1")
            .output()
            .unwrap())
        .trim(),
        "start\n1"
    );
    let repeated = "import {count} from './mirror.ts'; for(let i=0;i<12;i++) count([1])";
    let logged = node(&root, repeated).output().unwrap();
    assert!(logged.status.success() && logged.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&logged.stderr)
            .matches("mismatch in count")
            .count(),
        12
    );
    let run = "import {skip} from './mirror.ts'; console.log(skip())";
    assert_eq!(
        ok(node(&root, run)
            .env("PYTHON_ANYTHING_MODE", "new")
            .output()
            .unwrap())
        .trim(),
        "1"
    );
    assert_eq!(
        ok(node(&root, run)
            .env("PYTHON_ANYTHING_MODE", "new")
            .env("PYTHON_ANYTHING_UNIT_DEMO_PY", "original")
            .output()
            .unwrap())
        .trim(),
        "0"
    );
}

#[test]
fn guarded_switch_runs_python_and_restores_the_original_bytes() {
    if !ready() {
        return;
    }
    let root = project("switch", TS, GOOD);
    ok(cli(&root, &["record", "port", "--count", "16"]));
    let src = root.join("demo.ts");
    let py = root.join("port/demo_py/port.py");
    let wrapper = root.join("port/index.cjs");
    let generated = fs::read_to_string(&wrapper).unwrap();
    fs::write(&wrapper, format!("{generated}\n// drift\n")).unwrap();
    let rejected = cli(&root, &["enable", "port"]);
    assert!(
        !rejected.status.success()
            && String::from_utf8_lossy(&rejected.stderr).contains("generated"),
        "{rejected:?}"
    );
    fs::write(&wrapper, generated).unwrap();
    fs::write(&py, "raise RuntimeError('broken import')\n").unwrap();
    assert!(!cli(&root, &["enable", "port", "--force"]).status.success());
    assert_eq!(fs::read_to_string(&src).unwrap(), TS);
    fs::write(&py, BAD).unwrap();
    assert!(!cli(&root, &["diff", "port"]).status.success());
    assert!(!cli(&root, &["enable", "port"]).status.success());
    assert_eq!(fs::read_to_string(&src).unwrap(), TS);
    fs::write(&py, GOOD).unwrap();
    let enabled = ok(cli(&root, &["enable", "port"]));
    assert!(enabled.contains("in Python"), "{enabled}");
    ok(cli(&root, &["enable", "port"]));
    // A planted regression after the switch makes it obvious which implementation answered.
    fs::write(&py, BAD).unwrap();
    assert_eq!(ok(node(&root, CALL).output().unwrap()).trim(), "15");
    ok(cli(&root, &["shadow", "port", "--out", "mirror.ts"]));
    let mirror = "import {twice, shadowStats} from './mirror.ts'; console.log(twice(5), shadowStats.mismatches)";
    assert_eq!(ok(node(&root, mirror).output().unwrap()).trim(), "10 1");
    assert_eq!(
        ok(node(&root, mirror)
            .env("PYTHON_ANYTHING_MODE", "shadow")
            .output()
            .unwrap())
        .trim(),
        "10 1"
    );
    assert_eq!(
        ok(node(&root, CALL)
            .env("PYTHON_ANYTHING_MODE", "old")
            .output()
            .unwrap())
        .trim(),
        "10"
    );
    assert_eq!(
        ok(node(&root, CALL)
            .env("PYTHON_ANYTHING_UNIT_DEMO_PY", "original")
            .output()
            .unwrap())
        .trim(),
        "10"
    );
    assert!(!cli(&root, &["diff", "port"]).status.success());
    ok(cli(&root, &["disable", "port"]));
    assert_eq!(fs::read_to_string(&src).unwrap(), TS);
    assert_eq!(ok(node(&root, CALL).output().unwrap()).trim(), "10");
}

#[test]
fn only_switches_matching_worker_classes_and_leaves_a_wrong_function_alone() {
    if !ready() {
        return;
    }
    let source = format!(
        "{TS}\nexport class Counter {{\n  constructor() {{}}\n  add(n: number): number {{ return n * 2 }}\n}}\n"
    );
    let port = format!("{BAD}\nclass Counter:\n    def add(self, n):\n        return n * 2\n");
    let root = project("class", &source, &port);
    ok(cli(&root, &["record", "port", "--count", "12"]));
    assert!(!cli(&root, &["enable", "port"]).status.success());
    ok(cli(&root, &["enable", "port", "--only", "Counter"]));
    fs::write(
        root.join("port/demo_py/port.py"),
        port.replace("n * 2", "n * 4"),
    )
    .unwrap();
    let script =
        "import {Counter, twice} from './demo.ts'; console.log(new Counter().add(5), twice(5))";
    assert_eq!(ok(node(&root, script).output().unwrap()).trim(), "20 10");
    let off = ok(cli(&root, &["disable", "port", "--json"]));
    let result: serde_json::Value = serde_json::from_str(&off).unwrap();
    assert_eq!(result["functions"], serde_json::json!(["Counter"]));
    assert_eq!(fs::read_to_string(root.join("demo.ts")).unwrap(), source);
}

#[test]
fn app_replay_and_shadow_distinguish_the_original_from_an_enabled_port() {
    if !ready() {
        return;
    }
    let root = project("app", TS, GOOD);
    fs::write(root.join("server.mjs"),r#"import http from 'node:http'
import {twice} from './demo.ts'
http.createServer((req,res) => { res.end('value=' + twice(5)) }).listen(Number(process.env.PORT), '127.0.0.1')
"#).unwrap();
    fs::write(
        root.join("http.jsonl"),
        "{\"method\":\"GET\",\"path\":\"/twice\"}\n",
    )
    .unwrap();
    ok(cli(
        &root,
        &[
            "app",
            "record",
            ".",
            "--http",
            "--no-traps",
            "--inputs",
            "http.jsonl",
            "--",
            "node",
            "server.mjs",
        ],
    ));
    ok(cli(&root, &["record", "port", "--count", "12"]));
    ok(cli(&root, &["enable", "port"]));
    let replay = ["app", "replay", ".", "--build", "node server.mjs", "--json"];
    ok(cli(&root, &replay));
    fs::write(root.join("port/demo_py/port.py"), BAD).unwrap();
    assert!(!cli(&root, &replay).status.success());
    let port = common::fixed_port();
    let mut child = common::cli()
        .current_dir(&root)
        .args([
            "app",
            "shadow",
            ".",
            "--build",
            "node server.mjs",
            "--requests",
            "1",
            "--listen",
            &port.to_string(),
            "--json",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut client = loop {
        if let Ok(connection) = TcpStream::connect(("127.0.0.1", port)) {
            break connection;
        }
        if start.elapsed() > Duration::from_secs(20) || child.try_wait().unwrap().is_some() {
            let _ = child.kill();
            panic!("proxy did not start: {:?}", child.wait_with_output());
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    client
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    client
        .write_all(b"GET /twice HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(response.contains("value=10"), "{response}: {out:?}");
    assert!(!out.status.success(), "{out:?}");
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["requests"], 1);
    assert_eq!(result["matched"], 0);
    assert_eq!(result["mismatches"][0]["problems"][0]["field"], "body");
    ok(cli(&root, &["disable", "port"]));
    assert_eq!(fs::read_to_string(root.join("demo.ts")).unwrap(), TS);
}

#[test]
fn shadow_preserves_a_stateful_regexp_and_reports_a_worker_that_resets_it() {
    if !ready() {
        return;
    }
    let root = project(
        "regexp",
        "export function accepts(pattern: RegExp, text: string): boolean { return pattern.test(text) }",
        "def accepts(pattern, text):\n    return pattern.test(text)\n",
    );
    fs::write(
        root.join("input.jsonl"),
        r#"{"fn":"accepts","args":[{"$regexp":{"source":"a","flags":"g","lastIndex":1}},"a"]}"#,
    )
    .unwrap();
    ok(cli(
        &root,
        &["record", "port", "--count", "0", "--inputs", "input.jsonl"],
    ));
    ok(cli(&root, &["diff", "port"]));
    ok(cli(&root, &["shadow", "port", "--out", "mirror.ts"]));
    let script = r#"import { accepts, shadowStats } from './mirror.ts'
const pattern = /a/g
pattern.lastIndex = 1
console.log(accepts(pattern, 'a'), pattern.lastIndex, shadowStats.mismatches)"#;
    assert_eq!(
        ok(node(&root, script).output().unwrap()).trim(),
        "false 0 0"
    );
    fs::write(
        root.join("port/demo_py/port.py"),
        "def accepts(pattern, text):\n    pattern.last_index = 0\n    return pattern.test(text)\n",
    )
    .unwrap();
    assert!(!cli(&root, &["diff", "port"]).status.success());
    assert_eq!(
        ok(node(&root, script).output().unwrap()).trim(),
        "false 0 1"
    );
}
