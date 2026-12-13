//! `record` and the commands that read the recording, run next to each other: one holds the
//! recording while it works, a recording is judged by the original as it was when the drivers
//! started, and a failed `record` leaves the old recording and its settings as they were.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use python_anything::bridge::Manifest;
use python_anything::fuzz::RecordingLock;
use python_anything::harness::{self, RecordOptions};
use python_anything::recording;

const CLI: &str = env!("CARGO_BIN_EXE_python-anything");

/// A Python unit `calc.py` with `source`, bridged into `<root>/port`.
fn bridged(name: &str, source: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "python-anything-race-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("pyproject.toml"),
        "[project]\nname = \"calc\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("calc.py"), source).unwrap();
    let crate_dir = root.join("port");
    let out = Command::new(CLI)
        .arg("bridge")
        .arg(&root)
        .arg("calc.py")
        .arg("--out")
        .arg(&crate_dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    (root, crate_dir)
}

const TWICE: &str = "def twice(n: int) -> int:\n    return n * 2\n";

fn options<'a>(crate_dir: &'a Path, inputs: Option<&'a Path>) -> RecordOptions<'a> {
    RecordOptions {
        crate_dir,
        count: if inputs.is_some() { 0 } else { 2 },
        inputs,
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    }
}

/// Whether `run` is still going after up to two seconds.
fn still_waiting<T>(run: &std::thread::JoinHandle<T>) -> bool {
    for _ in 0..100 {
        if run.is_finished() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[test]
fn record_waits_while_a_fuzz_round_holds_the_recording() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("record-lock", TWICE);
    let held = RecordingLock::take(&crate_dir).unwrap();
    let dir = crate_dir.clone();
    let run = std::thread::spawn(move || harness::record(&options(&dir, None)).map(|o| o.cases));
    let waited = still_waiting(&run);
    drop(held);
    let recorded = run.join().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(waited, "record ran while another run held the recording");
    assert!(recorded.unwrap() > 0);
}

#[test]
fn diff_waits_while_a_fuzz_round_holds_the_recording() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("diff-lock", TWICE);
    harness::record(&options(&crate_dir, None)).unwrap();
    let held = RecordingLock::take(&crate_dir).unwrap();
    let dir = crate_dir.clone();
    let run = std::thread::spawn(move || {
        harness::diff(&harness::DiffOptions {
            crate_dir: &dir,
            module: None,
            ignore_key_order: false,
            node_args: &[],
            float_tolerance: None,
        })
        .map(|d| d.total)
    });
    let waited = still_waiting(&run);
    drop(held);
    let diffed = run.join().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(waited, "diff read the recording while another run held it");
    assert!(
        diffed.is_err_and(|e| format!("{e:#}").contains("no built library")),
        "the port was never built"
    );
}

#[test]
fn an_original_edited_while_record_runs_is_stale() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged(
        "edit-during",
        "import pathlib\n\nMARK = '#' + ' edited'\n\n\ndef twice(n: int) -> int:\n    \
         p = pathlib.Path(__file__)\n    t = p.read_text()\n    if MARK not in t:\n        \
         p.write_text(t + MARK + '\\n')\n    return n * 2\n",
    );
    harness::record(&options(&crate_dir, None)).unwrap();
    let edited = std::fs::read_to_string(root.join("calc.py")).unwrap();
    let manifest = Manifest::load(&crate_dir).unwrap();
    let v = recording::verify(&crate_dir, &manifest, Default::default());
    std::fs::remove_dir_all(&root).unwrap();
    assert!(edited.ends_with("# edited\n"), "the original edited itself");
    assert!(
        v.problems
            .iter()
            .any(|p| p.contains("changed since it was recorded")),
        "a recording of the version before the edit is trusted: {:?}",
        v.problems
    );
}

#[test]
fn an_input_that_ends_the_original_is_dropped_and_each_call_has_its_own_allowance() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged(
        "ended",
        "import os\n\n\ndef twice(n: int) -> int:\n    if n < 0:\n        os._exit(3)\n    return n * 2\n",
    );
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        "{\"fn\": \"twice\", \"args\": [1]}\n{\"fn\": \"twice\", \"args\": [-1]}\n{\"fn\": \"twice\", \"args\": [2]}\n",
    )
    .unwrap();
    let allowed = harness::record_allowing_dropped(&options(&crate_dir, Some(&inputs)), 1);
    let kept = std::fs::read_to_string(crate_dir.join(harness::CASES)).unwrap_or_default();
    let next = harness::record(&options(&crate_dir, Some(&inputs)));
    let after = std::fs::read_to_string(crate_dir.join(harness::CASES)).unwrap_or_default();
    std::fs::remove_dir_all(&root).unwrap();
    let allowed = allowed.unwrap();
    assert_eq!(
        allowed.cases, 2,
        "the inputs after the one that ended are recorded"
    );
    assert_eq!(allowed.dropped.len(), 1);
    let err = format!("{:#}", next.unwrap_err());
    assert!(
        err.contains("--allow-dropped"),
        "the next call does not inherit the allowance: {err}"
    );
    assert_eq!(after, kept, "the failed record keeps the recording");
}

#[test]
fn record_refuses_an_original_that_is_not_there() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("missing", TWICE);
    std::fs::remove_file(root.join("calc.py")).unwrap();
    let err = harness::record(&options(&crate_dir, None)).map(|o| o.cases);
    let wrote = crate_dir.join(harness::CASES).exists();
    std::fs::remove_dir_all(&root).unwrap();
    let err = format!("{:#}", err.unwrap_err());
    assert!(err.contains("calc.py is not at"), "{err}");
    assert!(!wrote);
}

#[test]
fn a_python_recording_replaces_the_file_whole() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("publish", TWICE);
    harness::record(&options(&crate_dir, None)).unwrap();
    let cases = crate_dir.join(harness::CASES);
    let first = std::fs::read_to_string(&cases).unwrap();
    let link = root.join("first.jsonl");
    std::fs::hard_link(&cases, &link).unwrap();
    let mut more = options(&crate_dir, None);
    more.count = 5;
    harness::record(&more).unwrap();
    let linked = std::fs::read_to_string(&link).unwrap();
    let now = std::fs::read_to_string(&cases).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert_ne!(now, first);
    assert_eq!(
        linked, first,
        "the new recording is a new file put in place, never the old one cut and rewritten"
    );
}

#[test]
fn a_failed_record_puts_its_settings_back() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("settings", TWICE);
    let manifest = std::fs::read(crate_dir.join(python_anything::bridge::MANIFEST)).unwrap();
    let out = Command::new(CLI)
        .arg("record")
        .arg(&crate_dir)
        .args(["--float-tolerance", "1e-9", "--pin-clock", "--inputs"])
        .arg(root.join("no-such-inputs.jsonl"))
        .output()
        .unwrap();
    let after = std::fs::read(crate_dir.join(python_anything::bridge::MANIFEST)).unwrap();
    let pinned = crate_dir.join(python_anything::pin::FILE).exists();
    let helper = crate_dir.join(python_anything::pin::HELPER).exists();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&after),
        String::from_utf8_lossy(&manifest)
    );
    assert!(!pinned, "the pin a failed record asked for stays off");
    assert!(!helper, "the helper a failed record wrote is left behind");
}

#[test]
fn record_waits_for_the_recording_before_it_changes_the_settings() {
    if !common::have("python3") {
        return;
    }
    let (root, crate_dir) = bridged("settings-lock", TWICE);
    let path = crate_dir.join(python_anything::bridge::MANIFEST);
    let manifest = std::fs::read_to_string(&path).unwrap();
    let held = RecordingLock::take(&crate_dir).unwrap();
    let mut record = Command::new(CLI)
        .arg("record")
        .arg(&crate_dir)
        .args(["--float-tolerance", "1e-9", "--inputs"])
        .arg(root.join("no-such-inputs.jsonl"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let during = std::fs::read_to_string(&path).unwrap();
    drop(held);
    let status = record.wait().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(!status.success());
    assert_eq!(
        during, manifest,
        "record changed the settings while another run held the recording"
    );
}

#[test]
fn json_after_the_test_command_is_not_ours() {
    let out = Command::new(CLI)
        .args([
            "record",
            "no-such-crate-dir",
            "--from-tests",
            "--",
            "node",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).trim().is_empty(),
        "the error is text on stderr, not JSON on stdout: {out:?}"
    );
}
