//! C# binds the optional step before dispatch. Nullable is not optional;
//! checked signed overflow is an application exception, not a worker fault.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Csharp,
    label: "C# to Python",
    dir: "csharp-python",
    unit: "src/Scores.cs",
    original: include_str!("../../tests/fixtures/lib/csharp/src/Scores.cs"),
    inputs: include_str!("../../tests/fixtures/lib/csharp/inputs.jsonl"),
    runtime: "the .NET SDK (dotnet) on Unix",
    probe: &["--version"],
    good: include_str!("../../tests/fixtures/lib/csharp/ports/scores.py"),
    trials: TRIALS,
    mismatch,
};

const TRIALS: &[Trial] = &[
    Trial {
        id: "null-to-zero",
        bug: "return zero for an explicit null",
        replace: Some(("return None", "return 0")),
        expect: "diff",
    },
    Trial {
        id: "zero-to-null",
        bug: "treat a zero argument as null",
        replace: Some(("n is None", "not n")),
        expect: "diff",
    },
    Trial {
        id: "step-zero",
        bug: "apply the default step to an explicit zero",
        replace: Some(("n + step", "n + (step or 1)")),
        expect: "diff",
    },
    Trial {
        id: "positive-wrap",
        bug: "wrap positive overflow instead of raising",
        replace: Some((
            "raise OverflowError",
            "if result >= 1 << 31:\n            return result - (1 << 32)\n        raise OverflowError",
        )),
        expect: "diff",
    },
    Trial {
        id: "negative-wrap",
        bug: "wrap negative overflow instead of raising",
        replace: Some((
            "raise OverflowError",
            "if result < -(1 << 31):\n            return result + (1 << 32)\n        raise OverflowError",
        )),
        expect: "diff",
    },
    Trial {
        id: "unbounded-result",
        bug: "return an unbounded integer and rely on host narrowing",
        replace: Some(("raise OverflowError", "return result")),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return True instead of the integer one",
        replace: Some(("return result", "return True if result == 1 else result")),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return floating zero instead of the integer zero",
        replace: Some(("return result", "return 0.0 if result == 0 else result")),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "raise RuntimeError with the overflow text, not the mapped application error",
        replace: Some((
            "raise OverflowError",
            r#"raise RuntimeError("Arithmetic operation resulted in an overflow.")"#,
        )),
        expect: "diff",
    },
    Trial {
        id: "overflow-message",
        bug: "raise the intended exception type with different text",
        replace: Some((
            "raise OverflowError",
            r#"raise OverflowError("wrong message")"#,
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "return correct values with a contradictory type annotation",
        replace: Some(("-> int | None:", "-> str | None:")),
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
    let null = |row: &Value| row.get("ok").is_some_and(Value::is_null);
    let overflow = |row: &Value| {
        row["error_type"] == "System.OverflowException"
            && row["error"].is_string()
            && row.get("failure").is_none()
            && row.get("ok").is_none()
    };
    let invalid = got["failure"] == "bridge" && got["error"] == "expected a C# int? result";
    match id {
        "null-to-zero" => null(want) && got["ok"] == 0,
        "zero-to-null" => want["ok"] == 1 && null(got),
        "step-zero" => want["ok"] == 2 && got["ok"] == 3,
        "positive-wrap" => overflow(want) && got["ok"] == i32::MIN,
        "negative-wrap" => overflow(want) && got["ok"] == i32::MAX,
        "unbounded-result" => overflow(want) && invalid,
        "wrong-bool" => want["ok"] == 1 && invalid,
        "wrong-float" => want["ok"] == 0 && invalid,
        "worker-failure" => {
            overflow(want)
                && got["failure"] == "port"
                && got["error"] == "RuntimeError: Arithmetic operation resulted in an overflow."
                && got.get("ok").is_none()
        }
        "overflow-message" => {
            overflow(want)
                && overflow(got)
                && got["error"] == "wrong message"
                && got["error"] != want["error"]
        }
        _ => false,
    }
}

#[test]
fn csharp_trials_keep_host_bound_arguments() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let ty = if t.id == "wrong-types" { "str" } else { "int" };
        assert!(
            port.starts_with(&format!(
                "def add(n: int | None, step: int) -> {ty} | None:"
            )),
            "{}",
            t.id
        );
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}

#[test]
fn failure_or_absent_output_is_not_a_csharp_application_result() {
    use serde_json::json;
    let error = json!({"error_type":"System.OverflowException","error":"overflow"});
    assert!(!mismatch("zero-to-null", &json!({"ok": 1}), &json!({})));
    assert!(!mismatch(
        "overflow-message",
        &error,
        &json!({"error_type":"System.OverflowException","error":"wrong message","failure":"port"})
    ));
}
