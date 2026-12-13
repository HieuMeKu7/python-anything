//! Go returns error as the final slot; the other results remain observable.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::{Value, json};

pub(super) const MODULE: &str = include_str!("../../tests/fixtures/lib/go/go.mod");
pub(super) const SUITE: Suite = Suite {
    lang: Lang::Go,
    label: "Go to Python",
    dir: "go-python",
    unit: "arithmetic/arithmetic.go",
    original: include_str!("../../tests/fixtures/lib/go/arithmetic/arithmetic.go"),
    inputs: include_str!("../../tests/fixtures/lib/go/inputs.jsonl"),
    runtime: "Go 1.21+ on Unix",
    probe: &["version"],
    good: include_str!("../../tests/fixtures/lib/go/ports/arithmetic.py"),
    trials: TRIALS,
    mismatch,
};

const TRIALS: &[Trial] = &[
    Trial {
        id: "integer-precision",
        bug: "round a signed int64 through a float",
        replace: Some(("abs(x) // abs(y)", "int(abs(x) / abs(y))")),
        expect: "diff",
    },
    Trial {
        id: "floor-division",
        bug: "floor a negative quotient rather than truncating toward zero",
        replace: Some(("q = -q", "q = x // y")),
        expect: "diff",
    },
    Trial {
        id: "integer-overflow",
        bug: "return 2**63 at the minimum int64 divided by minus one",
        replace: Some(("return x, 0, None", "return -x, 0, None")),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return a float in an int64 slot",
        replace: Some(("return q, x - q", "return float(q), x - q")),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return a Boolean in an int64 slot",
        replace: Some(("return q, x - q", "return bool(q), x - q")),
        expect: "diff",
    },
    Trial {
        id: "wrong-arity",
        bug: "drop a result from a Go tuple",
        replace: Some(("return q, x - q * y, None", "return q, None")),
        expect: "diff",
    },
    Trial {
        id: "zeroed-partial",
        bug: "clear both value slots when returning a non-nil error",
        replace: Some((
            r#"return total, groups, "ErrNegative""#,
            r#"return 0, 0, "ErrNegative""#,
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-sentinel",
        bug: "return another sentinel with exactly the same message",
        replace: Some((r#""ErrZero""#, r#""ErrNoGroups""#)),
        expect: "diff",
    },
    Trial {
        id: "error-text",
        bug: "return the error message rather than the sentinel name",
        replace: Some((r#""ErrZero""#, r#""division by zero""#)),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "raise a Python exception in place of a Go error return",
        replace: Some((
            r#"return 0, 0, "ErrZero""#,
            r#"raise RuntimeError("division by zero")"#,
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "preserve every return value but annotate the tuple as a string",
        replace: Some((
            "groups: int) -> tuple[int, int, str | None]",
            "groups: int) -> str",
        )),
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
    let error = |row: &Value, name: &str| {
        row["sentinel"] == name
            && row["go_error"]["is"] == json!([name])
            && row["go_error"]["type"] == "*errors.errorString"
    };
    let zero = error(want, "ErrZero") && want["error"] == "division by zero";
    let bridge = got["failure"] == "bridge";
    match id {
        "integer-precision" => {
            want["ok"] == json!([9_007_199_254_740_993_i64, 0])
                && got["ok"] == json!([9_007_199_254_740_992_i64, 1])
        }
        "floor-division" => want["ok"] == json!([-2, -1]) && got["ok"] == json!([-3, 2]),
        "integer-overflow" => bridge && want["ok"] == json!([i64::MIN, 0]),
        "wrong-float" | "wrong-bool" => {
            bridge
                && want["ok"] == json!([-2, -1])
                && got["panic"] == "expected signed int64 results"
        }
        "wrong-arity" => {
            bridge && want["ok"] == json!([-2, -1]) && got["panic"] == "wrong Go return tuple arity"
        }
        "zeroed-partial" => {
            error(want, "ErrNegative")
                && error(got, "ErrNegative")
                && want["error"] == got["error"]
                && want["partial"] == json!([17, -3])
                && got["partial"] == json!([0, 0])
        }
        "wrong-sentinel" => {
            zero && error(got, "ErrNoGroups")
                && got["error"] == want["error"]
                && got["partial"] == want["partial"]
        }
        "error-text" => {
            zero && bridge && got["panic"] == "expected None or a declared Go sentinel name"
        }
        "worker-failure" => zero && got["failure"] == "port",
        _ => false,
    }
}

#[test]
fn planted_go_ports_keep_the_bound_int64_arguments() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let triple = "tuple[int, int, str | None]";
        let split = if t.id == "wrong-types" { "str" } else { triple };
        assert!(
            port.contains(&format!("def div_mod(x: int, y: int) -> {triple}:")),
            "{}",
            t.id
        );
        assert!(
            port.contains(&format!("def split(total: int, groups: int) -> {split}:")),
            "{}",
            t.id
        );
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}
