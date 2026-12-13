//! Ruby module functions. Record in Ruby; change only the Python port.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Ruby,
    label: "Ruby to Python",
    dir: "ruby-python",
    unit: "lib/arithmetic.rb",
    original: include_str!("../../tests/fixtures/lib/ruby/lib/arithmetic.rb"),
    inputs: include_str!("../../tests/fixtures/lib/ruby/inputs.jsonl"),
    runtime: "ruby 3+",
    probe: &["-e", "exit(RUBY_VERSION.to_i >= 3 ? 0 : 1)"],
    good: GOOD,
    trials: TRIALS,
    mismatch,
};

const GOOD: &str = include_str!("../../tests/fixtures/lib/ruby/ports/arithmetic.py");

const TRIALS: &[Trial] = &[
    Trial {
        id: "wrong-return",
        bug: "add one to the result",
        replace: Some(("* scale", "* scale + 1")),
        expect: "diff",
    },
    Trial {
        id: "integer-precision",
        bug: "round a signed integer through a float",
        replace: Some(("return (value", "return (int(float(value))")),
        expect: "diff",
    },
    Trial {
        id: "wrong-error-message",
        bug: "raise the right class with the wrong message",
        replace: Some(("scale must be positive", "bad scale")),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "worker failure instead of an intentional ArgumentError",
        replace: Some(("ValueError", "RuntimeError")),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "replay correctly with a false return annotation",
        replace: Some(("-> int:", "-> str:")),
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
    match id {
        "wrong-return" => want["ok"] == 25 && got["ok"] == 26,
        "integer-precision" => {
            want["ok"] == 18_014_398_509_481_997_i64 && got["ok"] == 18_014_398_509_481_995_i64
        }
        "wrong-error-message" => {
            want["error_type"] == "ArgumentError"
                && got["error_type"] == "ArgumentError"
                && got["error"] == "bad scale"
                && got.get("failure").is_none()
        }
        "worker-failure" => want["error_type"] == "ArgumentError" && got["failure"] == "port",
        _ => false,
    }
}

#[test]
fn every_ruby_trial_has_the_bound_python_signature() {
    for t in TRIALS {
        let port = super::worker::source(GOOD, t).unwrap();
        let returns = if t.id == "wrong-types" { "str" } else { "int" };
        let signature = format!(
            "def adjust(value: int, delta: int | None, scale: int, offset: int | None) -> {returns}:"
        );
        assert_eq!(port.lines().next(), Some(signature.as_str()), "{}", t.id);
        assert_eq!(port == GOOD, t.id == "good-port", "{}", t.id);
    }
}
