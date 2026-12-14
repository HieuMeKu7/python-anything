//! Fixed-width C calls: only a delivered, exact result counts as a value.
//! Failure must not silently turn into the perfectly valid unsigned zero.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::C,
    label: "C to Python",
    dir: "c-python",
    unit: "src/scalar.c",
    original: include_str!("../../tests/fixtures/lib/c-scalar/src/scalar.c"),
    inputs: include_str!("../../tests/fixtures/lib/c-scalar/inputs.jsonl"),
    runtime: "C11 compiler (MinGW-w64 gcc on Windows)",
    probe: &["--version"],
    good: include_str!("../../tests/fixtures/lib/c-scalar/ports/scalar.py"),
    trials: TRIALS,
    mismatch,
};

const BUMP: &str = "return (x + 1) & 0xFFFF_FFFF";
const TRIALS: &[Trial] = &[
    Trial {
        id: "saturate",
        bug: "clamp unsigned addition instead of wrapping to zero",
        replace: Some((BUMP, "return min(x + 1, 0xFFFF_FFFF)")),
        expect: "diff",
    },
    Trial {
        id: "sign-bit",
        bug: "drop bit 31 of a positive unsigned result",
        replace: Some((BUMP, "return (x + 1) & 0x7FFF_FFFF")),
        expect: "diff",
    },
    Trial {
        id: "unsigned-wide",
        bug: "rely on implicit narrowing of 2**32 to zero",
        replace: Some((BUMP, "return x + 1")),
        expect: "diff",
    },
    Trial {
        id: "unsigned-negative",
        bug: "return -1 instead of UINT32_MAX",
        replace: Some((
            BUMP,
            "return -1 if x == 0xFFFF_FFFE else (x + 1) & 0xFFFF_FFFF",
        )),
        expect: "diff",
    },
    Trial {
        id: "signed-wide",
        bug: "return 2**31 instead of INT32_MIN",
        replace: Some(("return x\n", "return 2**31 if x == -(2**31) else x\n")),
        expect: "diff",
    },
    Trial {
        id: "signed-low",
        bug: "return INT32_MIN minus one instead of INT32_MAX",
        replace: Some((
            "return x\n",
            "return -(2**31) - 1 if x == 2**31 - 1 else x\n",
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return False instead of unsigned zero",
        replace: Some((BUMP, "return False if x == 0xFFFF_FFFF else x + 1")),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return floating zero instead of signed zero",
        replace: Some(("return x\n", "return 0.0 if x == 0 else x\n")),
        expect: "diff",
    },
    Trial {
        id: "missing-value",
        bug: "return None instead of zero",
        replace: Some((BUMP, "return None if x == 0xFFFF_FFFF else x + 1")),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "raise an error on the one unsigned input that should return zero",
        replace: Some((
            BUMP,
            "if x == 0xFFFF_FFFF:\n        raise RuntimeError('no result')\n    return x + 1",
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "return all correct numbers under an incorrect annotation",
        replace: Some(("def mirror(x: int) -> int:", "def mirror(x: int) -> str:")),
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
    const SIGNED: &str = "expected an exact int32_t return value";
    const UNSIGNED: &str = "expected an exact uint32_t return value";
    let invalid = |message: &str| {
        got["failure"] == "bridge" && got.get("ok").is_none() && got["error"] == message
    };
    match id {
        "saturate" => want["ok"] == 0 && got["ok"] == u32::MAX,
        "sign-bit" => want["ok"] == (1_u32 << 31) && got["ok"] == 0,
        "unsigned-wide" | "wrong-bool" | "missing-value" => want["ok"] == 0 && invalid(UNSIGNED),
        "unsigned-negative" => want["ok"] == u32::MAX && invalid(UNSIGNED),
        "signed-wide" => want["ok"] == i32::MIN && invalid(SIGNED),
        "signed-low" => want["ok"] == i32::MAX && invalid(SIGNED),
        "wrong-float" => want["ok"] == 0 && invalid(SIGNED),
        "worker-failure" => {
            want["ok"] == 0
                && got.get("ok").is_none()
                && got["failure"] == "port"
                && got["error"] == "RuntimeError: no result"
        }
        _ => false,
    }
}

#[test]
fn c_trials_keep_the_two_typed_functions() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let ty = if t.id == "wrong-types" { "str" } else { "int" };
        assert!(port.starts_with("def bump(x: int) -> int:"), "{}", t.id);
        assert!(
            port.contains(&format!("def mirror(x: int) -> {ty}:")),
            "{}",
            t.id
        );
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}

#[test]
fn invalid_delivery_is_not_a_zero_or_a_successful_negative_control() {
    use serde_json::json;
    let failure = json!({"failure":"port","error":"RuntimeError: no result"});
    assert!(!mismatch("worker-failure", &json!({}), &failure));
    assert!(!mismatch(
        "worker-failure",
        &json!({"ok":0}),
        &json!({"ok":0})
    ));
    assert!(!mismatch(
        "sign-bit",
        &json!({"ok":2147483648_u32}),
        &failure
    ));
}
