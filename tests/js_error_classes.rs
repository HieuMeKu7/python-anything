//! A JS port's errors arrive as the original's: `Err("RangeError: x")` from a class constructor or
//! method throws a `RangeError` with the message `x`, as it does from a function; an
//! `AggregateError` prefix and a plain `Error: ` prefix are read too; and a port returning the
//! built-in class a custom error class extends passes `diff`.

mod common;

use std::path::Path;

use python_anything::bridge::{self, Kind};
use python_anything::{codegen, harness};

const PORT: &str = r#"/// Port of class `Counter`.
pub struct Counter {
    n: f64,
}

impl Counter {
    pub fn new(start: f64) -> Result<Self, String> {
        Ok(Counter { n: start })
    }
    pub fn add(&mut self, k: f64) -> Result<f64, String> {
        Ok(self.n + k)
    }
    pub fn label(&self, s: String) -> Result<String, String> {
        Ok(s)
    }
    pub async fn later(&self, k: f64) -> Result<f64, String> {
        Ok(k)
    }
}
"#;

/// A stand-in for the native module, throwing as napi-rs does for an `Err`: an `Error` whose
/// message is the `Err` text.
const NATIVE: &str = r#"const native = {
  Counter: class Counter {
    constructor(start) { if (start < 0) throw new Error('RangeError: x'); this.n = start }
    add(k) { if (k < 0) throw new Error('RangeError: x'); return this.n + k }
    label(s) { throw new Error(s) }
    async later(k) { throw new Error('AggregateError: all failed') }
  },
}
module.exports = { ...native }
"#;

const CHECK: &str = r#"const m = require(process.argv[1])
const out = {}
const caught = (f) => { try { f(); return null } catch (e) { return [e.constructor.name, e.message] } }
out.ctor = caught(() => new m.Counter(-1))
const c = new m.Counter(1)
out.instance = c instanceof m.Counter
out.add = caught(() => c.add(-1))
out.ok = c.add(2)
out.plain = caught(() => c.label('Error: boom'))
out.text = caught(() => c.label('just text'))
out.lone = caught(() => c.label('\ud800'))
class Sub extends m.Counter {}
const s = new Sub(4)
out.sub = [s instanceof Sub, s instanceof m.Counter, s.add(1)]
c.later(1).then(() => { out.later = null }, e => { out.later = [e.constructor.name, e.message, e.errors] })
  .finally(() => console.log(JSON.stringify(out)))
"#;

#[test]
fn class_constructors_and_methods_throw_the_class_their_err_names() {
    if !common::have("node") {
        return;
    }
    let api = codegen::parse_port(PORT);
    let guard = codegen::guard_cjs(&api, &[]);
    assert!(
        guard.contains(
            "Counter: [[], { add: [false, []], label: [false, [0]], later: [true, []] }],"
        ),
        "{guard}"
    );
    let dir = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-js-error-classes-{}",
        std::process::id()
    )));
    std::fs::create_dir_all(&*dir).unwrap();
    let index = dir.join("index.cjs");
    std::fs::write(&index, format!("{NATIVE}{guard}")).unwrap();
    let out = std::process::Command::new("node")
        .args(["-e", CHECK])
        .arg(&index)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let got: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(got["ctor"], serde_json::json!(["RangeError", "x"]), "{got}");
    assert_eq!(got["instance"], true, "{got}");
    assert_eq!(got["add"], serde_json::json!(["RangeError", "x"]), "{got}");
    assert_eq!(got["ok"], 3, "{got}");
    assert_eq!(got["plain"], serde_json::json!(["Error", "boom"]), "{got}");
    assert_eq!(
        got["text"],
        serde_json::json!(["Error", "just text"]),
        "{got}"
    );
    assert_eq!(
        got["lone"],
        serde_json::json!([
            "TypeError",
            "argument 1 of Counter.label has a lone surrogate, which a Rust String cannot hold"
        ]),
        "{got}"
    );
    assert_eq!(got["sub"], serde_json::json!([true, true, 5]), "{got}");
    assert_eq!(
        got["later"],
        serde_json::json!(["AggregateError", "all failed", []]),
        "{got}"
    );
}

fn project(name: &str, files: &[(&str, &str)]) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-js-errors-{name}-{}",
        std::process::id()
    )));
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn run(args: &[&str], dir: &Path) {
    let out = common::cli().args(args).arg(dir).output().unwrap();
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn diff(dir: &Path) -> serde_json::Value {
    let out = common::cli()
        .arg("diff")
        .arg(dir)
        .arg("--json")
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

const ORIGINAL: &str = "export class ParseError extends SyntaxError {}\n\
export function parse(s: string): number {\n  if (s === '}') throw new ParseError('unexpected }');\n  return s.length;\n}\n\
export class Counter {\n  private n: number\n  constructor(start: number) {\n    if (start < 0) throw new RangeError('negative start');\n    this.n = start;\n  }\n  \
add(k: number): number {\n    if (k < 0) throw new RangeError('negative step');\n    this.n += k;\n    return this.n;\n  }\n}\n";

const FAITHFUL: &str = r#"#![forbid(unsafe_code)]

/// Port of `parse`.
pub fn parse(s: String) -> Result<f64, String> {
    if s == "}" {
        return Err("SyntaxError: unexpected }".into());
    }
    Ok(s.encode_utf16().count() as f64)
}

/// Port of class `Counter`.
pub struct Counter {
    n: f64,
}

impl Counter {
    pub fn new(start: f64) -> Result<Self, String> {
        if start < 0.0 {
            return Err("RangeError: negative start".into());
        }
        Ok(Counter { n: start })
    }
    pub fn add(&mut self, k: f64) -> Result<f64, String> {
        if k < 0.0 {
            return Err("RangeError: negative step".into());
        }
        self.n += k;
        Ok(self.n)
    }
}
"#;

#[test]
fn a_napi_port_throwing_like_the_original_passes_with_and_without_messages() {
    if !common::have("node") {
        return;
    }
    let root = project(
        "napi",
        &[
            ("package.json", r#"{"name":"errs","version":"0.1.0"}"#),
            ("src/errs.ts", ORIGINAL),
        ],
    );
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "src/errs.ts",
        kind: Some(Kind::Napi),
        out: Some(dir.clone()),
        name: Some("js-error-classes-rs".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\": \"parse\", \"args\": [\"}\"]}\n\
         {\"fn\": \"parse\", \"args\": [\"ab\"]}\n\
         {\"class\": \"Counter\", \"ctor\": [-1], \"calls\": []}\n\
         {\"class\": \"Counter\", \"ctor\": [1], \"calls\": [{\"method\": \"add\", \"args\": [-1]}, {\"method\": \"add\", \"args\": [2]}]}\n",
    )
    .unwrap();
    let record = |extra: &[&str]| {
        let out = common::cli()
            .arg("record")
            .arg(&dir)
            .args(["--count", "0", "--inputs"])
            .arg(&inputs)
            .args(extra)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    record(&[]);
    let cases = std::fs::read_to_string(dir.join(harness::CASES)).unwrap();
    assert!(
        cases.contains("\"error_type\":\"ParseError\",\"error_base\":\"SyntaxError\""),
        "{cases}"
    );
    std::fs::write(dir.join("src/port.rs"), FAITHFUL).unwrap();
    run(&["refresh"], &dir);
    harness::build(&dir).unwrap();
    let report = diff(&dir);
    assert_eq!(report["failed"].as_u64(), Some(0), "{report:#}");
    assert!(report["passed"].as_u64() >= Some(4), "{report:#}");
    record(&["--messages"]);
    let report = diff(&dir);
    assert_eq!(report["failed"].as_u64(), Some(0), "{report:#}");
    assert!(report["passed"].as_u64() >= Some(4), "{report:#}");
}
