//! Two independent Python implementations. Record only the original; plant bugs
//! only in the candidate, including exceptions that print identically.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::{Value, json};

pub(super) static SUITE: Suite = Suite {
    lang: Lang::Python,
    label: "Python to Python",
    dir: "python-source",
    unit: "measure.py",
    original: ORIGINAL,
    inputs: INPUTS,
    runtime: "Python 3.10+",
    probe: &[
        "-I",
        "-S",
        "-c",
        "import sys; sys.exit(sys.version_info < (3, 10))",
    ],
    good: GOOD,
    trials: TRIALS,
    mismatch,
};

// Subtraction can leave the signed 64-bit domain, even for valid inputs.
// Make that an observable application error, including on held-out calls.
const ORIGINAL: &str = r#"def difference(left: int | None, right: int) -> int | None:
    if left is None:
        return None
    delta = left - right
    if delta < -(1 << 63) or delta >= 1 << 63:
        raise ValueError(1)
    return delta


def orient(values: list[int], backward: bool) -> list[int]:
    return values[::-1] if backward else values[:]


def reflect(value: float) -> float:
    return -value
"#;

const GOOD: &str = r#"def difference(left: int | None, right: int) -> int | None:
    if left is None:
        return None
    result = left + (-right)
    if not -(2**63) <= result < 2**63:
        raise ValueError(1)
    return result


def orient(values: list[int], backward: bool) -> list[int]:
    if backward:
        return list(reversed(values))
    return list(values)


def reflect(value: float) -> float:
    return -1.0 * value
"#;

const INPUTS: &str = r#"{"fn":"difference","args":[9,2]}
{"fn":"difference","args":[0,0]}
{"fn":"difference","args":[null,1]}
{"fn":"difference","args":[9007199254740993,0]}
{"fn":"difference","args":[9223372036854775807,-1]}
{"fn":"difference","args":[-9223372036854775808,1]}
{"fn":"orient","args":[[4,-2,4,7],true]}
{"fn":"orient","args":[[4,-2,4,7],false]}
{"fn":"orient","args":[[],true]}
{"fn":"reflect","args":[0.0]}
{"fn":"reflect","args":[-0.0]}
{"fn":"reflect","args":[-1.25]}
"#;

const TRIALS: &[Trial] = &[
    Trial {
        id: "py-source-swapped",
        bug: "subtract in the opposite order",
        replace: Some(("left + (-right)", "right - left")),
        expect: "diff",
    },
    Trial {
        id: "py-source-precision",
        bug: "round a signed integer through a float",
        replace: Some(("return result", "return int(float(result))")),
        expect: "diff",
    },
    Trial {
        id: "py-source-zero",
        bug: "treat zero as None",
        replace: Some(("left is None", "not left")),
        expect: "diff",
    },
    Trial {
        id: "py-source-order",
        bug: "ignore the request to reverse a list",
        replace: Some(("list(reversed(values))", "list(values)")),
        expect: "diff",
    },
    Trial {
        id: "py-source-signed-zero",
        bug: "lose the sign of negative zero",
        replace: Some(("-1.0 * value", "0.0 - value")),
        expect: "diff",
    },
    Trial {
        id: "py-source-exception",
        bug: "raise a different exception class with the same arguments",
        replace: Some(("ValueError(1)", "TypeError(1)")),
        expect: "diff",
    },
    Trial {
        id: "py-source-args",
        bug: "stringify the exception argument without changing its message",
        replace: Some(("ValueError(1)", r#"ValueError("1")"#)),
        expect: "diff",
    },
    Trial {
        id: "py-source-wrong-types",
        bug: "keep all results but annotate integers as strings",
        replace: Some(("-> int | None:", "-> str | None:")),
        expect: "gate: types",
    },
    Trial {
        id: "py-source-good",
        bug: "independent Python port (must pass)",
        replace: None,
        expect: "gate passed",
    },
];

fn mismatch(id: &str, want: &Value, got: &Value) -> bool {
    let exception = |name: &str, arg: Value| json!({"error": format!("{name}: 1"), "exception": name, "exception_args": [arg]});
    match id {
        "py-source-swapped" => *want == json!({"ok": 7}) && *got == json!({"ok": -7}),
        "py-source-precision" => {
            *want == json!({"ok": 9_007_199_254_740_993_i64})
                && *got == json!({"ok": 9_007_199_254_740_992_i64})
        }
        "py-source-zero" => *want == json!({"ok": 0}) && *got == json!({"ok": null}),
        "py-source-order" => {
            *want == json!({"ok": [7, 4, -2, 4]}) && *got == json!({"ok": [4, -2, 4, 7]})
        }
        "py-source-signed-zero" => {
            let bits = |v: &Value| v["ok"].as_f64().map(f64::to_bits);
            *want == json!({"ok": -0.0})
                && *got == json!({"ok": 0.0})
                && bits(want) == Some((-0.0_f64).to_bits())
                && bits(got) == Some(0.0_f64.to_bits())
        }
        "py-source-exception" => {
            *want == exception("ValueError", json!(1)) && *got == exception("TypeError", json!(1))
        }
        "py-source-args" => {
            *want == exception("ValueError", json!(1))
                && *got == exception("ValueError", json!("1"))
        }
        _ => false,
    }
}

#[test]
fn only_the_good_trial_leaves_the_independent_port_intact() {
    assert_ne!(SUITE.original, SUITE.good);
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        assert_eq!(port == SUITE.good, t.id == "py-source-good", "{}", t.id);
    }
}

#[test]
fn missing_replies_and_worker_failures_are_not_application_results() {
    assert!(!mismatch("py-source-zero", &json!({"ok": 0}), &json!({})));
    let original = json!({"error":"ValueError: 1", "exception":"ValueError", "exception_args":[1]});
    let mut wrong =
        json!({"error":"ValueError: 1", "exception":"ValueError", "exception_args":["1"]});
    assert!(mismatch("py-source-args", &original, &wrong));
    wrong["failure"] = json!("bridge");
    assert!(!mismatch("py-source-args", &original, &wrong));
}

#[test]
fn signed_zero_requires_a_real_sign_change() {
    let minus = json!({"ok": -0.0});
    assert!(mismatch(
        "py-source-signed-zero",
        &minus,
        &json!({"ok": 0.0})
    ));
    assert!(!mismatch("py-source-signed-zero", &minus, &minus));
    assert!(!mismatch(
        "py-source-signed-zero",
        &minus,
        &json!({"ok": 0})
    ));
}
