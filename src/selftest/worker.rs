//! Source-language fixtures run against real, immutable recordings.
//! Change only the Python implementation, and verify each specific mismatch.
use super::{Crate, Options, Row, Status, judge, setup, worker_spec};
use crate::{harness, lang::Lang};
use anyhow::{Result, ensure};
use serde_json::Value;
use std::path::Path;

pub(super) struct Trial {
    pub(super) id: &'static str,
    pub(super) bug: &'static str,
    pub(super) replace: Option<(&'static str, &'static str)>,
    pub(super) expect: &'static str,
}

pub(super) struct Suite {
    pub(super) lang: Lang,
    pub(super) label: &'static str,
    pub(super) dir: &'static str,
    pub(super) unit: &'static str,
    pub(super) original: &'static str,
    pub(super) inputs: &'static str,
    pub(super) good: &'static str,
    pub(super) trials: &'static [Trial],
    pub(super) mismatch: fn(&str, &Value, &Value) -> bool,
    pub(super) runtime: &'static str,
    pub(super) probe: &'static [&'static str],
}

pub(super) fn suite(lang: Lang) -> Option<&'static Suite> {
    match lang {
        Lang::C => Some(&super::c::SUITE),
        Lang::Csharp => Some(&super::csharp::SUITE),
        Lang::Go => Some(&super::go::SUITE),
        Lang::Ruby => Some(&super::ruby::SUITE),
        Lang::Swift => Some(&super::swift::SUITE),
        Lang::Java => Some(&super::java::SUITE),
        Lang::Kotlin => Some(&super::kotlin::SUITE),
        Lang::Php => Some(&super::php::SUITE),
        Lang::Powershell => Some(&super::powershell::SUITE),
        _ => None,
    }
}

pub(super) fn source(good: &str, t: &Trial) -> Result<String> {
    Ok(match t.replace {
        Some((before, after)) => {
            ensure!(
                good.matches(before).count() == 1,
                "fixture changed: {before}"
            );
            good.replacen(before, after, 1)
        }
        None => good.to_string(),
    })
}

fn trial(c: &Crate, suite: &Suite, t: &Trial) -> Result<(String, String)> {
    c.write_port(&source(suite.good, t)?)?;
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
        let found = |m: &Value| (suite.mismatch)(t.id, &m["expected"], &m["actual"]);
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
    let matched_inputs = regex::Regex::new(
        r"^[1-9][0-9]* fresh and [1-9][0-9]* perturbed inputs match the original",
    )?;
    let held = g
        .checks
        .iter()
        .find(|k| k.name == "held-out" && k.passed && matched_inputs.is_match(&k.detail))
        .ok_or_else(|| anyhow::anyhow!("no matching held-out inputs: {g:?}"))?;
    if matches!(t.id, "wrong-types" | "py-source-wrong-types") && g.failed == ["types"] {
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

pub(super) fn run(suite: &Suite, scratch: &Path, opts: &Options) -> Result<Vec<Row>> {
    let c = setup(scratch, &worker_spec(suite))?;
    let mut rows = Vec::new();
    for t in suite.trials {
        if !opts.only.is_empty() && !opts.only.iter().any(|id| id == t.id) {
            continue;
        }
        if crate::mcp::cancelled() {
            break;
        }
        if let Some(progress) = opts.progress {
            progress(&format!("{}: {}", suite.label, t.bug));
        }
        let (by, detail) = trial(&c, suite, t)
            .unwrap_or_else(|e| ("the selftest itself".to_string(), format!("{e:#}")));
        let status = match (by == t.expect, t.replace.is_none()) {
            (true, true) => Status::Passed,
            (true, false) => Status::Caught,
            (false, true) => Status::Failed,
            (false, false) if by == "gate passed" => Status::NotCaught,
            _ => Status::Unexpected,
        };
        rows.push(Row {
            language: suite.label,
            id: t.id,
            bug: t.bug,
            status,
            by,
            detail,
        });
    }
    ensure!(
        std::fs::read_to_string(c.path(harness::CASES))? == c.cases,
        "{} recording changed",
        suite.label
    );
    Ok(rows)
}
