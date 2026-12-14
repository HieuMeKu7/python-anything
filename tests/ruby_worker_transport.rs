//! The real Ruby declaration and worker transport, independently of any native extension.
mod common;

use python_anything::bridge::{Kind, Manifest};
use python_anything::{codegen_ruby, harness_ruby, lang, py_worker};
use std::fs;
use std::path::Path;
use std::process::Command;

const SOURCE: &str = r#"module Checks
  # @param value [Integer]
  # @param delta [Integer, nil]
  # @param scale [Integer]
  # @param offset [Integer, nil]
  # @return [Integer]
  def self.adjust(value, delta = 3, scale: 2, offset: 5)
    (value + (delta || 0)) * scale + (offset || 0)
  end
end
"#;

fn harness(name: &str) -> (common::Scratch, Manifest) {
    let dir = common::Scratch::new(
        std::env::temp_dir().join(format!("ruby py-worker {name} {}", std::process::id())),
    );
    let m = Manifest {
        schema: String::new(),
        root: dir.to_path_buf(),
        root_written: None,
        unit: "lib/checks.rb".into(),
        language: lang::Lang::Ruby,
        kind: Kind::PyWorker,
        crate_name: "checks-py".into(),
        exports: lang::ruby::exports("lib/checks.rb", SOURCE),
        classes: Vec::new(),
        js_only: Vec::new(),
        batches: Vec::new(),
        allocator: Default::default(),
        float_tolerance: None,
        ignore_key_order: false,
        messages: true,
        no_messages: false,
        end_state: None,
        domain: Default::default(),
        py_runtime: None,
    };
    assert_eq!(m.exports.len(), 1);
    fs::create_dir_all(dir.join("ruby")).unwrap();
    fs::create_dir_all(dir.join("bridge")).unwrap();
    fs::write(
        dir.join(harness_ruby::wrapper_path(&m)),
        codegen_ruby::py_wrapper(&m),
    )
    .unwrap();
    (dir, m)
}

fn run(dir: &Path, m: &Manifest, python: &str, script: &str) {
    let out = Command::new("ruby")
        .args(["-E", "UTF-8:UTF-8", "-e", script])
        .arg(dir.join(harness_ruby::wrapper_path(m)))
        .env("PYTHON_ANYTHING_PYTHON", python)
        .env("PYTHON_ANYTHING_CALL_MS", "1000")
        .env("PYTHON_ANYTHING_MAX_REPLY_BYTES", "4096")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn ruby_binds_arguments_before_synchronized_worker_calls() {
    if !common::have_ruby_3() {
        return;
    }
    let Some(python) = common::python() else {
        return;
    };
    let (dir, m) = harness("binding");
    fs::write(dir.join(py_worker::WORKER), codegen_ruby::py_worker(&m)).unwrap();
    let package = dir.join(py_worker::package(&m));
    fs::create_dir_all(package.join("_pyjs")).unwrap();
    fs::write(package.join("_pyjs/__init__.py"), py_worker::PYJS_INIT).unwrap();
    fs::write(
        package.join("port.py"),
        r#"import os
import sys

def adjust(value, delta, scale, offset):
    assert sys.flags.isolated and sys.flags.no_site
    if value == -1:
        return os.getpid()
    if value == -2:
        raise ValueError("Rust panic: real error")
    if value == -3:
        raise RuntimeError("Rust panic: real error")
    if value == -4:
        return object()
    if value == -5:
        # A dictionary is not a Ruby Regexp, even nested in an array.
        return [{"$object": "Regexp", "value": "/a/"}]
    return (value + (delta or 0)) * scale + (offset or 0)
"#,
    )
    .unwrap();
    run(
        &dir,
        &m,
        python,
        r#"
require ARGV.fetch(0)
def expect_error(klass, message)
  yield
  abort "expected #{klass}"
rescue klass => e
  abort e.inspect unless e.message.include?(message)
end

abort unless Checks.method(:adjust).parameters == [[:req, :value], [:opt, :delta], [:key, :scale], [:key, :offset]]
abort unless Checks.adjust(7) == 25 && Checks.adjust(7, nil, offset: nil) == 14
abort unless Checks.adjust(9_223_372_036_854_775_807, -100, offset: 5, scale: 7).eql?(64_563_604_257_983_429_954)
expect_error(ArgumentError, "unknown keyword: :bogus") { Checks.adjust(7, bogus: 3) }
expect_error(ArgumentError, "wrong number of arguments") { Checks.adjust }
expect_error(ArgumentError, "Rust panic: real error") { Checks.adjust(-2) }
pid = Checks.adjust(-1)
8.times.map { |i| Thread.new {
  8.times { abort unless Checks.adjust(i) == (i + 3) * 2 + 5 && Checks.adjust(-1) == pid }
} }.each(&:value)
{ -3 => "port", -4 => "bridge", -5 => "bridge", :no_symbol => "bridge" }.each do |value, kind|
  begin
    Checks.adjust(value)
    abort "expected a typed worker failure"
  rescue PythonAnythingRubyWorkerFailure => e
    abort e.inspect unless e.kind == kind
  end
end
abort unless Checks.adjust(7, 0, scale: 1, offset: 0) == 7
"#,
    );
}

#[test]
fn ruby_worker_rejects_misframed_replies_and_restarts_after_timeout() {
    if !common::have_ruby_3() {
        return;
    }
    let Some(python) = common::python() else {
        return;
    };
    let (dir, m) = harness("frames");
    // A disposable scripted peer, not a port or a stored recording.
    fs::write(
        dir.join(py_worker::WORKER),
        r#"import json
import sys
import time
print('{"ready":1}', flush=True)
for line in sys.stdin.buffer:
    call = json.loads(line)
    if call.get('ping'):
        print('{"id":0,"ok":"pong"}', flush=True)
        continue
    n = call["args"][0]
    reply = {"id": call["id"], "ok": n}
    if n == 1:
        reply["id"] -= 1
    elif n == 2:
        reply["failure"] = "port"
    elif n == 3:
        reply["ok"] = "x" * 5000
    elif n == 4:
        time.sleep(10)
    elif n == 5:
        sys.exit(0)
    print(json.dumps(reply), flush=True)
    if n == 6:
        # Stop consuming stdin after acknowledging the previous request.
        time.sleep(10)
"#,
    )
    .unwrap();
    run(
        &dir,
        &m,
        python,
        r#"
require ARGV.fetch(0)
%w[protocol protocol reply-size timeout exited].each_with_index do |kind, n|
  begin
    Checks.adjust(n + 1)
    abort "accepted a broken reply"
  rescue PythonAnythingRubyWorkerFailure => e
    abort e.inspect unless e.kind == kind
  end
  abort "stale worker" unless Checks.adjust(0) == 0
end
text = "Ti\u1ebfng Vi\u1ec7t \u{1F30F}\r\n\x1a"
abort "changed Unicode or line endings" unless Checks.adjust(text) == text

# A stalled write, not just a missing response, must use the 1s call deadline.
payload = "x" * (4 * 1024 * 1024)
abort "peer not ready" unless Checks.adjust(6) == 6
started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
begin
  Checks.adjust(payload)
  abort "accepted a blocked write"
rescue PythonAnythingRubyWorkerFailure => e
  abort e.inspect unless e.kind == "timeout"
  elapsed = Process.clock_gettime(Process::CLOCK_MONOTONIC) - started
  abort "write deadline missed: #{elapsed}s" unless elapsed.between?(0.75, 5)
end
abort "stale pipe after blocked write" unless Checks.adjust(0) == 0
"#,
    );
}

#[test]
fn a_transport_failure_cannot_match_even_an_identically_named_ruby_error() {
    if !common::have_ruby_3() {
        return;
    }
    let (dir, _) = harness("error");
    let script = dir.join("driver.rb");
    fs::write(&script, codegen_ruby::driver()).unwrap();
    let source = dir.join("checks.rb");
    let wrapper = dir.join("standin.rb");
    let original = "class PythonAnythingRubyWorkerFailure < StandardError; end\nmodule Checks\n  def self.check(n)\n    raise PythonAnythingRubyWorkerFailure, \"same\"\n  end\nend\n";
    fs::write(&source, original).unwrap();
    fs::write(
        &wrapper,
        original.replace("; end", "; def kind = 'timeout'\nend"),
    )
    .unwrap();
    fs::write(dir.join("targets.json"), r#"{"check":["Checks","check"]}"#).unwrap();
    fs::write(dir.join("inputs.json"), r#"[{"fn":"check","args":[1]}]"#).unwrap();
    let driver = |mode: &str, input: &str, output: &str, implementation: &Path| {
        let mut cmd = Command::new("ruby");
        cmd.arg(&script)
            .current_dir(&*dir)
            .args([mode, "targets.json", input, output, "0"])
            .arg(implementation);
        if mode == "diff" {
            cmd.env("PYTHON_ANYTHING_WRAPPER", implementation);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    driver("record", "inputs.json", "source.jsonl", &source);
    let before = fs::read(dir.join("source.jsonl")).unwrap();
    driver("diff", "source.jsonl", "result.json", &wrapper);
    let verdict: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(verdict["passed"], 0);
    assert_eq!(verdict["mismatches"][0]["actual"]["failure"], "timeout");
    assert_eq!(fs::read(dir.join("source.jsonl")).unwrap(), before);
}
