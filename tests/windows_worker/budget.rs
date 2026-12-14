//! Shared Windows and Unix CLI coverage on the real TS/JS worker fixture.
//! Limits are deliberately far outside the range where noise could flip a test.
use super::{Manifest, Path, Value, common, fs, json, report, run};
use python_anything::gate_settings::{FILE, LAST_BENCH, budgets_check};

pub(super) fn check(root: &Path, selected: &Path, total: usize) {
    let dir = root.join("port");
    let m = Manifest::load(&dir).unwrap();
    let settings = dir.join(FILE);
    let saved = dir.join(LAST_BENCH);
    let gate = || budgets_check(&dir, &m).unwrap();
    let bench = |extra: &[&str], code| {
        let mut args = vec!["bench", "port", "--min-ms", "1"];
        args.extend(extra);
        report(root, &args, code, Some(selected))
    };
    let cap = "--max-slowdown";
    for bad in ["0", "-1", "NaN", "inf", "1e999", "x"] {
        assert!(bench(&[cap, bad], 2)["error"].is_object());
    }
    assert!(bench(&["--baseline", cap, "2"], 2)["error"].is_object());

    fs::write(
        &settings,
        r#"{"budgets":{"*":{"max_times_original":1e30}}}"#,
    )
    .unwrap();
    assert!(!gate().passed);
    let baseline = bench(&["--baseline"], 0);
    assert!(baseline.is_array() && !saved.exists());
    let fast = bench(&[], 0);
    let row = &fast["rows"][0];
    assert_eq!(row["cases"], total);
    assert_eq!(fast["budget"]["passed"], true, "{fast:#}");
    assert_eq!(
        fast["budget"]["exports"]["sum"]["slowdown"]
            .as_f64()
            .unwrap(),
        row["rust_ns"].as_f64().unwrap() / row["original_ns"].as_f64().unwrap()
    );
    assert!(gate().passed);
    // CLI-only limits must not alter gate policy. Conversely a loose flag
    // must not replace a stricter configured maximum.
    let slow = bench(&[cap, "1e-30"], 1);
    assert_eq!(slow["budget"]["passed"], false);
    assert!(slow["budget"]["detail"].as_str().unwrap().contains("`sum`"));
    assert!(gate().passed);
    fs::write(
        &settings,
        r#"{"budgets":{"sum":{"max_times_original":1e-30}}}"#,
    )
    .unwrap();
    assert!(!gate().passed);
    let text = run(
        common::cli().current_dir(root).args([
            "bench",
            "port",
            "--min-ms",
            "1",
            cap,
            "1e30",
            "--explain",
        ]),
        1,
    );
    assert!(
        text.contains("Python ns/call") && text.contains("over ") && text.contains("Next:"),
        "{text}"
    );
    assert!(
        !text.contains("Rust") && !text.contains("Cargo.toml"),
        "{text}"
    );

    // A stale, missing or malformed result is a gate failure, never a pass.
    fs::write(&settings, r#"{"budgets":{"sum":{"max_ms":1e30}}}"#).unwrap();
    let valid: Value = serde_json::from_slice(&fs::read(&saved).unwrap()).unwrap();
    for (key, value) in [
        ("port", json!("stale")),
        ("recording_sha256", json!("stale")),
        ("schema", json!("wrong")),
        ("rows", json!([])),
    ] {
        let mut invalid = valid.clone();
        invalid[key] = value;
        fs::write(&saved, invalid.to_string()).unwrap();
        assert!(!gate().passed);
    }
    fs::write(&saved, b"{").unwrap();
    assert!(!gate().passed);
    // Must execute fresh timings, not read the previous result.
    assert_eq!(bench(&[], 0)["budget"]["passed"], true);
    assert!(gate().passed);
    for invalid in [
        r#"{"budgets":{"sum":{"max_ms":0}}}"#,
        r#"{"budgets":{"gone":{"max_ms":3}}}"#,
        r#"{"budgets":{"sum":{"max_ms":1,"max_times_original":null}}}"#,
        r#"{"budgets":{"sum":{"max_ms":1},"sum":{"max_ms":2}}}"#,
    ] {
        fs::write(&settings, invalid).unwrap();
        assert!(!gate().passed, "{invalid}");
        assert!(bench(&[cap, "1e30"], 2)["error"].is_object());
    }
    fs::write(&settings, [0xff]).unwrap();
    assert!(!gate().passed);
    assert!(
        bench(&[], 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains(FILE)
    );
    fs::remove_file(&settings).unwrap();
    assert!(budgets_check(&dir, &m).is_none());
}

pub(super) fn wrong(root: &Path, total: usize) {
    let result = report(
        root,
        &["bench", "port", "--min-ms", "1", "--max-slowdown", "1e30"],
        1,
        None,
    );
    assert_eq!(result["rows"][0]["failing"], true);
    assert_eq!(result["budget"]["passed"], false);
    assert!(result["budget"]["exports"]["sum"].get("slowdown").is_none());

    // Every call matches in the separate one-pass replay, but the worker
    // fails during the measured pass, just after warmup. Do not charge a
    // cheap exception as the cost of the work.
    fs::write(
        root.join("port/probe_py/port.py"),
        format!("calls = 0\ndef sum(n: float, m: float) -> float:\n    global calls\n    calls += 1\n    if calls > {total}:\n        raise RuntimeError('worker failed after warmup')\n    return n + m\n"),
    ).unwrap();
    assert_eq!(report(root, &["diff", "port"], 0, None)["passed"], total);
    let failed = report(
        root,
        &["bench", "port", "--min-ms", "1", "--max-slowdown", "1e30"],
        1,
        None,
    );
    assert_eq!(failed["rows"][0]["failing"], true);
    assert_eq!(failed["budget"]["passed"], false);
}
