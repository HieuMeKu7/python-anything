//! Kotlin's nullable Int is a boxed signed 32-bit result, not a JS optional.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Kotlin,
    label: "Kotlin to Python",
    dir: "kotlin-python",
    unit: "units/IntStep.kt",
    original: include_str!("../../tests/fixtures/lib/kotlin/units/IntStep.kt"),
    inputs: include_str!("../../tests/fixtures/lib/kotlin/inputs.jsonl"),
    runtime: "kotlinc and JDK 17+ (java and javac) on Unix",
    probe: &["-version"],
    good: include_str!("../../tests/fixtures/lib/kotlin/ports/int_step.py"),
    trials: TRIALS,
    mismatch,
};

const WRAPPED: &str = "(value + 1 + 2**31) % 2**32 - 2**31";
const TRIALS: &[Trial] = &[
    Trial {
        id: "null-to-zero",
        bug: "substitute zero for an explicit null",
        replace: Some(("return None", "return 0")),
        expect: "diff",
    },
    Trial {
        id: "zero-to-null",
        bug: "confuse a zero argument with null",
        replace: Some(("value is None", "not value")),
        expect: "diff",
    },
    Trial {
        id: "saturating-add",
        bug: "clamp Int.MAX_VALUE instead of wrapping to Int.MIN_VALUE",
        replace: Some((WRAPPED, "min(value + 1, 2**31 - 1)")),
        expect: "diff",
    },
    Trial {
        id: "integer-overflow",
        bug: "return an unbounded integer and rely on the bridge to wrap it",
        replace: Some((WRAPPED, "value + 1")),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return False instead of the integer zero",
        replace: Some((
            WRAPPED,
            "False if value == -1 else (value + 1 + 2**31) % 2**32 - 2**31",
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return floating zero instead of the integer zero",
        replace: Some((
            WRAPPED,
            "0.0 if value == -1 else (value + 1 + 2**31) % 2**32 - 2**31",
        )),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "raise a Python exception instead of returning null",
        replace: Some(("return None", r#"raise ValueError("not a valid value")"#)),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "return all right answers with an incorrect nullable result annotation",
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
    // Value indexing alone would equate a missing reply with a real null.
    let null = |row: &Value| row.get("ok").is_some_and(Value::is_null);
    let invalid = got["failure"] == "bridge" && got["error"] == "invalid Kotlin Int? return";
    match id {
        "null-to-zero" => null(want) && got["ok"] == 0,
        "zero-to-null" => want["ok"] == 1 && null(got),
        "saturating-add" => want["ok"] == i32::MIN && got["ok"] == i32::MAX,
        "integer-overflow" => want["ok"] == i32::MIN && invalid,
        "wrong-bool" | "wrong-float" => want["ok"] == 0 && invalid,
        "worker-failure" => {
            null(want)
                && got["failure"] == "port"
                && got["error"] == "ValueError: not a valid value"
                && got.get("ok").is_none()
        }
        _ => false,
    }
}

#[test]
fn kotlin_trials_keep_one_required_but_nullable_argument() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let ty = if t.id == "wrong-types" { "str" } else { "int" };
        assert!(
            port.starts_with(&format!("def increment(value: int | None) -> {ty} | None:")),
            "{}",
            t.id
        );
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}

#[test]
fn a_missing_result_is_not_a_kotlin_null() {
    use serde_json::json;
    assert!(!mismatch("zero-to-null", &json!({"ok":1}), &json!({})));
    assert!(!mismatch("null-to-zero", &json!({}), &json!({"ok":0})));
}
