//! A thrown enum is an observation. A failed or missing worker reply never is.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const PACKAGE: &str = include_str!("../../tests/fixtures/lib/swift/Package.swift");
pub(super) const SUITE: Suite = Suite {
    lang: Lang::Swift,
    label: "Swift to Python",
    dir: "swift-python",
    unit: "Sources/Scores/Scores.swift",
    original: include_str!("../../tests/fixtures/lib/swift/Sources/Scores/Scores.swift"),
    inputs: include_str!("../../tests/fixtures/lib/swift/inputs.jsonl"),
    runtime: "swiftc",
    probe: &["--version"],
    good: include_str!("../../tests/fixtures/lib/swift/ports/scores.py"),
    trials: TRIALS,
    mismatch,
};

const TRIALS: &[Trial] = &[
    Trial {
        id: "zero-is-nil",
        bug: "treat zero as a missing score",
        replace: Some(("if n is None:", "if not n:")),
        expect: "diff",
    },
    Trial {
        id: "zero-limit",
        bug: "replace an explicit zero maximum with the default",
        replace: Some(("if n > limit:", "if n > (limit or 100):")),
        expect: "diff",
    },
    Trial {
        id: "wrong-case",
        bug: "throw tooHigh instead of missing",
        replace: Some((
            "raise ScoreError(\"missing\")",
            "raise ScoreError(\"tooHigh\", 0)",
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-payload",
        bug: "throw the right enum case with the limit instead of the score",
        replace: Some(("\"tooHigh\", n", "\"tooHigh\", limit")),
        expect: "diff",
    },
    Trial {
        id: "malformed-payload",
        bug: "use a boolean as the associated integer",
        replace: Some(("\"tooHigh\", n", "\"tooHigh\", True")),
        expect: "diff",
    },
    Trial {
        id: "unrelated-error",
        bug: "raise an unrelated exception with the same text",
        replace: Some((
            "raise ScoreError(\"missing\")",
            "raise ValueError(\"missing\")",
        )),
        expect: "diff",
    },
    Trial {
        id: "precision",
        bug: "round a signed integer through binary64",
        replace: Some(("return n\n", "return int(float(n))\n")),
        expect: "diff",
    },
    Trial {
        id: "wide-result",
        bug: "return one past Int.max",
        replace: Some(("return n\n", "return n + 1 if n == 2**63 - 1 else n\n")),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return False rather than zero",
        replace: Some(("return n\n", "return n if n != 0 else False\n")),
        expect: "diff",
    },
    Trial {
        id: "missing-value",
        bug: "return nothing instead of throwing missing",
        replace: Some(("raise ScoreError(\"missing\")", "return None")),
        expect: "diff",
    },
    Trial {
        id: "exit-zero",
        bug: "exit cleanly instead of replying to the call",
        replace: Some((
            "raise ScoreError(\"missing\")",
            "import os\n\n        os._exit(0)",
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "keep behavior but annotate the result as a string",
        replace: Some((") -> int:", ") -> str:")),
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
    let score = |v: &Value, case: &str| {
        v["error_type"] == "ScoreError" && v["error"] == case && v.get("failure").is_none()
    };
    let failure = |kind: &str| {
        got["failure"] == kind && got.get("ok").is_none() && got.get("error_type").is_none()
    };
    let invalid = || failure("bridge") && got["error"] == "invalid Swift Int return";
    match id {
        "zero-is-nil" => want["ok"] == 0 && score(got, "missing"),
        "zero-limit" => score(want, "tooHigh(1)") && got["ok"] == 1,
        "wrong-case" => score(want, "missing") && score(got, "tooHigh(0)"),
        "wrong-payload" => score(want, "tooHigh(101)") && score(got, "tooHigh(100)"),
        "malformed-payload" => {
            score(want, "tooHigh(101)")
                && failure("bridge")
                && got["error"] == "invalid ScoreError payload"
        }
        "unrelated-error" => {
            score(want, "missing") && failure("port") && got["error"] == "ValueError"
        }
        "precision" => {
            want["ok"] == 9_007_199_254_740_993_i64 && got["ok"] == 9_007_199_254_740_992_i64
        }
        "wide-result" => want["ok"] == i64::MAX && invalid(),
        "wrong-bool" => want["ok"] == 0 && invalid(),
        "missing-value" => score(want, "missing") && invalid(),
        "exit-zero" => score(want, "missing") && failure("exited"),
        _ => false,
    }
}

#[test]
fn only_explicit_swift_arguments_are_recorded() {
    let calls: Vec<Value> = SUITE
        .inputs
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(calls.len(), 11);
    for c in calls {
        let args = c["args"].as_array().unwrap();
        assert_eq!(args.len(), 2);
        assert!(args[0].is_i64() || args[0].is_null());
        assert!(args[1].is_i64());
    }
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let ty = if t.id == "wrong-types" { "str" } else { "int" };
        assert!(port.contains(&format!(
            "def checked_score(n: int | None, limit: int = 100) -> {ty}:"
        )));
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}

#[test]
fn a_driver_trap_is_neither_an_enum_nor_a_proven_failure_control() {
    use serde_json::json;
    let missing = json!({"error_type":"ScoreError","error":"missing"});
    let trap = json!({"error_type":"trap","error":"no result"});
    let exited = json!({"failure":"exited","error":"worker closed its pipe"});
    assert!(!mismatch("exit-zero", &missing, &trap));
    assert!(!mismatch("exit-zero", &trap, &exited));
    assert!(!mismatch("wrong-case", &missing, &exited));
    assert!(mismatch("exit-zero", &missing, &exited));
}
