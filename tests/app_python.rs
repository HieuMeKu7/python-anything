//! Exercise the generated Python entry point through the real CLI.
mod common;
#[path = "app_python/http.rs"]
mod http;
#[path = "app_python/lift.rs"]
mod lift;

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn cli(root: &Path, args: &[&str], expected: i32) -> Vec<u8> {
    let out = common::cli().current_dir(root).args(args).output().unwrap();
    assert_eq!(out.status.code(), Some(expected), "{args:?}: {out:?}");
    out.stdout
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut cmd = args.to_vec();
    cmd.push("--json");
    serde_json::from_slice(&cli(root, &cmd, 0)).unwrap()
}

#[test]
fn cli_fallback_keeps_bytes_status_and_glue_and_never_masks_an_error() {
    let Some(py) = common::python() else { return };
    if !common::have("node") {
        return;
    }
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("door Å mixed-{}", std::process::id())),
    );
    fs::write(
        root.join("cli.cjs"),
        r#"const input=require("node:fs").readFileSync(0);
process.stdout.write(process.argv[3]); process.stdout.write(input);
if (process.argv[2] === "other") { process.stderr.write("bad\n"); process.exitCode=7; }
"#,
    )
    .unwrap();
    fs::write(
        root.join("calls.jsonl"),
        r#"{"name":"wired","args":["echo","a b"]}
{"name":"declined","args":["echo","b"],"stdin":"secret"}
{"name":"unknown","args":["other","c"],"stdin":"+"}
"#,
    )
    .unwrap();
    cli(
        &root,
        &[
            "app",
            "record",
            ".",
            "--no-traps",
            "--inputs",
            "calls.jsonl",
            "--",
            "node",
            "cli.cjs",
        ],
        0,
    );
    let door = json(&root, &["app", "front-door", "."]);
    assert_eq!(door["replay"]["fallback"]["cases"], 3, "{door}");
    let main = root.join("python/app/main.py");
    let original = fs::read(&main).unwrap();
    assert!(
        !common::cli()
            .current_dir(&root)
            .args(["app", "front-door", "."])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(original, fs::read(&main).unwrap());
    fs::write(
        root.join("echo.ts"),
        "export function echo(value: string): string { return value; }\n",
    )
    .unwrap();
    cli(&root, &["bridge", ".", "echo.ts", "--kind", "py-worker"], 0);
    fs::write(
        root.join("python/echo-py/echo_py/port.py"),
        "def echo(value: str) -> str:\n    return value\n",
    )
    .unwrap();
    let wire = ["app", "wire", ".", "echo-py", "--skip-gate"];
    let mut first = wire.to_vec();
    first.extend(["--command", "echo"]);
    let stub = json(&root, &first);
    let glue = Path::new(stub["glue"].as_str().unwrap());
    let body = r#"import sys
def handle(port, command, args):
    data = sys.stdin.buffer.read()
    if data:
        return NotImplemented, data
    print(port.echo(args[1]), end="")
    return 0
"#;
    fs::write(glue, body).unwrap();
    let wired = json(&root, &wire);
    assert_eq!(wired["replay"]["passed"], 3, "{wired}");
    assert_eq!(wired["replay"]["fallback"]["cases"], 2, "{wired}");
    assert_eq!(fs::read_to_string(glue).unwrap(), body);
    let journal = root.join("journal.jsonl");
    let input = root.join("stdin.bin");
    fs::write(&input, b"secret\x00\xff").unwrap();
    let out = Command::new(py)
        .args(["-I", "-S", "-B"])
        .arg(&main)
        .args(["echo", "Đêm"])
        .env("PYTHON_ANYTHING_FALLBACK_JOURNAL", &journal)
        .stdin(fs::File::open(input).unwrap())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, ["Đêm".as_bytes(), b"secret\x00\xff"].concat());
    let line = fs::read_to_string(&journal).unwrap();
    assert!(!line.contains("secret"));
    let row: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(row["stdin_bytes"], 8);
    assert_eq!(row["kind"], "cli");
    // Strict journal reader must understand the new front door state too.
    let result = json(
        &root,
        &["obligations", "fallbacks", "journal.jsonl", "--repo", "."],
    );
    assert_eq!(result["lines"], 1, "{result}");
    fs::write(glue, "raise RuntimeError('broken glue')\n").unwrap();
    let failed = common::cli()
        .current_dir(&root)
        .args(wire)
        .output()
        .unwrap();
    assert!(!failed.status.success(), "{failed:?}");
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("did not report"),
        "{failed:?}"
    );
    for (key, value) in [
        ("PYTHON_ANYTHING_MODE", "old"),
        (stub["switch"].as_str().unwrap(), "original"),
    ] {
        let switched = Command::new(py)
            .args(["-I", "-S", "-B"])
            .arg(&main)
            .args(["echo", "ok"])
            .env(key, value)
            .output()
            .unwrap();
        assert_eq!(switched.stdout, b"ok", "{switched:?}");
        assert!(switched.status.success());
    }
    let meta = root.join("rust/app-cases/python-anything.cases.json");
    let saved = fs::read(&meta).unwrap();
    fs::remove_file(&meta).unwrap();
    let missing = common::cli()
        .current_dir(&root)
        .args(wire)
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("case metadata"),
        "{missing:?}"
    );
    fs::write(meta, saved).unwrap();
    fs::write(&main, "print('forged')\n").unwrap();
    let tampered = common::cli()
        .current_dir(&root)
        .args(wire)
        .output()
        .unwrap();
    assert!(!tampered.status.success(), "{tampered:?}");
}

#[test]
fn cannot_claim_foreign_workspace_or_a_spec_as_an_original() {
    if !common::have("node") {
        return;
    }
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("door-owned-{}", std::process::id())),
    );
    cli(&root, &["new", "spec-example"], 0);
    let fail = |path: &str| {
        let result = common::cli()
            .current_dir(&root)
            .args([
                "app",
                "front-door",
                path,
                "--target",
                "python",
                "--no-check",
            ])
            .output()
            .unwrap();
        assert!(!result.status.success(), "{result:?}");
        assert!(!root.join(path).join("python/app").exists());
    };
    fail("spec-example");
    fs::write(root.join("entry.cjs"), "console.log('ok')\n").unwrap();
    cli(
        &root,
        &[
            "app",
            "record",
            ".",
            "--no-traps",
            "--",
            "node",
            "entry.cjs",
        ],
        0,
    );
    fs::create_dir(root.join("python")).unwrap();
    fs::write(root.join("python/owned"), "keep").unwrap();
    fail(".");
    assert_eq!(
        fs::read_to_string(root.join("python/owned")).unwrap(),
        "keep"
    );
    assert!(!root.join("python/.python-anything-ports").exists());
}

#[test]
fn cli_glue_exception_cannot_match_a_recorded_status_only_error() {
    if common::python().is_none() || !common::have("node") {
        return;
    }
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("door-status-only-{}", std::process::id())),
    );
    fs::write(
        root.join("cli.cjs"),
        "console.error('invalid');process.exitCode=1\n",
    )
    .unwrap();
    fs::write(
        root.join("inputs.jsonl"),
        "{\"name\":\"error\",\"args\":[\"parse\"]}\n",
    )
    .unwrap();
    fs::write(
        root.join("parse.ts"),
        "export function parse(value: string): string { return value; }\n",
    )
    .unwrap();
    cli(
        &root,
        &[
            "app",
            "record",
            ".",
            "--no-traps",
            "--stderr",
            "status-only",
            "--inputs",
            "inputs.jsonl",
            "--",
            "node",
            "cli.cjs",
        ],
        0,
    );
    json(&root, &["app", "front-door", ".", "--command", "parse"]);
    cli(
        &root,
        &["bridge", ".", "parse.ts", "--kind", "py-worker"],
        0,
    );
    let stub = json(
        &root,
        &[
            "app",
            "wire",
            ".",
            "parse-py",
            "--command",
            "parse",
            "--skip-gate",
        ],
    );
    let glue = Path::new(stub["glue"].as_str().unwrap());
    fs::write(
        glue,
        "def handle(port,command,args):\n    raise RuntimeError('broken')\n",
    )
    .unwrap();
    let args = ["app", "wire", ".", "parse-py", "--skip-gate"];
    let out = common::cli()
        .current_dir(&root)
        .args(args)
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("did not report"),
        "{out:?}"
    );
    fs::write(glue,"import sys\ndef handle(port,command,args):\n    print('different text',file=sys.stderr)\n    return 1\n").unwrap();
    let replay = json(&root, &args);
    assert_eq!(replay["replay"]["passed"], 1);
    assert_eq!(replay["replay"]["fallback"]["cases"], 0);
}

#[test]
fn lift_only_exempts_the_pinned_regexp_runtime() {
    use python_anything::py_worker::{PYJS_INIT, digest};
    let Some(py) = common::python() else { return };
    let root = common::Scratch::new(
        std::env::temp_dir().join(format!("door-runtime-{}", std::process::id())),
    );
    let dir = root.join("ports/unit/_pyjs");
    fs::create_dir_all(&dir).unwrap();
    let check = |source: &str| {
        fs::write(dir.join("__init__.py"), source).unwrap();
        Command::new(py)
            .current_dir(&root)
            .args([
                "-I",
                "-S",
                "-B",
                "-Xutf8",
                "-c",
                include_str!("../src/lift/check_app.py"),
                &digest(PYJS_INIT.replace("\r\n", "\n").as_bytes()),
            ])
            .output()
            .unwrap()
    };
    let good = check(PYJS_INIT);
    assert!(good.status.success(), "{good:?}");
    // CRLF checkout is allowed, but it must not hide an edit to the runtime.
    let windows = PYJS_INIT.replace("\r\n", "\n").replace('\n', "\r\n");
    let crlf = check(&windows);
    assert!(crlf.status.success(), "{crlf:?}");
    let edited = format!("{windows}\r\n# edited\r\n");
    for bad in [
        edited.as_str(),
        "self.exec(text)",
        "exec(text)",
        "import builtins as b; b.exec(text)",
        "import subprocess",
    ] {
        let result = check(bad);
        assert!(!result.status.success(), "{bad:.48}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("remove placeholder"),
            "{bad:.48}: {result:?}"
        );
    }
}
