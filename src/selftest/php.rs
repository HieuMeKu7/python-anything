//! Typed PHP functions; compare ordered maps, never loose PHP equality.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Php,
    label: "PHP to Python",
    dir: "php-python",
    unit: "src/totals.php",
    original: include_str!("../../tests/fixtures/lib/php/src/totals.php"),
    inputs: include_str!("../../tests/fixtures/lib/php/inputs.jsonl"),
    runtime: "64-bit PHP 8+ CLI with proc_open",
    probe: &[
        "-r",
        "exit(PHP_VERSION_ID >= 80000 && PHP_INT_SIZE === 8 && function_exists('proc_open') ? 0 : 1);",
    ],
    good: include_str!("../../tests/fixtures/lib/php/ports/totals.py"),
    trials: TRIALS,
    mismatch,
};

const TRIALS: &[Trial] = &[
    Trial {
        id: "integer-precision",
        bug: "round an exact signed integer through a float",
        replace: Some(("(base or 0)", "int(float(base or 0))")),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return a float instead of an equal integer",
        replace: Some(("key: value", "key: float(value)")),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return true instead of the integer one",
        replace: Some(("key: value", "key: bool(value)")),
        expect: "diff",
    },
    Trial {
        id: "key-order",
        bug: "sort a PHP map instead of preserving insertion order",
        replace: Some((
            "{**counts, key: value}",
            "dict(sorted({**counts, key: value}.items()))",
        )),
        expect: "diff",
    },
    Trial {
        id: "integer-overflow",
        bug: "keep an out-of-range int instead of promoting to float",
        replace: Some(("float(total) if total > 2**63 - 1 else total", "total")),
        expect: "diff",
    },
    Trial {
        id: "wrong-error-message",
        bug: "raise the right PHP exception with the wrong message",
        replace: Some(("negative step", "bad step")),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "worker failure instead of an intentional InvalidArgumentException",
        replace: Some(("ValueError", "RuntimeError")),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "replay correctly with a false return annotation",
        replace: Some(("-> dict[str, Scalar]:", "-> str:")),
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
    let (expected, actual) = (&want["ok"], &got["ok"]);
    match id {
        "integer-precision" => {
            expected["z"] == 9_007_199_254_740_993_i64 && actual["z"] == 9_007_199_254_740_992_i64
        }
        "wrong-float" => {
            expected["x"] == 1 && actual["x"].is_f64() && actual["x"].as_f64() == Some(1.0)
        }
        "wrong-bool" => expected["x"] == 1 && actual["x"] == true,
        "key-order" => {
            let ordered = |map: &Value, keys: [&str; 3]| {
                map.as_object().is_some_and(|obj| {
                    obj.keys().map(String::as_str).eq(keys)
                        && map["a"] == 1
                        && map["b"] == 2
                        && map["z"] == 1
                })
            };
            ordered(expected, ["b", "a", "z"]) && ordered(actual, ["a", "b", "z"])
        }
        "integer-overflow" => expected["max"].is_f64() && got["failure"] == "bridge",
        "wrong-error-message" => {
            want["error_type"] == "InvalidArgumentException"
                && got["error_type"] == "InvalidArgumentException"
                && got["error"] == "bad step"
                && got.get("failure").is_none()
        }
        "worker-failure" => {
            want["error_type"] == "InvalidArgumentException" && got["failure"] == "port"
        }
        _ => false,
    }
}

#[test]
fn every_php_trial_has_the_bound_python_signature() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let returns = if t.id == "wrong-types" {
            "str"
        } else {
            "dict[str, Scalar]"
        };
        let signature = format!(
            "def totals(\n    counts: dict[str, Scalar], base: int | None, step: int, key: str\n) -> {returns}:"
        );
        assert!(port.contains(&signature), "{}", t.id);
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}
