//! Python budgets compare each exported call (a whole scenario for classes),
//! not the average across the unit. Only gate may read a previous measurement.
use super::{
    Budget, EVERY, FILE, LAST_BENCH, SavedBench, Settings, budget_targets, unknown_budget_check,
};
use crate::bridge::{Kind, Manifest};
use crate::gate::Check;
use crate::harness::{self, BenchRow, FunctionCounts};
use crate::{recording, state};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The ordinary settings parser treats JSON null as an absent optional
/// number, and maps silently keep only the last copy of a key. Neither is
/// valid for an enforced limit: a second budget could hide a stricter one.
pub(super) fn validate_limits(text: &str) -> Result<()> {
    use serde::de::{Error, MapAccess, Visitor};

    #[derive(Deserialize)]
    struct Raw {
        #[serde(rename = "budgets", deserialize_with = "unique")]
        _limits: (),
    }

    fn unique<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
        struct LimitsMap;
        impl<'de> Visitor<'de> for LimitsMap {
            type Value = ();
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map from exports to numeric budget limits")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
                let mut names = std::collections::BTreeSet::new();
                while let Some(name) = map.next_key::<String>()? {
                    if !names.insert(name.clone()) {
                        return Err(A::Error::custom(format!("duplicate budget for `{name}`")));
                    }
                    map.next_value::<BTreeMap<String, f64>>()?;
                }
                Ok(())
            }
        }
        d.deserialize_map(LimitsMap)
    }
    serde_json::from_str::<Raw>(text).with_context(|| format!("reading {FILE}"))?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct BudgetReport {
    #[serde(flatten)]
    pub check: Check,
    exports: BTreeMap<String, Measurement>,
}

#[derive(Debug, Serialize)]
struct Measurement {
    limit: Budget,
    #[serde(skip_serializing_if = "Option::is_none")]
    slowdown: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}

pub(crate) struct Limits(BTreeMap<String, Budget>);

impl Limits {
    pub(crate) fn load(dir: &Path, m: &Manifest, cap: Option<f64>) -> Result<Option<Self>> {
        if m.kind != Kind::PyWorker {
            ensure!(
                cap.is_none(),
                "--max-slowdown requires a TS/JS Python worker, not a native target"
            );
            return Ok(None);
        }
        let settings = Settings::read(dir, true)?.unwrap_or_default();
        if settings.budgets.is_empty() && cap.is_none() {
            return Ok(None);
        }
        ensure!(
            m.language == crate::lang::Lang::Ts,
            "slowdown budgets require a TS/JS Python worker; no worker timings for {}",
            m.language.name()
        );
        let targets = budget_targets(m);
        if let Some(unknown) = unknown_budget_check(&settings, &targets) {
            anyhow::bail!("{}", unknown.detail);
        }
        let mut limits = BTreeMap::new();
        for t in targets {
            let configured = settings
                .budgets
                .get(t.name)
                .or_else(|| settings.budgets.get(EVERY));
            if configured.is_none() && cap.is_none() {
                continue;
            }
            // A one-run cap also applies to named budgets. It cannot relax a file limit.
            let mut limit = configured.copied().unwrap_or_default();
            if let Some(max) = cap {
                limit.max_times_original = Some(max.min(limit.max_times_original.unwrap_or(max)));
            }
            ensure!(
                limits.insert(t.bench_name.into_owned(), limit).is_none(),
                "ambiguous budget for {}",
                t.name
            );
        }
        ensure!(
            !limits.is_empty(),
            "no exports to measure; check the selected unit"
        );
        Ok(Some(Self(limits)))
    }

    pub(crate) fn evaluate(
        &self,
        dir: &Path,
        rows: &[BenchRow],
        counts: &FunctionCounts,
    ) -> BudgetReport {
        let mut exports = BTreeMap::new();
        let mut issues = Vec::new();
        for (name, &limit) in &self.0 {
            let mut matching = rows.iter().filter(|r| &r.name == name);
            let count = counts
                .get(name.strip_prefix("class ").unwrap_or(name))
                .map_or(0, |c| c.1);
            let measurement = match (matching.next(), matching.next()) {
                (Some(row), None) => measure(row, count, limit),
                (None, _) => unavailable(limit, "no timing; record cases for this export"),
                _ => unavailable(limit, "duplicate timings"),
            };
            if let Some(problem) = &measurement.problem {
                issues.push(format!("`{name}`: {problem}"));
            }
            exports.insert(name.clone(), measurement);
        }
        let passed = issues.is_empty();
        let detail = if passed {
            format!(
                "{} within budget (including the Python bridge)",
                crate::report::count(exports.len(), "export")
            )
        } else {
            format!("slowdown budget failed:\n{}", issues.join("\n"))
        };
        let fix = (!passed).then(|| {
            let q = crate::app::cli_path(dir);
            format!("check `python-anything diff {q}`, fix missing or mismatched calls or speed up the port, then rerun `python-anything bench {q}` with the same limits")
        });
        BudgetReport {
            check: Check {
                name: "budgets",
                passed,
                detail,
                fix,
            },
            exports,
        }
    }
}

fn unavailable(limit: Budget, why: &str) -> Measurement {
    Measurement {
        limit,
        slowdown: None,
        problem: Some(why.into()),
    }
}

fn measure(row: &BenchRow, expected: usize, limit: Budget) -> Measurement {
    if row.failing {
        return unavailable(limit, "worker failed or recorded cases do not match");
    }
    if row.cases == 0 || row.cases != expected {
        return unavailable(limit, "no cases or incomplete measurement");
    }
    let slowdown = row.rust_ns / row.original_ns;
    if [row.original_ns, row.rust_ns, row.speedup, slowdown]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
        || row.speedup != row.original_ns / row.rust_ns
    {
        return unavailable(limit, "invalid or inconsistent timings");
    }
    // Compare unrounded times; neither the display precision nor the native
    // verdict's noise band can turn a failed budget into a pass.
    let mut problems = Vec::new();
    if let Some(max) = limit.max_times_original
        && slowdown > max
    {
        problems.push(format!("{slowdown}x the original's time, over {max}x"));
    }
    let ms = row.rust_ns / 1e6;
    if let Some(max) = limit.max_ms
        && ms > max
    {
        problems.push(format!("{ms} ms, over {max} ms"));
    }
    Measurement {
        limit,
        slowdown: Some(slowdown),
        problem: (!problems.is_empty()).then(|| problems.join(" and ")),
    }
}

/// The port stamp covers cases and Python files but not the original. A new
/// original can replay byte-identical cases at a different speed. Bind the
/// measurement to the recording metadata, including source fingerprints.
pub(crate) fn provenance(dir: &Path) -> Option<String> {
    std::fs::read(dir.join(recording::RECORDED_FROM))
        .ok()
        .map(|bytes| recording::sha256_hex(&bytes))
}

#[derive(Deserialize)]
struct WorkerBench {
    #[serde(flatten)]
    bench: SavedBench,
    recording_sha256: String,
}

pub(crate) fn save(
    dir: &Path,
    stamp: &state::Stamp,
    rows: &[BenchRow],
    provenance: Option<String>,
) {
    state::save(
        dir,
        LAST_BENCH,
        &serde_json::json!({
            "schema": stamp.schema, "at": stamp.at, "port": stamp.port,
            "rows": rows, "recording_sha256": provenance,
        }),
    );
}

pub(crate) fn verify_recording(dir: &Path, m: &Manifest) -> Result<()> {
    let verified = recording::verify(dir, m, Default::default());
    ensure!(
        verified.ok(),
        "cannot verify slowdown: {}",
        verified.refusal()
    );
    ensure!(
        verified.cases != 0 && !verified.legacy && m.root.join(&m.unit).exists(),
        "slowdown budgets need a current, nonempty recording; run `python-anything record {}`",
        crate::app::cli_path(dir)
    );
    Ok(())
}

pub(super) fn gate(dir: &Path, m: &Manifest) -> Option<Check> {
    let fail = |detail: String, fix: String| Check {
        name: "budgets",
        passed: false,
        detail,
        fix: Some(fix),
    };
    let limits = match Limits::load(dir, m, None) {
        Ok(limits) => limits?,
        Err(e) => {
            return Some(fail(
                format!("{e:#}"),
                format!("fix {FILE} in the port folder"),
            ));
        }
    };
    let check = || -> Result<Check> {
        let WorkerBench {
            bench: saved,
            recording_sha256,
        } = state::load::<WorkerBench>(dir, LAST_BENCH)
            .context("missing or malformed Python bench results")?;
        ensure!(
            Some(recording_sha256) == provenance(dir),
            "the last bench used another recording"
        );
        ensure!(
            saved.stamp.schema == state::schema("bench") && !saved.stamp.at.is_empty(),
            "invalid bench stamp"
        );
        ensure!(
            saved.stamp.port == state::port_version(dir),
            "the last bench timed another version of the port"
        );
        verify_recording(dir, m)?;
        let counts = harness::per_function_counts(dir, &Default::default())?;
        Ok(limits.evaluate(dir, &saved.rows, &counts).check)
    };
    Some(check().unwrap_or_else(|e| {
        fail(
            format!("{e:#}"),
            format!(
                "run `python-anything bench {}` and gate again",
                crate::app::cli_path(dir)
            ),
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit() -> Budget {
        Budget {
            max_times_original: Some(2.0),
            max_ms: Some(0.002),
        }
    }

    fn row(name: &str, original_ns: f64, rust_ns: f64) -> BenchRow {
        BenchRow {
            name: name.into(),
            original_ns,
            rust_ns,
            speedup: original_ns / rust_ns,
            cases: 1,
            ..Default::default()
        }
    }

    #[test]
    fn check_every_target_without_rounding_or_averaging() {
        let limits = Limits(BTreeMap::from([
            ("a".into(), limit()),
            ("class B".into(), limit()),
        ]));
        let counts = FunctionCounts::from([("a".into(), (1, 1)), ("B".into(), (1, 1))]);
        let eval = |rows: &[BenchRow]| limits.evaluate(Path::new("."), rows, &counts).check;
        assert!(eval(&[row("a", 100., 200.), row("class B", 1000., 2000.)]).passed);
        let both = eval(&[row("a", 100., 200.001), row("class B", 2000., 2001.)]);
        assert!(
            !both.passed && both.detail.contains("`a`") && both.detail.contains("`class B`"),
            "{both:?}"
        );
        assert!(!eval(&[row("a", 100., 1.), row("class B", 10., 21.)]).passed);
        assert!(!eval(&[row("a", 100., 1.)]).passed);
        assert!(
            !eval(&[
                row("a", 100., 1.),
                row("a", 100., 1.),
                row("class B", 100., 1.)
            ])
            .passed
        );
        assert!(!eval(&[]).passed);
    }

    #[test]
    fn invalid_measurements_never_pass_or_get_a_ratio() {
        let invalid = |r: BenchRow| {
            let got = measure(&r, 1, limit());
            assert!(got.problem.is_some() && got.slowdown.is_none(), "{r:?}");
        };
        for v in [0., -1., f64::NAN, f64::INFINITY] {
            invalid(row("a", v, 1.));
            invalid(row("a", 1., v));
        }
        invalid(BenchRow {
            failing: true,
            ..row("a", 1., 1.)
        });
        invalid(BenchRow {
            cases: 0,
            ..row("a", 1., 1.)
        });
        invalid(BenchRow {
            cases: 2,
            ..row("a", 1., 1.)
        });
        invalid(BenchRow {
            speedup: 4.,
            ..row("a", 1., 1.)
        });
        invalid(row("a", f64::MAX, f64::MIN_POSITIVE));
    }
}
