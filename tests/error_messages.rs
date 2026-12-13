//! `record --messages` (#1073): without it a port that throws the recorded class with another
//! message passes `diff`, and the verdict says messages were not compared; with it that port
//! fails and one with the recorded message passes.

mod common;

use std::path::Path;
use std::process::Command;

use python_anything::bridge::{self, Kind};
use python_anything::harness;

fn project(name: &str, files: &[(&str, &str)]) -> common::Scratch {
    let root = common::Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-messages-{name}-{}",
        std::process::id()
    )));
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn bridged(root: &Path, unit: &str, kind: Kind, name: &str) -> std::path::PathBuf {
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root,
        unit,
        kind: Some(kind),
        out: Some(dir.clone()),
        name: Some(name.to_string()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    dir
}

fn port_with(dir: &Path, stub: &str, body: &str) {
    let path = dir.join("src/port.rs");
    let port = std::fs::read_to_string(&path).unwrap();
    assert!(port.contains(stub), "{port}");
    std::fs::write(&path, port.replacen(stub, body, 1)).unwrap();
    harness::build(dir).unwrap();
}

fn record(dir: &Path, inputs: &Path, extra: &[&str]) {
    let out = common::cli()
        .arg("record")
        .arg(dir)
        .args(["--count", "0", "--inputs"])
        .arg(inputs)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `diff --json` and the text `diff` prints.
fn diff(dir: &Path) -> (serde_json::Value, String) {
    let json = common::cli()
        .arg("diff")
        .arg(dir)
        .arg("--json")
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {}\n{}",
            String::from_utf8_lossy(&json.stdout),
            String::from_utf8_lossy(&json.stderr)
        )
    });
    let text = common::cli().arg("diff").arg(dir).output().unwrap();
    (report, String::from_utf8_lossy(&text.stdout).into_owned())
}

const NOT_COMPARED: &str = "error messages not compared: 1 recorded error checked by class only";

/// The round both languages share: the port in `dir` throws the recorded class with the wrong
/// message, and `right` is the stub replaced by one that throws the recorded message.
fn wrong_then_right(dir: &Path, inputs: &Path, wrong: (&str, &str), right: &str) {
    port_with(dir, wrong.0, wrong.1);
    record(dir, inputs, &[]);
    let (report, text) = diff(dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(2), Some(0)),
        "{report:#}"
    );
    assert_eq!(report["comparison"]["messages"], false, "{report:#}");
    assert_eq!(report["comparison"]["unchecked_messages"], 1, "{report:#}");
    assert!(text.contains(NOT_COMPARED), "{text}");

    record(dir, inputs, &["--messages"]);
    let saved = std::fs::read_to_string(dir.join(bridge::MANIFEST)).unwrap();
    assert!(saved.contains("\"messages\": true"), "{saved}");
    let recorded_from =
        std::fs::read_to_string(dir.join(python_anything::recording::RECORDED_FROM)).unwrap();
    assert!(
        recorded_from.contains("\"messages\": true"),
        "{recorded_from}"
    );
    let (report, text) = diff(dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(1), Some(1)),
        "{report:#}"
    );
    assert_eq!(report["comparison"]["messages"], true, "{report:#}");
    assert!(!text.contains("error messages not compared"), "{text}");
    assert_eq!(report["wording_only"], 1, "{report:#}");
    assert!(text.contains("(value, error wording only)"), "{text}");
    assert!(
        text.contains("Every failing case differs only in error wording")
            && text.contains("--no-messages` to compare the error class only")
            && text.contains("ask the user whether to run"),
        "{text}"
    );

    port_with(dir, wrong.1, right);
    let (report, _) = diff(dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(2), Some(0)),
        "{report:#}"
    );

    // `--no-messages` goes back to the class alone, and says so again.
    record(dir, inputs, &["--no-messages"]);
    let (_, text) = diff(dir);
    assert!(text.contains(NOT_COMPARED), "{text}");
}

#[test]
fn napi_ports_are_held_to_the_recorded_message_only_with_messages() {
    if !common::have("node") {
        return;
    }
    let root = project(
        "napi",
        &[
            ("package.json", r#"{"name":"guard","version":"0.1.0"}"#),
            (
                "src/guard.ts",
                "export function check(n: number): number {\n  if (n < 0) throw new RangeError('negative input');\n  return n;\n}\n",
            ),
        ],
    );
    let dir = bridged(&root, "src/guard.ts", Kind::Napi, "guard-messages-rs");
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\": \"check\", \"args\": [-1]}\n{\"fn\": \"check\", \"args\": [2]}\n",
    )
    .unwrap();
    wrong_then_right(
        &dir,
        &inputs,
        (
            "unimplemented!(\"port `check` from src/guard.ts\")",
            "if n < 0.0 { return Err(\"RangeError: wrong text\".into()); }\n    Ok(n)",
        ),
        "if n < 0.0 { return Err(\"RangeError: negative input\".into()); }\n    Ok(n)",
    );
}

#[test]
fn python_ports_are_held_to_the_recorded_message_only_with_messages() {
    if common::python().is_none() {
        return;
    }
    let root = project(
        "pyo3",
        &[
            (
                "pyproject.toml",
                "[project]\nname = \"guard\"\nversion = \"0.1.0\"\n",
            ),
            (
                "guard/__init__.py",
                "def check(text: str) -> str:\n    if not text:\n        raise ValueError(\"empty input\")\n    return text\n",
            ),
        ],
    );
    let dir = bridged(&root, "guard/", Kind::Pyo3, "guard-messages-pyo3-rs");
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\": \"check\", \"args\": [\"\"]}\n{\"fn\": \"check\", \"args\": [\"ok\"]}\n",
    )
    .unwrap();
    wrong_then_right(
        &dir,
        &inputs,
        (
            "unimplemented!(\"port `check` from guard/__init__.py\")",
            "if text.is_empty() {\n        return Err(\"ValueError: wrong text\".into());\n    }\n    Ok(text)",
        ),
        "if text.is_empty() {\n        return Err(\"ValueError: empty input\".into());\n    }\n    Ok(text)",
    );
}

#[test]
fn python_key_error_messages_are_not_quoted_twice() {
    let Some(python) = common::python() else {
        return;
    };
    let root = project(
        "pyo3-key-error",
        &[
            (
                "pyproject.toml",
                "[project]\nname = \"keys\"\nversion = \"0.1.0\"\n",
            ),
            (
                "keys/__init__.py",
                "def lookup(key: str) -> str:\n    return {\"A\": \"apple\"}[key]\n\n\n\
                 class Point:\n    def __repr__(self):\n        return \"Point(1, 2)\"\n\n\n\
                 def pick(n: int) -> str:\n    \
                 keys = [5, (1, \"a\"), None, 1.5, b\"x\", -3, True, frozenset({1}), Point()]\n    \
                 if 0 <= n < len(keys):\n        raise KeyError(keys[n])\n    \
                 if n == len(keys):\n        raise KeyError()\n    return \"none\"\n",
            ),
        ],
    );
    let dir = bridged(&root, "keys/", Kind::Pyo3, "keys-messages-pyo3-rs");
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\": \"lookup\", \"args\": [\"A\"]}\n{\"fn\": \"lookup\", \"args\": [\"D\"]}\n\
         {\"fn\": \"lookup\", \"args\": [\"it's\"]}\n{\"fn\": \"lookup\", \"args\": [\"a\\tb\\\\c\"]}\n\
         {\"fn\": \"lookup\", \"args\": [\"\\u0001\u{e9}\"]}\n"
            .to_string()
            + &(0..11)
                .map(|n| format!("{{\"fn\": \"pick\", \"args\": [{n}]}}\n"))
                .collect::<String>(),
    )
    .unwrap();
    port_with(
        &dir,
        "unimplemented!(\"port `lookup` from keys/__init__.py\")",
        "match key.as_str() {\n        \
         \"A\" => Ok(\"apple\".into()),\n        \
         \"D\" => Err(\"KeyError: 'D'\".into()),\n        \
         \"it's\" => Err(\"KeyError: \\\"it's\\\"\".into()),\n        \
         \"a\\tb\\\\c\" => Err(r\"KeyError: 'a\\tb\\\\c'\".into()),\n        \
         \"\\u{1}\u{e9}\" => Err(r\"KeyError: '\\x01\u{e9}'\".into()),\n        \
         _ => Err(\"KeyError: not a repr\".into()),\n    }",
    );
    port_with(
        &dir,
        "unimplemented!(\"port `pick` from keys/__init__.py\")",
        "match n {\n        \
         0 => Err(\"KeyError: 5\".into()),\n        \
         1 => Err(\"KeyError: (1, 'a')\".into()),\n        \
         2 => Err(\"KeyError: None\".into()),\n        \
         3 => Err(\"KeyError: 1.5\".into()),\n        \
         4 => Err(\"KeyError: b'x'\".into()),\n        \
         5 => Err(\"KeyError: -3\".into()),\n        \
         6 => Err(\"KeyError: True\".into()),\n        \
         7 => Err(\"KeyError: frozenset({1})\".into()),\n        \
         8 => Err(\"KeyError: Point(1, 2)\".into()),\n        \
         9 => Err(\"KeyError: \".into()),\n        \
         _ => Ok(\"none\".into()),\n    }",
    );
    record(&dir, &inputs, &["--messages"]);
    let (report, _) = diff(&dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(16), Some(0)),
        "{report:#}"
    );
    assert_eq!(report["comparison"]["messages"], true, "{report:#}");
    let script = r#"
import sys
sys.path[:0] = [sys.argv[1] + "/python", sys.argv[2]]
from keys_messages_pyo3_rs import lookup, pick
import pickle
for f, arg in [(lookup, "D"), (lookup, "other")] + [(pick, n) for n in range(10)]:
    try:
        f(arg)
    except KeyError as e:
        print(ascii(e.args), ascii(str(e)), ascii(pickle.loads(pickle.dumps(e)).args))
"#;
    let output = Command::new(python)
        .args(["-c", script])
        .arg(&dir)
        .arg(&*root)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .replace("\r\n", "\n")
            .trim(),
        "('D',) \"'D'\" ('D',)\n\
         (not a repr,) 'not a repr' ('not a repr',)\n\
         (5,) '5' (5,)\n\
         ((1, 'a'),) \"(1, 'a')\" ((1, 'a'),)\n\
         (None,) 'None' (None,)\n\
         (1.5,) '1.5' (1.5,)\n\
         (b'x',) \"b'x'\" (b'x',)\n\
         (-3,) '-3' (-3,)\n\
         (True,) 'True' (True,)\n\
         (frozenset({1}),) 'frozenset({1})' ('frozenset({1})',)\n\
         (Point(1, 2),) 'Point(1, 2)' ('Point(1, 2)',)\n\
         () '' ()",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Two recorded errors of one class, the port throwing it with the first case's message: every
/// case passes on the class alone, the second fails once messages count.
const CASES: &str = "{\"fn\":\"check\",\"args\":[1],\"error\":\"right text\",\"error_type\":\"TYPE\"}\n\
                     {\"fn\":\"check\",\"args\":[2],\"error\":\"other text\",\"error_type\":\"TYPE\"}\n";

fn cases(dir: &Path, error_type: &str) -> std::path::PathBuf {
    let path = dir.join("cases.jsonl");
    std::fs::write(&path, CASES.replace("TYPE", error_type)).unwrap();
    path
}

/// Runs `cmd` without and with `PYTHON_ANYTHING_MESSAGES=1` and returns `(passed, failed)` of each.
fn both_ways(mut cmd: impl FnMut() -> Command, out: &Path) -> ((u64, u64), (u64, u64)) {
    let mut run = |messages: bool| {
        let mut c = cmd();
        if messages {
            c.env("PYTHON_ANYTHING_MESSAGES", "1");
        } else {
            c.env_remove("PYTHON_ANYTHING_MESSAGES");
        }
        let output = c.output().unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value =
            serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
        (
            report["passed"].as_u64().unwrap(),
            report["failed"].as_u64().unwrap(),
        )
    };
    (run(false), run(true))
}

#[test]
fn the_ruby_driver_compares_messages_when_asked() {
    if !common::have("ruby") {
        return;
    }
    let dir = project(
        "ruby",
        &[(
            "thrower.rb",
            "module Thrower\n  def self.check(*_args)\n    raise ArgumentError, \"right text\"\n  end\nend\n",
        )],
    );
    let cases = cases(&dir, "ArgumentError");
    std::fs::write(dir.join("targets.json"), r#"{"check":["Thrower","check"]}"#).unwrap();
    let out = dir.join("diff.json");
    let counts = both_ways(
        || {
            let mut c = Command::new("ruby");
            c.arg("-e")
                .arg(python_anything::codegen_ruby::driver())
                .arg("diff")
                .arg(dir.join("targets.json"))
                .arg(&cases)
                .arg(&out)
                .arg("0")
                .arg(dir.join("thrower.rb"));
            c
        },
        &out,
    );
    assert_eq!(counts, ((2, 0), (1, 1)));
}

#[test]
fn the_php_driver_compares_messages_when_asked() {
    if !common::have("php") {
        return;
    }
    let dir = project(
        "php",
        &[(
            "unit.php",
            "<?php\nfunction check($n) { throw new \\InvalidArgumentException('right text'); }\n",
        )],
    );
    let cases = cases(&dir, "InvalidArgumentException");
    std::fs::write(
        dir.join("driver.php"),
        python_anything::codegen_php::driver(),
    )
    .unwrap();
    std::fs::write(dir.join("targets.json"), r#"{"check": "check"}"#).unwrap();
    let out = dir.join("diff.json");
    let counts = both_ways(
        || {
            let mut c = Command::new("php");
            c.arg(dir.join("driver.php"))
                .arg("diff")
                .arg(dir.join("targets.json"))
                .arg(&cases)
                .arg(&out)
                .arg("0")
                .arg(dir.join("unit.php"));
            c
        },
        &out,
    );
    assert_eq!(counts, ((2, 0), (1, 1)));
}

#[test]
fn the_powershell_driver_compares_messages_when_asked() {
    if !common::have("pwsh") {
        return;
    }
    let dir = project(
        "pwsh",
        &[(
            "Tools.ps1",
            "function Test-Check { param([int]$n) throw [System.ArgumentException]::new('right text') }\n",
        )],
    );
    let cases = dir.join("cases.jsonl");
    std::fs::write(
        &cases,
        CASES
            .replace("TYPE", "System.ArgumentException")
            .replace("check", "Test-Check"),
    )
    .unwrap();
    std::fs::write(
        dir.join("driver.ps1"),
        python_anything::codegen_powershell::driver(),
    )
    .unwrap();
    std::fs::write(
        dir.join("targets.json"),
        r#"{"Test-Check": {"params": ["n"]}}"#,
    )
    .unwrap();
    let out = dir.join("diff.json");
    let counts = both_ways(
        || {
            let mut c = Command::new("pwsh");
            c.args(["-NoProfile", "-NonInteractive", "-File"])
                .arg(dir.join("driver.ps1"))
                .arg("diff")
                .arg(dir.join("targets.json"))
                .arg(&cases)
                .arg(&out)
                .arg("0")
                .arg(dir.join("Tools.ps1"));
            c
        },
        &out,
    );
    assert_eq!(counts, ((2, 0), (1, 1)));
}

#[test]
fn the_java_driver_compares_messages_when_asked() {
    if !common::have("java") || !common::have("javac") {
        return;
    }
    let dir = project(
        "java",
        &[
            (
                "PythonAnythingDriver.java",
                python_anything::codegen_java::DRIVER_JAVA,
            ),
            (
                "PythonAnythingJson.java",
                python_anything::codegen_java::JSON_JAVA,
            ),
            (
                "Thrower.java",
                "public class Thrower { public static int check(int n) { throw new IllegalArgumentException(\"right text\"); } }",
            ),
            ("targets.json", r#"{"check":["Thrower","check"]}"#),
        ],
    );
    cases(&dir, "IllegalArgumentException");
    let compiled = Command::new("javac")
        .current_dir(&dir)
        .args([
            "-d",
            ".",
            "PythonAnythingDriver.java",
            "PythonAnythingJson.java",
            "Thrower.java",
        ])
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let out = dir.join("diff.json");
    let run = |property: Option<&str>| {
        let mut c = Command::new("java");
        c.current_dir(&dir);
        c.args(property);
        c.args([
            "-cp",
            ".",
            "pythonanything.PythonAnythingDriver",
            "diff",
            "targets.json",
            "cases.jsonl",
            "diff.json",
        ]);
        let output = c.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: harness::DiffOutcome =
            serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        (report.passed, report.failed)
    };
    assert_eq!(run(None), (2, 0));
    assert_eq!(run(Some("-Dpython-anything.messages=true")), (1, 1));
}

#[test]
fn the_csharp_driver_compares_messages_when_asked() {
    if !common::have("dotnet") {
        return;
    }
    let dir = project("csharp", &[]);
    let dotnet = || {
        let mut c = Command::new("dotnet");
        c.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("DOTNET_NOLOGO", "1")
            .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1");
        c
    };
    let version = dotnet().arg("--version").output().unwrap();
    let major = String::from_utf8_lossy(&version.stdout)
        .trim()
        .split('.')
        .next()
        .unwrap()
        .to_string();
    std::fs::write(
        dir.join("Driver.cs"),
        python_anything::codegen_csharp::driver(),
    )
    .unwrap();
    std::fs::write(
        dir.join("Thrower.cs"),
        "namespace Acme\n{\n    public static class Thrower\n    {\n        \
         public static int Check(int n) => throw new global::System.ArgumentException(\"right text\");\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Check.csproj"),
        format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    \
             <TargetFramework>net{major}.0</TargetFramework>\n    <Nullable>enable</Nullable>\n    \
             <LangVersion>latest</LangVersion>\n    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>\n  \
             </PropertyGroup>\n</Project>\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("targets.json"),
        r#"{"check": {"original": "Acme.Thrower", "rust": "Acme.Rust.Thrower", "method": "Check"}}"#,
    )
    .unwrap();
    let cases = cases(&dir, "System.ArgumentException");
    let built = dotnet()
        .current_dir(&dir)
        .args(["build", "Check.csproj", "-o", "bin", "--nologo", "-v", "q"])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stdout)
    );
    let out = dir.join("diff.json");
    let counts = both_ways(
        || {
            let mut c = dotnet();
            c.arg(dir.join("bin").join("Check.dll"))
                .arg("diff")
                .arg(dir.join("targets.json"))
                .arg(&cases)
                .arg(&out)
                .arg("0");
            c
        },
        &out,
    );
    assert_eq!(counts, ((2, 0), (1, 1)));
}

#[test]
fn python_exception_messages_keep_lone_surrogates_distinct_from_literal_text() {
    if common::python().is_none() {
        return;
    }
    let root = project(
        "pyo3-lone-surrogate",
        &[
            (
                "pyproject.toml",
                "[project]\nname = \"toy\"\nversion = \"0.1.0\"\n",
            ),
            (
                "toy.py",
                r#"def advertised(effort: str) -> str:
    if effort == "raw":
        raise ValueError("unsupported " + chr(0xdfff))
    if effort == "literal":
        raise ValueError(r"unsupported \udfff")
    return "advertised"
"#,
            ),
        ],
    );
    let dir = bridged(&root, "toy.py", Kind::Pyo3, "toy-surrogate-pyo3-rs");
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\":\"advertised\",\"args\":[\"literal\"]}\n{\"fn\":\"advertised\",\"args\":[\"raw\"]}\n",
    )
    .unwrap();

    let encoded = r#"{"$error":{"type":"ValueError","message":{"$utf16":[117,110,115,117,112,112,111,114,116,101,100,32,57343]}}}"#;
    let body = format!(
        r#"match effort.as_str() {{
            "literal" => Err(r"ValueError: unsupported \udfff".into()),
            "raw" => Err({encoded:?}.into()),
            _ => Ok("advertised".into()),
        }}"#
    );
    port_with(
        &dir,
        "unimplemented!(\"port `advertised` from toy.py\")",
        &body,
    );
    record(&dir, &inputs, &["--messages"]);

    let recorded = std::fs::read_to_string(dir.join(harness::CASES)).unwrap();
    let lines: Vec<serde_json::Value> = recorded
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(lines.len(), 2, "{recorded}");
    assert!(lines[0]["error"].is_string(), "{recorded}");
    assert_eq!(
        lines[1]["error"],
        serde_json::json!({
            "$error": {
                "type": "ValueError",
                "message": {"$utf16": [117, 110, 115, 117, 112, 112, 111, 114, 116, 101, 100, 32, 57343]}
            }
        }),
        "{recorded}"
    );

    let (report, _) = diff(&dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(2), Some(0)),
        "{report:#}"
    );

    let wrong = r#"match effort.as_str() {
        "literal" => Err(r"ValueError: unsupported \udfff".into()),
        "raw" => Err(r"ValueError: unsupported \udfff".into()),
        _ => Ok("advertised".into()),
    }"#;
    port_with(&dir, &body, wrong);
    let (report, _) = diff(&dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(1), Some(1)),
        "{report:#}"
    );
}

const GO_GUARD: &str = "package guard

import (
\t\"errors\"
\t\"fmt\"
)

var ErrInvalid = errors.New(\"invalid\")

var ErrEmpty = fmt.Errorf(\"%w: empty input\", ErrInvalid)

func Check(n int64) (int64, error) {
\tif n < 0 {
\t\treturn 0, errors.New(\"negative input\")
\t}
\treturn n, nil
}

func Name(s string) (string, error) {
\tif s == \"\" {
\t\treturn \"\", ErrEmpty
\t}
\treturn s, nil
}
";

/// The complaint behind this test: a Go port that rejects the same inputs with other wording
/// failed every error case, and nothing said why. Go errors have no class, so their text is
/// compared by default; the verdict now names the wording, and `record --no-messages` checks
/// only that the port fails where the original does, still holding it to returns, to the
/// sentinel and to failing at all.
#[test]
fn go_ports_that_fail_with_other_wording_are_named_and_pass_with_no_messages() {
    if !common::have("go") || !common::have("cargo") {
        return;
    }
    let root = project(
        "go",
        &[
            ("go.mod", "module example.com/guard\n\ngo 1.21\n"),
            ("guard/guard.go", GO_GUARD),
        ],
    );
    let dir = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "guard/",
        kind: None,
        out: Some(dir.clone()),
        name: Some("guard-go-messages-rs".into()),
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
        "{\"fn\": \"Check\", \"args\": [-1]}\n{\"fn\": \"Check\", \"args\": [-7]}\n\
         {\"fn\": \"Check\", \"args\": [2]}\n{\"fn\": \"Name\", \"args\": [\"\"]}\n\
         {\"fn\": \"Name\", \"args\": [\"a\"]}\n",
    )
    .unwrap();
    let port = |check: &str, name: &str| {
        std::fs::write(
            dir.join("src/port.rs"),
            format!(
                "#![forbid(unsafe_code)]\n\n\
                 pub fn check(n: i64) -> Result<i64, String> {{\n    {check}\n}}\n\n\
                 pub fn name(s: String) -> Result<String, String> {{\n    {name}\n}}\n"
            ),
        )
        .unwrap();
        harness::build(&dir).unwrap();
    };
    let empty = "if s.is_empty() { return Err(\"ErrEmpty\".into()); }\n    Ok(s)";
    port(
        "if n < 0 { return Err(format!(\"n must not be negative, got {n}\")); }\n    Ok(n)",
        empty,
    );
    record(&dir, &inputs, &[]);
    let cases = std::fs::read_to_string(dir.join(harness::CASES)).unwrap();
    assert!(cases.contains("\"sentinel\":\"ErrEmpty\""), "{cases}");
    let (report, text) = diff(&dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(3), Some(2)),
        "{report:#}"
    );
    assert_eq!(report["wording_only"], 2, "{report:#}");
    assert!(
        text.contains("Check: throw $ (value, error wording only)"),
        "{text}"
    );
    assert!(
        text.contains("Every failing case differs only in error wording")
            && text.contains("Go errors have no class, so their text is compared")
            && text.contains("--no-messages` to check only that the port fails"),
        "{text}"
    );
    let gate = common::cli().arg("gate").arg(&dir).output().unwrap();
    let gate = String::from_utf8_lossy(&gate.stdout);
    assert!(
        gate.contains("every failing case differs only in error wording"),
        "{gate}"
    );

    record(&dir, &inputs, &["--no-messages"]);
    let saved = std::fs::read_to_string(dir.join(bridge::MANIFEST)).unwrap();
    assert!(saved.contains("\"no_messages\": true"), "{saved}");
    let (report, text) = diff(&dir);
    assert_eq!(
        (report["passed"].as_u64(), report["failed"].as_u64()),
        (Some(5), Some(0)),
        "{report:#}"
    );
    assert!(
        text.contains(
            "error text not compared: 3 recorded errors only have to fail in the port too"
        ),
        "{text}"
    );

    // Still a mismatch: another sentinel, or none.
    port(
        "if n < 0 { return Err(format!(\"n must not be negative, got {n}\")); }\n    Ok(n)",
        "if s.is_empty() { return Err(\"empty\".into()); }\n    Ok(s)",
    );
    let (report, text) = diff(&dir);
    assert_eq!(report["failed"].as_u64(), Some(1), "{report:#}");
    assert!(text.contains("sentinel error"), "{text}");

    // Still a mismatch: a return where the original failed.
    port("Ok(n)", empty);
    let (report, text) = diff(&dir);
    assert_eq!(report["failed"].as_u64(), Some(2), "{report:#}");
    assert!(text.contains("return vs throw"), "{text}");
    assert_eq!(report["wording_only"], 0, "{report:#}");

    // `--messages` holds the text again.
    port(
        "if n < 0 { return Err(format!(\"n must not be negative, got {n}\")); }\n    Ok(n)",
        empty,
    );
    record(&dir, &inputs, &["--messages"]);
    let (report, _) = diff(&dir);
    assert_eq!(report["failed"].as_u64(), Some(2), "{report:#}");
}
