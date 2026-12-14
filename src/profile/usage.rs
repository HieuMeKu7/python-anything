//! Observed use of analyzed TS/JS units. V8's precise coverage reports invocation
//! counts; the CPU profiler used by the native loop reports *samples* instead.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::analyze::{self, Status};
use crate::lang::Lang;

pub const SCHEMA: &str = "python-anything/profile@2";

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub language: Lang,
    pub total_calls: u64,
    pub units: Vec<Unit>,
    /// No calls attributed in this run, not evidence that the unit is dead.
    pub unobserved_units: Vec<String>,
    /// Repository scripts outside the analyzed units (tests, build output, etc.).
    pub unmapped_files: BTreeSet<String>,
}

#[derive(Debug, Serialize)]
pub struct Unit {
    pub id: String,
    pub status: Status,
    pub bridgeable: usize,
    pub calls: u64,
    pub functions: Vec<Function>,
}

#[derive(Debug, Serialize)]
pub struct Function {
    pub file: String,
    pub name: String,
    /// V8 UTF-16 offset in the executed script, not a byte offset in the source.
    pub start_offset: u64,
    pub calls: u64,
}

#[derive(Deserialize)]
struct Coverage {
    result: Vec<Script>,
}

#[derive(Deserialize)]
struct Script {
    url: String,
    functions: Vec<Counter>,
}

#[derive(Deserialize)]
struct Counter {
    #[serde(rename = "functionName")]
    name: String,
    ranges: Vec<Range>,
}

#[derive(Deserialize)]
struct Range {
    #[serde(rename = "startOffset")]
    start: u64,
    #[serde(rename = "endOffset")]
    end: u64,
    count: u64,
}

fn add(total: &mut u64, n: u64) -> Result<()> {
    *total = total.checked_add(n).context("V8 call count overflow")?;
    Ok(())
}

type Counts = BTreeMap<(String, u64, String), u64>;

fn accumulate(file: &str, counters: Vec<Counter>, counts: &mut Counts) -> Result<()> {
    for (index, counter) in counters.into_iter().enumerate() {
        // Only the outer range counts entries. Branches and loop bodies are
        // additional ranges, not additional calls.
        let entry = counter
            .ranges
            .first()
            .context("missing V8 function range")?;
        ensure!(entry.end >= entry.start, "invalid V8 function range");
        // The initial script evaluation is not a function call. Later coverage
        // chunks (v8.takeCoverage) need not repeat this wrapper; don't just skip #0.
        if (index == 0 && counter.name.is_empty() && entry.start == 0)
            || matches!(
                counter.name.as_str(),
                "<static_initializer>" | "<instance_members_initializer>"
            )
            || entry.count == 0
        {
            continue;
        }
        let key = (file.to_owned(), entry.start, counter.name);
        add(counts.entry(key).or_default(), entry.count)?;
    }
    Ok(())
}

pub fn profile(root: &Path, command: &[String], lang: Option<Lang>) -> Result<Report> {
    let program = command.first().context("give a Node workload after `--`")?;
    let root = crate::walk::resolve_workload_root(root, "profile")?;
    let language = lang.unwrap_or_else(|| Lang::for_workload(&root, command));
    ensure!(
        language == Lang::Ts,
        "call counts require a Node TS/JS workload, not {}; `--timing` selects the legacy native profiler, not call counts",
        language.name()
    );
    let analysis = analyze::analyze_lang(&root, language)?;
    ensure!(
        !analysis.units.is_empty(),
        "no TS/JS units to profile in {}",
        root.display()
    );
    let mut owners = HashMap::new();
    for (i, unit) in analysis.units.iter().enumerate() {
        for file in &unit.files {
            owners.insert(root.join(file), (i, file.as_str()));
        }
    }
    let work = super::work_dir()?;
    let status = crate::process::status(
        Command::new(program)
            .args(&command[1..])
            .current_dir(&root)
            .stdout(std::io::stderr())
            .env("PYTHON_ANYTHING_MODE", "old")
            .env("NODE_V8_COVERAGE", work.path()),
        crate::process::TESTS,
    )
    .with_context(|| format!("running {program}"))?;
    ensure!(
        status.success(),
        "the workload failed ({status}); no calls ranked"
    );

    let mut unmapped_files = BTreeSet::new();
    let mut counts = vec![Counts::new(); analysis.units.len()];
    let mut found = false;
    for entry in fs::read_dir(work.path())? {
        let entry = entry?;
        ensure!(
            entry.file_type()?.is_file(),
            "unexpected non-file in V8 coverage"
        );
        let data: Coverage = serde_json::from_slice(&fs::read(entry.path())?)
            .context("invalid Node V8 coverage; no calls ranked")?;
        found = true;
        for script in data.result {
            // A query or fragment distinguishes module instances, but not files.
            // Strip them before decoding, so a literal %23 in a filename survives.
            let url = script.url.split(['?', '#']).next().unwrap_or_default();
            let Some(path) = crate::walk::file_url_path(url, &root) else {
                continue;
            };
            let path = Path::new(&path);
            if let Some(&(i, file)) = owners.get(path) {
                accumulate(file, script.functions, &mut counts[i])?;
            } else if let Ok(relative) = path.strip_prefix(&root)
                && !relative.iter().any(|part| part == "node_modules")
            {
                unmapped_files.insert(
                    relative
                        .to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/"),
                );
            }
        }
    }
    ensure!(
        found,
        "no V8 coverage written; run a Node workload that inherits NODE_V8_COVERAGE"
    );
    let mut units = Vec::new();
    let mut unobserved_units = Vec::new();
    let mut total_calls = 0;
    for (unit, by_function) in analysis.units.into_iter().zip(counts) {
        if by_function.is_empty() {
            unobserved_units.push(unit.id);
            continue;
        }
        let mut calls = 0;
        let mut functions = Vec::new();
        for ((file, start_offset, name), n) in by_function {
            add(&mut calls, n)?;
            functions.push(Function {
                file,
                name,
                start_offset,
                calls: n,
            });
        }
        // Stable sort preserves file/offset/name order for ties.
        functions.sort_by_key(|f| std::cmp::Reverse(f.calls));
        add(&mut total_calls, calls)?;
        units.push(Unit {
            id: unit.id,
            status: unit.status,
            bridgeable: unit.bridgeable,
            calls,
            functions,
        });
    }
    ensure!(
        total_calls > 0,
        "no function calls observed in analyzed TS/JS units; run the original source, not a bundle or just module imports"
    );
    units.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.id.cmp(&b.id)));
    unobserved_units.sort();
    Ok(Report {
        schema: SCHEMA,
        language,
        total_calls,
        units,
        unobserved_units,
        unmapped_files,
    })
}

pub fn markdown(report: &Report) -> String {
    let mut text = format!(
        "# Original TS/JS workload: {} observed function calls\n\n\
         Ranked by calls, including internal calls, not CPU time or readiness.\n\n",
        report.total_calls
    );
    for unit in &report.units {
        text.push_str(&format!(
            "- {} calls: `{}` ({}, {} bridgeable exports)\n",
            unit.calls,
            unit.id,
            unit.status.label(),
            unit.bridgeable
        ));
    }
    text.push_str(&format!(
        "\n{} units without observed calls; {} repository scripts outside analyzed units. \
         Unobserved does not mean unused. See `--json` for files and functions.\n",
        report.unobserved_units.len(),
        report.unmapped_files.len()
    ));
    text
}
