//! Whole-app error text: a case that fails only on the wording of its error says so, with the
//! exit code or status that matched and what to do next, and `app record --stderr status-only`
//! (CLIs) or `--error-bodies status-only` (servers) saves the looser comparison. Line endings,
//! JSON written differently and the repository's own path are named or kept out of the cases.

mod common;

use std::path::Path;

use common::{Scratch, cli};

fn scratch(name: &str) -> Scratch {
    Scratch::new(std::env::temp_dir().join(format!(
        "python-anything-error-text-{name}-{}",
        std::process::id()
    )))
}

fn write(repo: &Path, name: &str, text: &str) {
    std::fs::write(repo.join(name), text).unwrap();
}

/// `python-anything <args>` run in `repo`: whether it succeeded, and what it printed.
fn run(repo: &Path, args: &[&str]) -> (bool, String) {
    let out = cli().args(args).current_dir(repo).output().unwrap();
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn report(repo: &Path) -> String {
    std::fs::read_to_string(repo.join("rust/app-cases/replay-report.md")).unwrap()
}

const CLI_ORIGINAL: &str = r#"case "$1" in
  ''|*[!0-9]*) echo "usage: tool N" >&2; echo "tool: error: argument N: invalid int value: '$1'" >&2; exit 2;;
esac
echo $(( $1 * 2 ))
"#;

const CLI_PORT: &str = r#"case "$1" in
  ''|*[!0-9]*) echo "error: invalid value '$1' for <N>: invalid digit found in string" >&2; exit 2;;
esac
echo $(( $1 * 2 ))
"#;

const CLI_SILENT: &str = r#"case "$1" in
  ''|*[!0-9]*) exit 2;;
esac
echo $(( $1 * 2 ))
"#;

#[test]
fn a_cli_that_fails_only_on_its_error_text_says_so_and_status_only_is_saved() {
    let repo = scratch("cli");
    write(&repo, "orig.sh", CLI_ORIGINAL);
    write(&repo, "port.sh", CLI_PORT);
    write(&repo, "silent.sh", CLI_SILENT);
    write(
        &repo,
        "inputs.jsonl",
        "{\"name\":\"ok\",\"args\":[\"21\"]}\n{\"name\":\"bad\",\"args\":[\"abc\"]}\n",
    );
    let record = |extra: &[&str]| {
        let mut args = vec![
            "app",
            "record",
            ".",
            "--inputs",
            "inputs.jsonl",
            "--no-traps",
        ];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--", "sh", "orig.sh"]);
        let (ok, out) = run(&repo, &args);
        assert!(ok, "{out}");
        out
    };
    record(&[]);

    // Strict by default: the wording fails the case, and the output says why and what to do.
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", "sh port.sh"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("- bad: stderr (text, error message; exit code 2 matches)"),
        "{out}"
    );
    assert!(
        out.contains("1 case fails only on its error text: the exit code, standard output and files match. If the wording is part of the contract, print the original's text (see the report); if not, record with --stderr status-only."),
        "{out}"
    );
    let text = report(&repo);
    assert!(
        text.contains("The exit code (2) and standard output match; only standard error differs."),
        "{text}"
    );

    // The opt-in is saved, and a later record without the flag keeps it.
    let out = record(&["--stderr", "status-only"]);
    assert!(
        out.contains("Saved: when a case fails with the original's exit code"),
        "{out}"
    );
    let config = std::fs::read_to_string(repo.join("rust/app-cases/python-anything.json")).unwrap();
    assert!(config.contains("\"stderr\": \"status-only\""), "{config}");
    record(&[]);
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", "sh port.sh"]);
    assert!(ok, "{out}");

    // Status-only still asks for error text where the original printed some.
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", "sh silent.sh"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains(
            "- bad: stderr (lines missing, error text on one side only; exit code 2 matches)"
        ),
        "{out}"
    );
    assert!(!out.contains("record with --stderr status-only"), "{out}");

    // `--stderr exact` goes back to byte for byte.
    record(&["--stderr", "exact"]);
    let config = std::fs::read_to_string(repo.join("rust/app-cases/python-anything.json")).unwrap();
    assert!(!config.contains("\"stderr\""), "{config}");
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", "sh port.sh"]);
    assert!(!ok, "{out}");

    // A setting for the other kind of app is not saved, and says so.
    let out = record(&["--error-bodies", "status-only"]);
    assert!(
        out.contains(
            "--error-bodies applies to a server, and this recording is a CLI's, so it was not saved"
        ),
        "{out}"
    );
}

const SHAPES_ORIGINAL: &str = r#"case "$1" in
  crlf) printf 'total: 3\r\nitems: a b c\r\n';;
  json) echo '{"id": 7, "ok": true}';;
  where) echo "Traceback: $0, line 9" >&2; exit 3;;
esac
"#;

const SHAPES_PORT: &str = r#"case "$1" in
  crlf) printf 'total: 3\nitems: a b c\n';;
  json) echo '{"ok":true,"id":7}';;
  where) echo "Traceback: $0, line 9" >&2; exit 3;;
esac
"#;

#[test]
fn line_endings_json_formatting_and_the_repository_path_are_named_or_kept_out() {
    let repo = scratch("shapes");
    write(&repo, "orig.sh", SHAPES_ORIGINAL);
    write(&repo, "port.sh", SHAPES_PORT);
    write(
        &repo,
        "inputs.jsonl",
        "{\"name\":\"crlf\",\"args\":[\"crlf\"]}\n{\"name\":\"json\",\"args\":[\"json\"]}\n{\"name\":\"where\",\"args\":[\"where\"]}\n",
    );
    let record = |extra: &[&str]| {
        let mut args = vec![
            "app",
            "record",
            ".",
            "--inputs",
            "inputs.jsonl",
            "--no-traps",
        ];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--", "sh", "orig.sh"]);
        let (ok, out) = run(&repo, &args);
        assert!(ok, "{out}");
    };
    record(&[]);

    // The original's own path is recorded as `[REPO]`, so the recording moves with the repository.
    let cases = repo.join("rust/app-cases");
    let stderr = std::fs::read_to_string(cases.join("where.stderr")).unwrap();
    assert_eq!(stderr, "Traceback: [REPO]/orig.sh, line 9\n");
    let moved = scratch("shapes-moved");
    for name in ["orig.sh", "port.sh", "inputs.jsonl"] {
        std::fs::copy(repo.join(name), moved.join(name)).unwrap();
    }
    let moved_cases = moved.join("rust/app-cases");
    std::fs::create_dir_all(&moved_cases).unwrap();
    for entry in std::fs::read_dir(&cases).unwrap().flatten() {
        std::fs::copy(entry.path(), moved_cases.join(entry.file_name())).unwrap();
    }
    let (ok, out) = run(&moved, &["app", "replay", "."]);
    assert!(ok, "{out}");

    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", "sh port.sh"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("- crlf: stdout (text, line endings: expected CRLF, got LF)"),
        "{out}"
    );
    assert!(out.contains("- json: stdout (formatting)"), "{out}");
    let text = report(&repo);
    assert!(
        text.contains("- total: 3\u{240d}\n") && text.contains("+ total: 3\n"),
        "{text}"
    );
    assert!(
        text.contains("Same JSON value, written differently (spacing, key order or final newline). If formatting is not part of the contract, record with --normalize key-order."),
        "{text}"
    );

    // `--normalize json` is `key-order` under another name.
    record(&["--normalize", "json"]);
    let config = std::fs::read_to_string(cases.join("python-anything.json")).unwrap();
    assert!(config.contains("\"key-order\""), "{config}");
    let (_, out) = run(&repo, &["app", "replay", ".", "--build", "sh port.sh"]);
    assert!(!out.contains("- json:"), "{out}");
}

const SERVER: &str = r#"import json, os, sys
from http.server import BaseHTTPRequestHandler, HTTPServer
PORT = len(sys.argv) > 1
class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def reply(self, code, ctype, body):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        if self.path.startswith("/items/"):
            raw = self.path[len("/items/"):]
            if not raw.isdigit():
                text = "id is not a number" if PORT else "invalid id: must be an integer"
                ctype = "application/json" if PORT else "application/json; charset=utf-8"
                return self.reply(400, ctype, json.dumps({"error": text}).encode())
            return self.reply(200, "application/json; charset=utf-8", json.dumps({"id": int(raw)}).encode())
        page = b"Not Found" if PORT else b"<html><body><h1>404 Not Found</h1></body></html>\n"
        self.reply(404, "text/html; charset=utf-8", page)
HTTPServer(("127.0.0.1", int(os.environ["PORT"])), H).serve_forever()
"#;

#[test]
fn a_server_that_fails_only_on_its_error_bodies_says_so_and_status_only_is_saved() {
    let Some(python) = common::python() else {
        return;
    };
    let repo = scratch("server");
    write(&repo, "server.py", SERVER);
    write(
        &repo,
        "inputs.jsonl",
        "{\"name\":\"ok\",\"path\":\"/items/7\"}\n{\"name\":\"bad\",\"path\":\"/items/abc\"}\n",
    );
    let record = |extra: &[&str]| {
        let mut args = vec!["app", "record", ".", "--http", "--inputs", "inputs.jsonl"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--", python, "server.py"]);
        let (ok, out) = run(&repo, &args);
        assert!(ok, "{out}");
    };
    record(&[]);
    let build = format!("{python} server.py port");

    // `application/json` and `application/json; charset=utf-8` are the same media type, so only
    // the wording fails, and the unknown-route trap is named in the report.
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", &build]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("- bad: body $.error (value, error message; status 400 matches)"),
        "{out}"
    );
    assert!(!out.contains("header content-type"), "{out}");
    assert!(
        out.contains("fail only on their error body: the status and headers match.")
            && out.contains("if not, record with --error-bodies status-only."),
        "{out}"
    );
    let text = report(&repo);
    assert!(
        text.contains("The status (400) and headers match; only the body differs."),
        "{text}"
    );
    assert!(
        text.contains("This is the unknown-route trap: the original's framework 404 page."),
        "{text}"
    );

    record(&["--error-bodies", "status-only"]);
    let (ok, out) = run(&repo, &["app", "replay", ".", "--build", &build]);
    assert!(ok, "{out}");
}
