//! A list of success-stream items, not the flattened value seen in an assignment.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::{Value, json};

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Powershell,
    label: "PowerShell to Python",
    dir: "powershell-python",
    unit: "lib/Labels.ps1",
    original: include_str!("../../tests/fixtures/lib/powershell/lib/Labels.ps1"),
    inputs: include_str!("../../tests/fixtures/lib/powershell/inputs.jsonl"),
    runtime: "PowerShell 7.4+ on Unix",
    probe: &[
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "if ($IsWindows -or $PSVersionTable.PSVersion -lt [version]'7.4') { exit 1 }",
    ],
    good: include_str!("../../tests/fixtures/lib/powershell/ports/labels.py"),
    trials: TRIALS,
    mismatch,
};

const TRIALS: &[Trial] = &[
    Trial {
        id: "silence-as-null",
        bug: "emit a single null instead of no output",
        replace: Some(("return []", "return [None]")),
        expect: "diff",
    },
    Trial {
        id: "null-as-silence",
        bug: "drop the lone null emission",
        replace: Some(("return [None]", "return []")),
        expect: "diff",
    },
    Trial {
        id: "unrolled-array",
        bug: "flatten one non-enumerated array into two emissions",
        replace: Some(("return [[1, 2]]", "return [1, 2]")),
        expect: "diff",
    },
    Trial {
        id: "boxed-stream",
        bug: "box two emissions as a single array",
        replace: Some(("return [1, 2]", "return [[1, 2]]")),
        expect: "diff",
    },
    Trial {
        id: "wrong-switch",
        bug: "invert a switch",
        replace: Some(("if upper:", "if not upper:")),
        expect: "diff",
    },
    Trial {
        id: "wrong-case",
        bug: "use case-sensitive equality for PowerShell -eq",
        replace: Some(("name.lower()", "name")),
        expect: "diff",
    },
    Trial {
        id: "key-order",
        bug: "reorder PSCustomObject properties",
        replace: Some((r#""i": i, "text": shown"#, r#""text": shown, "i": i"#)),
        expect: "diff",
    },
    Trial {
        id: "wrong-error-message",
        bug: "raise the intended exception with the wrong message",
        replace: Some((r#""negative count""#, r#""bad count""#)),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "worker failure in place of an intended exception",
        replace: Some((
            r#"raise ValueError("negative count")"#,
            r#"raise RuntimeError("negative count")"#,
        )),
        expect: "diff",
    },
    Trial {
        id: "no-result",
        bug: "return None rather than raising the intended exception",
        replace: Some((r#"raise ValueError("negative count")"#, "return None")),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "return a pipeline with a false return annotation",
        replace: Some(("mode: int) -> list[object]", "mode: int) -> str")),
        expect: "gate: types",
    },
    Trial {
        id: "good-port",
        bug: "correct port (must pass)",
        replace: None,
        expect: "gate passed",
    },
];

fn mismatch(id: &str, want: &Value, got: &Value) -> bool {
    let (a, b) = (&want["ps_stream"], &got["ps_stream"]);
    // Require the *same* scalar projection, not just a mismatch somewhere.
    let only_stream = |flat: Value, before: Value, after: Value| {
        want.get("ok") == Some(&flat)
            && got.get("ok") == Some(&flat)
            && want.get("ps_stream") == Some(&before)
            && got.get("ps_stream") == Some(&after)
            && got.get("failure").is_none()
    };
    let intended = want["error_type"] == "System.InvalidOperationException"
        && want["error"] == "negative count";
    match id {
        "silence-as-null" => only_stream(Value::Null, json!([]), json!([null])),
        "null-as-silence" => only_stream(Value::Null, json!([null]), json!([])),
        "unrolled-array" => only_stream(json!([1, 2]), json!([[1, 2]]), json!([1, 2])),
        "boxed-stream" => only_stream(json!([1, 2]), json!([1, 2]), json!([[1, 2]])),
        "wrong-switch" => a[0]["text"] == "ALPHA" && b[0]["text"] == "Alpha",
        "wrong-case" => {
            a[0]["text"] == "aLpHa" && a[0]["matched"] == true && b[0]["matched"] == false
        }
        "key-order" => {
            let order = |item: &Value, keys: [&str; 3]| {
                item.as_object()
                    .is_some_and(|o| o.keys().map(String::as_str).eq(keys))
            };
            a == b
                && order(&a[0], ["i", "text", "matched"])
                && order(&b[0], ["text", "i", "matched"])
        }
        "wrong-error-message" => {
            intended
                && got["error_type"] == want["error_type"]
                && got["error"] == "bad count"
                && got.get("failure").is_none()
        }
        "worker-failure" => intended && got["failure"] == "port",
        "no-result" => intended && got["failure"] == "bridge",
        _ => false,
    }
}

#[test]
fn planted_powershell_ports_preserve_bound_arguments() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let hint = if t.id == "wrong-types" {
            "str"
        } else {
            "list[object]"
        };
        assert!(
            port.contains(
                "def get_label_stream(name: str, upper: bool, count: int) -> list[object]:"
            ),
            "{}",
            t.id
        );
        assert!(
            port.contains(&format!("def get_distinct_stream(mode: int) -> {hint}:")),
            "{}",
            t.id
        );
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}
