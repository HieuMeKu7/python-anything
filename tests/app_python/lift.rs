//! A passing app replay is necessary but not sufficient: lift must also gate the
//! actual Python package and leave a self-contained entry point.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common;
use serde_json::Value;

const UNIT: &str = "python/size-py";
const ORIGINAL: &str = r#"const { width } = require("./size.ts");
if (process.argv[2] !== "width") process.exit(2);
const s = process.argv[3] ?? require("node:fs").readFileSync(0, "utf8");
console.log(width(s));
"#;
const PORT: &str =
    "from . import _pyjs\n\n\ndef width(s: str) -> int:\n    return _pyjs.length(s)\n";
const GLUE: &str = r#"import sys


def handle(port, command, args):
    if command != "width":
        return 2
    text = args[1] if len(args) > 1 else sys.stdin.buffer.read().decode("utf-8")
    sys.stdout.buffer.write(f"{port.width(text)}\n".encode())
    return 0
"#;

fn cli(repo: &Path, args: &[&str], status: i32) -> Vec<u8> {
    let cache = repo.parent().unwrap().join("cache");
    let out = common::cli()
        .current_dir(repo)
        .args(args)
        .env("XDG_CACHE_HOME", &cache)
        .env("RUFF_CACHE_DIR", cache.join("ruff"))
        .env("MYPY_CACHE_DIR", cache.join("mypy"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(status), "{args:?}: {out:?}");
    out.stdout
}

fn app(repo: &Path, args: &[&str], status: i32) -> Value {
    let mut cmd = vec!["app"];
    cmd.extend_from_slice(args);
    cmd.push("--json");
    let stdout = cli(repo, &cmd, status);
    serde_json::from_slice(&stdout)
        .unwrap_or_else(|e| panic!("{cmd:?}: {e}: {}", String::from_utf8_lossy(&stdout)))
}

fn replay(result: &Value, fallbacks: u64) {
    let r = &result["replay"];
    // Paths with spaces must stay single argv entries throughout wire and lift.
    let build = r["build"].as_array().unwrap();
    assert_eq!(build.len(), 6, "{r}");
    assert!(Path::new(build[0].as_str().unwrap()).is_absolute(), "{r}");
    assert_eq!(&build[1..5], ["-I", "-S", "-B", "-Xutf8"]);
    let entry = Path::new(build[5].as_str().unwrap());
    assert!(entry.is_absolute() && entry.ends_with("main.py"), "{r}");
    assert_eq!(r["total"], 3, "{result}");
    assert_eq!(r["passed"], 3, "{result}");
    assert_eq!(r["skipped"], 0, "{result}");
    assert_eq!(r["fallback"]["cases"], fallbacks, "{result}");
    assert_eq!(r["fallback"]["total"], 3, "{result}");
}

fn copy_app(src: &Path, dst: &Path) {
    fs::create_dir(dst).unwrap();
    for item in fs::read_dir(src).unwrap() {
        let item = item.unwrap();
        let to = dst.join(item.file_name());
        let kind = item.file_type().unwrap();
        if kind.is_dir() {
            copy_app(&item.path(), &to);
        } else {
            assert!(kind.is_file(), "not self-contained: {item:?}");
            fs::copy(item.path(), to).unwrap();
        }
    }
}

#[test]
fn lift_rechecks_the_unit_and_runs_standalone_without_the_original() {
    if !common::have("node") || !common::python_gate_tools() {
        return;
    }
    let scratch = common::Scratch::new(
        std::env::temp_dir().join(format!("python-anything-lift-cli-{}", std::process::id())),
    );
    let repo = &scratch.join("Nguồn thử");
    fs::create_dir(repo).unwrap();
    fs::write(
        repo.join("package.json"),
        r#"{"name":"source","version":"1.0.0","type":"module"}"#,
    )
    .unwrap();
    fs::write(
        repo.join("size.ts"),
        "export function width(s: string): number { return s.length; }\n",
    )
    .unwrap();
    fs::write(repo.join("cli.cjs"), ORIGINAL).unwrap();
    fs::write(
        repo.join("inputs.jsonl"),
        r#"{"args":["width","a b"]}
{"args":["width"],"stdin":"abcd\n"}
{"args":["width",""]}
"#,
    )
    .unwrap();

    let record = cli(
        repo,
        &[
            "app",
            "record",
            ".",
            "--no-traps",
            "--inputs",
            "inputs.jsonl",
            "--json",
            "--",
            "node",
            "cli.cjs",
        ],
        0,
    );
    let recorded: Value = serde_json::from_slice(&record).unwrap();
    assert_eq!(recorded["cases"], 3, "{recorded}");
    let dir = python_anything::app::cases_dir(repo);
    let cases: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            let data = fs::read(&p).unwrap();
            (p, data)
        })
        .collect();

    cli(
        repo,
        &[
            "bridge",
            ".",
            "size.ts",
            "--kind",
            "py-worker",
            "--out",
            UNIT,
        ],
        0,
    );
    fs::write(
        repo.join("extra.jsonl"),
        "{\"fn\":\"width\",\"args\":[\"a😀\"]}\n",
    )
    .unwrap();
    cli(
        repo,
        &["record", UNIT, "--count", "24", "--inputs", "extra.jsonl"],
        0,
    );
    let unit_cases = repo.join(UNIT).join("cases.jsonl");
    let evidence = fs::read_to_string(&unit_cases).unwrap();
    assert!(evidence.lines().any(|line| {
        let row: Value = serde_json::from_str(line).unwrap();
        row["args"][0] == "a😀" && row["ok"] == 3
    }));
    let port = repo.join(UNIT).join("size_py/port.py");
    fs::write(&port, PORT).unwrap();
    cli(repo, &["build", UNIT], 0);

    let door = app(repo, &["front-door", ".", "--command", "width"], 0);
    replay(&door, 3);
    let wire = ["wire", ".", UNIT, "--command", "width"];
    let pending = app(repo, &wire, 0);
    assert_eq!(pending["glue_pending"], true, "{pending}");
    assert!(pending["replay"].is_null(), "{pending}");
    let glue = Path::new(pending["glue"].as_str().unwrap());
    assert!(glue.is_absolute(), "{glue:?}");
    fs::write(glue, GLUE).unwrap();
    let rewire = ["wire", ".", UNIT, "--command", "width", "--skip-gate"];
    let wired = app(repo, &rewire, 0);
    assert_eq!(wired["glue_pending"], false, "{wired}");
    replay(&wired, 0);

    let lift = ["lift", "."];
    let undecided = app(repo, &lift, 1);
    assert_eq!(undecided["lifted"], false, "{undecided}");
    assert!(
        undecided["blockers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| { python_anything::lift::is_obligation_blocker(b.as_str().unwrap()) }),
        "{undecided}"
    );
    common::decide_obligations(repo);

    // These app cases use ASCII. Python len passes them, but is wrong on the
    // non-BMP unit case. A previous good gate or --skip-gate cannot bless it.
    let app_dir = repo.join("python/app");
    fs::write(&port, "def width(s: str) -> int:\n    return len(s)\n").unwrap();
    replay(&app(repo, &rewire, 0), 0);
    let before = fs::read(app_dir.join("main.py")).unwrap();
    let bad = app(repo, &lift, 1);
    assert_eq!(bad["lifted"], false, "{bad}");
    assert!(
        bad["blockers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| { b.as_str().unwrap().contains("gate") }),
        "{bad}"
    );
    assert_eq!(fs::read(app_dir.join("main.py")).unwrap(), before);

    fs::write(&port, PORT).unwrap();
    replay(&app(repo, &rewire, 0), 0);
    let lifted = app(repo, &lift, 0);
    assert_eq!(lifted["lifted"], true, "{lifted}");
    replay(&lifted, 0);
    assert_eq!(
        repo.join(lifted["binary"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        app_dir.join("main.py").canonicalize().unwrap()
    );
    assert_eq!(fs::read_to_string(repo.join("cli.cjs")).unwrap(), ORIGINAL);
    assert_eq!(fs::read_to_string(unit_cases).unwrap(), evidence);
    for (path, data) in cases {
        assert_eq!(fs::read(&path).unwrap(), data, "changed {path:?}");
    }

    // Move the entire source tree out of reach, not just the Node script. A
    // new argument and the old-mode switch must still execute the copied port.
    let standalone = scratch.join("installed app");
    copy_app(&app_dir, &standalone);
    fs::rename(repo, scratch.join("hidden")).unwrap();
    let log = scratch.join("fallback.log");
    let run = |args: &[&str]| {
        Command::new(common::python().unwrap())
            .current_dir(&scratch)
            .args(["-I", "-S", "-B", "-Xutf8"])
            .arg(standalone.join("main.py"))
            .args(args)
            .env("PYTHON_ANYTHING_MODE", "old")
            .env("PYTHON_ANYTHING_FALLBACK_LOG", &log)
            .output()
            .unwrap()
    };
    let ok = run(&["width", "a😀b🚀"]);
    assert!(ok.status.success(), "{ok:?}");
    assert_eq!(ok.stdout, b"6\n", "{ok:?}");
    assert!(ok.stderr.is_empty(), "{ok:?}");
    assert!(fs::read(&log).unwrap().is_empty());

    let unknown = run(&["unwired"]);
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    assert!(unknown.stdout.is_empty(), "{unknown:?}");
    assert_eq!(unknown.stderr, b"unknown command: unwired\n", "{unknown:?}");
    assert!(fs::read(log).unwrap().is_empty());
}
