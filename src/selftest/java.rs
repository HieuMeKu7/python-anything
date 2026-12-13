//! Java counts UTF-16 units. Length alone cannot detect a replaced lone surrogate.
use super::worker::{Suite, Trial};
use crate::lang::Lang;
use serde_json::Value;

pub(super) const SUITE: Suite = Suite {
    lang: Lang::Java,
    label: "Java to Python",
    dir: "java-python",
    unit: "units/TextUnits.java",
    original: include_str!("../../tests/fixtures/lib/java/units/TextUnits.java"),
    inputs: include_str!("../../tests/fixtures/lib/java/inputs.jsonl"),
    runtime: "JDK 17+ (java and javac) on Unix",
    probe: &["--version"],
    good: include_str!("../../tests/fixtures/lib/java/ports/text_units.py"),
    trials: TRIALS,
    mismatch,
};

/// A JRE alone or an older compiler is insufficient. Modern --version uses
/// stdout, separate from stderr's "Picked up JAVA_TOOL_OPTIONS" diagnostics.
pub(super) fn jdk(probe: &[&str]) -> bool {
    ["java", "javac"].iter().all(|tool| {
        std::process::Command::new(tool)
            .args(probe)
            .output()
            .is_ok_and(|o| {
                o.status.success()
                    && crate::doctor::parse_java_version(&String::from_utf8_lossy(&o.stdout))
                        .is_some_and(|v| v.0 >= 17)
            })
    })
}

const WIDTH: &str = r#"len(text.encode("utf-16-le", "surrogatepass")) // 2"#;
const TRIALS: &[Trial] = &[
    Trial {
        id: "code-points",
        bug: "count Unicode code points rather than Java UTF-16 units",
        replace: Some((WIDTH, "len(text)")),
        expect: "diff",
    },
    Trial {
        id: "first-code-point",
        bug: "return a supplementary code point instead of the leading surrogate",
        replace: Some((
            "encoded = text.encode(\"utf-16-le\", \"surrogatepass\")\n    return int.from_bytes(encoded[:2], \"little\")",
            "return ord(text[0])",
        )),
        expect: "diff",
    },
    Trial {
        id: "replace-surrogate",
        bug: "silently substitute a question mark for a lone surrogate",
        replace: Some((
            r#"encoded = text.encode("utf-16-le", "surrogatepass")"#,
            r#"encoded = text.encode("utf-16-le", "replace")"#,
        )),
        expect: "diff",
    },
    Trial {
        id: "wrong-bool",
        bug: "return a Boolean instead of an integer",
        replace: Some((WIDTH, "bool(text)")),
        expect: "diff",
    },
    Trial {
        id: "wrong-float",
        bug: "return the right number as a float",
        replace: Some((" // 2", " / 2")),
        expect: "diff",
    },
    Trial {
        id: "integer-overflow",
        bug: "return a value outside the signed Java int range",
        replace: Some((WIDTH, "2**31")),
        expect: "diff",
    },
    Trial {
        id: "wrong-error-message",
        bug: "change the IllegalArgumentException message under --messages",
        replace: Some(("empty text is not allowed", "bad text")),
        expect: "diff",
    },
    Trial {
        id: "worker-failure",
        bug: "raise a same-text ValueError instead of the Java application error",
        replace: Some(("raise IllegalArgumentException(", "raise ValueError(")),
        expect: "diff",
    },
    Trial {
        id: "wrong-types",
        bug: "replay correctly but annotate a Java integer as a string",
        replace: Some(("width(text: str) -> int", "width(text: str) -> str")),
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
    let thrown = want["error_type"] == "IllegalArgumentException"
        && want["error"] == "empty text is not allowed";
    match id {
        "code-points" => expected == 2 && actual == 1,
        "first-code-point" => expected == 0xd83d && actual == 0x1f600,
        "replace-surrogate" => expected == 0xd800 && actual == 63,
        "wrong-bool" | "wrong-float" | "integer-overflow" => {
            expected == 1 && got["failure"] == "bridge" && got["error"] == "bad Java int return"
        }
        "wrong-error-message" => {
            thrown
                && got["error_type"] == want["error_type"]
                && got["error"] == "bad text"
                && got.get("failure").is_none()
        }
        "worker-failure" => {
            thrown
                && got["failure"] == "port"
                && got["error"] == "ValueError: empty text is not allowed"
        }
        _ => false,
    }
}

#[test]
fn planted_java_ports_preserve_both_method_bindings() {
    for t in TRIALS {
        let port = super::worker::source(SUITE.good, t).unwrap();
        let returns = if t.id == "wrong-types" { "str" } else { "int" };
        assert!(
            port.contains(&format!("def width(text: str) -> {returns}:")),
            "{}",
            t.id
        );
        assert!(
            port.contains("def first_unit(text: str) -> int:"),
            "{}",
            t.id
        );
        assert!(port.contains("class IllegalArgumentException(Exception):"));
        assert_eq!(port == SUITE.good, t.id == "good-port", "{}", t.id);
    }
}
