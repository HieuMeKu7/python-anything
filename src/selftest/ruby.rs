//! Ruby's worker oracle. Only the Python implementation changes between runs.
//! Always record from Ruby, never from a file of expected answers.

use super::{Crate, Options, Row, Status, judge, setup, spec};
use crate::{harness, lang::Lang};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::path::Path;

pub(super) const LABEL: &str = "Ruby to Python";
pub(super) const UNIT: &str = "lib/arithmetic.rb";
pub(super) const ORIGINAL: &str = include_str!("../../tests/fixtures/lib/ruby/lib/arithmetic.rb");
pub(super) const INPUTS: &str = include_str!("../../tests/fixtures/lib/ruby/inputs.jsonl");
const GOOD: &str = include_str!("../../tests/fixtures/lib/ruby/ports/arithmetic.py");

struct Trial {
    id: &'static str,
    bug: &'static str,
    replace: Option<(&'static str, &'static str)>,
    expect: &'static str,
}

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

pub(super) fn ids() -> impl Iterator<Item = &'static str> {
    TRIALS.iter().map(|t| t.id)
}

fn source(t: &Trial) -> Result<String> {
    Ok(match t.replace {
        Some((before, after)) => {
            ensure!(
                GOOD.matches(before).count() == 1,
                "fixture changed: {before}"
            );
            GOOD.replacen(before, after, 1)
        }
        None => GOOD.to_string(),
    })
}

fn trial(c: &Crate, t: &Trial) -> Result<(String, String)> {
    c.write_port(&source(t)?)?;
    if t.expect == "diff" {
        // A startup or protocol error is not a caught wrong answer. Check
        // the particular mismatch before giving any credit for this row.
        harness::build(&c.dir)?;
        let d = harness::diff_keeping_all(
            &harness::DiffOptions {
                crate_dir: &c.dir,
                module: None,
                ignore_key_order: false,
                float_tolerance: None,
                node_args: &[],
            },
            &[],
        )?;
        let found = |m: &Value| {
            let (want, got) = (&m["expected"], &m["actual"]);
            match t.id {
                "wrong-return" => want["ok"] == 25 && got["ok"] == 26,
                "integer-precision" => {
                    want["ok"] == 18_014_398_509_481_997_i64
                        && got["ok"] == 18_014_398_509_481_995_i64
                }
                "wrong-error-message" => {
                    want["error_type"] == "ArgumentError"
                        && got["error_type"] == "ArgumentError"
                        && got["error"] == "bad scale"
                        && got.get("failure").is_none()
                }
                "worker-failure" => {
                    want["error_type"] == "ArgumentError" && got["failure"] == "port"
                }
                _ => false,
            }
        };
        ensure!(
            d.failed > 0 && d.missing.is_empty() && d.mismatches.iter().any(found),
            "expected a specific mismatch for {}, got {d:?}",
            t.id
        );
        return Ok((
            "diff".into(),
            format!("{} of {} recorded cases differ", d.failed, d.total),
        ));
    }
    let result = judge(c)?;
    let g = result
        .gate
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("diff: {}", result.detail()))?;
    ensure!(
        g.behavior
            .as_ref()
            .is_some_and(|b| b.matched == b.total && b.total > 0),
        "no clean recorded replay: {g:?}"
    );
    let held = g
        .checks
        .iter()
        .find(|k| {
            k.name == "held-out" && k.passed && k.detail.contains("inputs match the original")
        })
        .ok_or_else(|| anyhow::anyhow!("no matching held-out inputs: {g:?}"))?;
    if t.id == "wrong-types" && g.failed == ["types"] {
        ensure!(
            g.checks
                .iter()
                .any(|check| check.name == "types" && check.detail.contains("return-value")),
            "types failed, but not on the planted return annotation: {g:?}"
        );
    }
    if g.passed {
        Ok(("gate passed".into(), held.detail.clone()))
    } else {
        Ok((result.label(), result.detail()))
    }
}

pub(super) fn run(scratch: &Path, opts: &Options) -> Result<Vec<Row>> {
    let c = setup(scratch, &spec(Lang::Ruby))?;
    let mut rows = Vec::new();
    for t in TRIALS {
        if !opts.only.is_empty() && !opts.only.iter().any(|id| id == t.id) {
            continue;
        }
        if crate::mcp::cancelled() {
            break;
        }
        if let Some(progress) = opts.progress {
            progress(&format!("{LABEL}: {}", t.bug));
        }
        let (by, detail) =
            trial(&c, t).unwrap_or_else(|e| ("the selftest itself".to_string(), format!("{e:#}")));
        let status = match (by == t.expect, t.replace.is_none()) {
            (true, true) => Status::Passed,
            (true, false) => Status::Caught,
            (false, true) => Status::Failed,
            (false, false) if by == "gate passed" => Status::NotCaught,
            _ => Status::Unexpected,
        };
        rows.push(Row {
            language: LABEL,
            id: t.id,
            bug: t.bug,
            status,
            by,
            detail,
        });
    }
    ensure!(
        std::fs::read_to_string(c.path(harness::CASES))? == c.cases,
        "Ruby recording changed"
    );
    Ok(rows)
}

#[test]
fn every_ruby_trial_has_the_bound_python_signature() {
    for t in TRIALS {
        let port = source(t).unwrap();
        let returns = if t.id == "wrong-types" { "str" } else { "int" };
        let signature = format!(
            "def adjust(value: int, delta: int | None, scale: int, offset: int | None) -> {returns}:"
        );
        assert_eq!(port.lines().next(), Some(signature.as_str()), "{}", t.id);
        assert_eq!(port == GOOD, t.id == "good-port", "{}", t.id);
    }
}
