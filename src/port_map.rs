use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::analyze::Status;
use crate::bridge::{MANIFEST, Manifest, SCHEMA};
use crate::front_door::APP_DIR;
use crate::harness::CASES;
use crate::recording;

pub const MAP_FILE: &str = "rust/PORT_MAP.md";

#[derive(Debug, Serialize)]
pub struct PortMap {
    /// Version of this JSON ([`crate::state::schema`]).
    pub schema: String,
    pub root: PathBuf,
    pub ports: Vec<Port>,
    pub not_ported: Vec<Unported>,
    pub glue: Vec<Glue>,
    /// Port folders whose manifest could not be read. `map` has to skip them, and a
    /// skipped port is not a missing port: the file says so instead of listing the unit as unported.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crate_errors: Vec<String>,
    /// Units a broken manifest still names: they are covered, so they belong in the total even
    /// though no `Port` could be built for them.
    #[serde(skip_serializing_if = "is_zero")]
    pub covered_by_broken: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analyze_error: Option<String>,
    /// `analyze`'s warning when the folder has no source file of a supported language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_source: Option<String>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// `Kind`'s own serde name (`"c-abi"` for `Kind::CAbi`), matching the manifest and `bridge
/// --kind`, rather than `Debug`'s `"cabi"`.
fn kind_str(kind: crate::bridge::Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{kind:?}").to_lowercase())
}

#[derive(Debug, Serialize)]
pub struct Port {
    pub unit: String,
    #[serde(rename = "crate")]
    pub crate_dir: String,
    /// The language id (`ts`, `python`, ...); `language_name` is how people write it.
    pub language: String,
    pub language_name: String,
    pub kind: String,
    /// The port version now ([`crate::state::port_version`]); a saved gate or diff with another
    /// `port` was made before the port last changed.
    pub port: String,
    /// The original calls the port now (`enable` added its block).
    pub enabled: bool,
    pub in_rust: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub in_python: Vec<String>,
    pub kept_in_original: Vec<String>,
    pub cases: usize,
    pub recording_bytes: u64,
    pub recorded: bool,
    pub can_enable: bool,
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_diff: Option<(usize, usize)>,
    /// When that diff ran and on which port version, from `.python-anything/last-diff.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_diff_at: Option<Saved>,
    /// The last `gate`, from `.python-anything/last-gate.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_gate: Option<LastGate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_bench: Option<LastBench>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_upstream: Option<String>,
    /// Why the recording cannot be trusted besides a changed original: its fingerprint file is
    /// missing, recorded cases were edited or removed, a case was dropped. `map --check` fails on
    /// any, as it does on a changed original.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recording_problems: Vec<String>,
    /// The last `enable`, `disable`, `app wire` or `app lift` of this crate in the audit log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_change: Option<crate::audit::Entry>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct Saved {
    pub at: String,
    pub port: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct LastGate {
    pub passed: bool,
    #[serde(default)]
    pub failed: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behavior: Option<crate::audit::Count>,
    pub at: String,
    pub port: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LastBench {
    pub speedup: f64,
    pub at: String,
    pub port: String,
}

#[derive(Debug, Serialize)]
pub struct Unported {
    pub unit: String,
    pub loc: usize,
    pub readiness: u32,
    pub exports: usize,
    /// `analyze`'s verdict: ready, caution, blocked or keep.
    pub status: Status,
    /// Why `analyze` calls it blocked or keep, when it says.
    pub reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Glue {
    pub file: String,
    pub falls_back: bool,
}

impl PortMap {
    /// Units with at least one port. `ports` has a row per crate, and one unit can have several
    /// (napi and wasm, or a second `bridge --out`).
    pub fn ported_units(&self) -> usize {
        let mut units: Vec<&str> = self.ports.iter().map(|p| p.unit.as_str()).collect();
        units.sort_unstable();
        units.dedup();
        units.len()
    }

    pub fn changed(&self) -> usize {
        self.ports
            .iter()
            .filter(|p| p.changed_upstream.is_some())
            .count()
    }

    /// Ports whose recording cannot be trusted for another reason than a changed original
    /// (`recording::verify`): `map --check` fails on these too.
    pub fn untrusted(&self) -> usize {
        self.ports
            .iter()
            .filter(|p| !p.recording_problems.is_empty())
            .count()
    }

    /// `analyze` found no source of a supported language, and nothing else would go in the map:
    /// no port, no unit, no whole-app glue and no crate folder that could not be read.
    fn nothing_to_map(&self) -> bool {
        self.no_source.is_some()
            && self.ports.is_empty()
            && self.not_ported.is_empty()
            && self.covered_by_broken == 0
            && self.glue.is_empty()
            && self.crate_errors.is_empty()
            && self.analyze_error.is_none()
    }
}

pub fn map(root: &Path, extra: &[PathBuf]) -> Result<PortMap> {
    // `no folder <root>` for a missing folder, as `analyze` says it. The paths in the map keep
    // `std::fs::canonicalize`'s form, as the `--crates` folders below do.
    crate::walk::resolve_root(root)?;
    let root =
        std::fs::canonicalize(root).with_context(|| format!("mapping {}", root.display()))?;
    // A file is not a repository: `analyze` says so, and a map over a file used to come out empty
    // and exit 0, or fail on the first directory read without naming what it read.
    if !root.is_dir() {
        bail!(
            "{} is a file; `map` takes the folder of a project's source code",
            root.display()
        );
    }
    // A crate folder made by `bridge` stands for its original's repository, as it does for
    // `log` and `rules`: mapping the crate itself would analyze its generated code and list
    // its wrapper as a unit not ported yet. Any other folder stands for itself.
    let root = crate::rules::repo_of(&root);
    let root =
        std::fs::canonicalize(&root).with_context(|| format!("mapping {}", root.display()))?;
    let mut crate_dirs = manifests(&root);
    for dir in extra {
        crate::walk::require_existing_path(dir, " (`--crates` takes folders)")?;
        let dir =
            std::fs::canonicalize(dir).with_context(|| format!("mapping {}", dir.display()))?;
        if !dir.is_dir() {
            bail!("{} is a file; `--crates` takes folders", dir.display());
        }
        crate_dirs.extend(manifests(&dir));
    }
    crate_dirs.sort();
    crate_dirs.dedup();

    let log = crate::audit::read(&root)
        .map(|log| log.entries)
        .unwrap_or_default();
    let mut ports = Vec::new();
    let mut crate_errors = Vec::new();
    let mut covered_by_broken: Vec<String> = Vec::new();
    for dir in crate_dirs {
        let m = match Manifest::load(&dir) {
            Ok(m) => m,
            Err(e) => {
                // The manifest did not load, but its JSON can still say what it covers and where:
                // a folder that belongs to another repository stays skipped without a word, and a
                // local one still covers its unit, so the unit is not reported as unported.
                let raw: Option<serde_json::Value> = std::fs::read_to_string(dir.join(MANIFEST))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok());
                // Foreign only when the root actually resolves somewhere else: a `root` that does
                // not exist says nothing about ownership, and its unit still belongs here.
                let foreign = raw
                    .as_ref()
                    .and_then(|v| v["root"].as_str())
                    .and_then(|r| std::fs::canonicalize(dir.join(r)).ok())
                    .is_some_and(|resolved| resolved != root);
                let other_schema = raw
                    .as_ref()
                    .and_then(|v| v["schema"].as_str())
                    .is_some_and(|s| s != SCHEMA);
                if foreign || other_schema {
                    continue;
                }
                if let Some(unit) = raw.as_ref().and_then(|v| v["unit"].as_str()) {
                    covered_by_broken.push(unit.to_string());
                }
                // With `/` on every OS, as a readable port's `crate_dir` is.
                let shown = dir
                    .strip_prefix(&root)
                    .unwrap_or(&dir)
                    .to_string_lossy()
                    .replace('\\', "/");
                crate_errors.push(format!("`{shown}`: {e:#}"));
                continue;
            }
        };
        if std::fs::canonicalize(&m.root).ok().as_deref() != Some(root.as_path()) {
            continue;
        }
        ports.push(port(&root, &dir, &m, &log));
    }
    ports.sort_by(|a, b| a.unit.cmp(&b.unit).then(a.crate_dir.cmp(&b.crate_dir)));

    let mut no_source = None;
    let (not_ported, broken_units, analyze_error) = match crate::analyze::analyze(&root) {
        Ok(report) => {
            no_source = report.no_source_warning().map(str::to_string);
            let order = |id: &str| {
                report
                    .start_here
                    .iter()
                    .position(|s| s == id)
                    .unwrap_or(usize::MAX)
            };
            let unported: Vec<_> = report
                .units
                .iter()
                .filter(|u| !ports.iter().any(|p| covers(&p.unit, &u.id, &u.files)))
                .collect();
            // A unit a broken manifest still names is covered, but it is still a unit of this
            // repository: the report counts it, or the summary reads as if it did not exist.
            let (covered, mut units): (Vec<_>, Vec<_>) = unported.into_iter().partition(|u| {
                covered_by_broken
                    .iter()
                    .any(|unit| covers(unit, &u.id, &u.files))
            });
            units.sort_by(|a, b| {
                order(&a.id)
                    .cmp(&order(&b.id))
                    .then(b.priority.cmp(&a.priority))
                    .then(a.id.cmp(&b.id))
            });
            let units = units
                .into_iter()
                .map(|u| Unported {
                    unit: u.id.clone(),
                    loc: u.loc,
                    readiness: u.readiness,
                    exports: u.exports,
                    status: u.status,
                    reasons: u.reasons.clone(),
                })
                .collect();
            (units, covered.len(), None)
        }
        Err(e) => (Vec::new(), 0, Some(format!("{e:#}"))),
    };

    Ok(PortMap {
        schema: crate::state::schema("map"),
        glue: glue(&root),
        root,
        ports,
        not_ported,
        crate_errors,
        covered_by_broken: broken_units,
        analyze_error,
        no_source,
    })
}

fn covers(unit: &str, id: &str, files: &[String]) -> bool {
    unit == id || files.iter().any(|f| f == unit)
}

fn port(root: &Path, dir: &Path, m: &Manifest, log: &[crate::audit::Entry]) -> Port {
    let ported = m
        .exports
        .iter()
        .map(|f| f.name.clone())
        .chain(m.classes.iter().map(|c| c.name.clone()))
        .collect();
    let (in_rust, in_python) = if m.kind == crate::bridge::Kind::PyWorker {
        (Vec::new(), ported)
    } else {
        (ported, Vec::new())
    };
    let kept_in_original = m.js_only.iter().map(|j| j.name.clone()).collect();
    let mut files: Vec<String> = m
        .exports
        .iter()
        .map(|f| f.file.clone())
        .chain(m.classes.iter().map(|c| c.file.clone()))
        .chain(m.js_only.iter().map(|j| j.file.clone()))
        .filter(|f| !f.is_empty())
        .collect();
    files.sort();
    files.dedup();
    let cases = std::fs::read_to_string(dir.join(CASES))
        .map(|t| t.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let crate_dir = dir
        .strip_prefix(root)
        .unwrap_or(dir)
        .to_string_lossy()
        .replace('\\', "/");
    let logged_dir = match dir.strip_prefix(root) {
        Ok(_) => crate_dir.clone(),
        Err(_) => crate::shadow::relative(root, dir),
    };
    Port {
        unit: m.unit.clone(),
        last_change: crate::audit::last_switch(log, &logged_dir, &m.crate_name).cloned(),
        crate_dir,
        language: format!("{:?}", m.language).to_lowercase(),
        language_name: m.language.name().to_string(),
        kind: kind_str(m.kind),
        port: crate::state::port_version(dir),
        enabled: crate::enable::is_supported(m) && crate::enable::is_enabled(dir).unwrap_or(false),
        in_rust,
        in_python,
        kept_in_original,
        cases,
        recording_bytes: std::fs::metadata(dir.join(CASES)).map_or(0, |f| f.len()),
        recorded: dir.join(recording::RECORDED_FROM).is_file(),
        can_enable: crate::enable::is_supported(m),
        files,
        last_diff: recording::last_diff(dir),
        last_diff_at: crate::state::load(dir, crate::state::LAST_DIFF),
        last_gate: crate::state::load(dir, crate::state::LAST_GATE),
        last_bench: if m.kind == crate::bridge::Kind::PyWorker {
            None
        } else {
            last_bench(dir)
        },
        changed_upstream: recording::stale(dir, m),
        recording_problems: recording::verify(
            dir,
            m,
            recording::VerifyOptions {
                per_export: false,
                accept_dropped: crate::gate::tests_baseline(dir).and_then(|b| b.dropped_accepted),
                runtime: false,
            },
        )
        .problems
        .into_iter()
        .filter(|p| !recording::is_stale_problem(p))
        .collect(),
    }
}
fn last_bench(dir: &Path) -> Option<LastBench> {
    let card: serde_json::Value = crate::state::load(dir, "report/report.json")?;
    if card["schema"] != crate::card::SCHEMA {
        return None;
    }
    let bench = card["bench"].as_array()?;
    if bench.iter().all(|b| b["failing"].as_bool() == Some(true)) {
        return None;
    }
    Some(LastBench {
        speedup: card["speedup"]
            .as_f64()
            .filter(|s| s.is_finite() && *s > 0.0)?,
        at: card["at"].as_str()?.to_string(),
        port: card["port"].as_str()?.to_string(),
    })
}

fn manifests(dir: &Path) -> Vec<PathBuf> {
    ignore::WalkBuilder::new(dir)
        .hidden(false)
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some("node_modules" | "target" | ".git" | "vendor" | ".venv" | "venv")
            )
        })
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.file_name() == MANIFEST && e.file_type().is_some_and(|t| t.is_file()))
        .filter_map(|e| e.path().parent().map(Path::to_path_buf))
        .collect()
}

fn glue(root: &Path) -> Vec<Glue> {
    let python = crate::front_door::python::active(root).unwrap_or(false);
    let (folder, ext) = if python {
        ("python/app/units".to_string(), "py")
    } else {
        (format!("{APP_DIR}/src/units"), "rs")
    };
    let units = root.join(&folder);
    let Ok(entries) = std::fs::read_dir(&units) else {
        return Vec::new();
    };
    let mut glue: Vec<Glue> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == ext) && e.file_name() != "mod.rs")
        .map(|e| Glue {
            file: format!("{folder}/{}", e.file_name().to_string_lossy()),
            falls_back: std::fs::read_to_string(e.path()).is_ok_and(|t| {
                t.contains(if python {
                    "NotImplemented"
                } else {
                    "original::"
                })
            }),
        })
        .collect();
    glue.sort_by(|a, b| a.file.cmp(&b.file));
    glue
}

/// The status word `analyze` uses, for the table and the list under it.
fn status_name(status: Status) -> &'static str {
    match status {
        Status::Ready => "ready",
        Status::Caution => "caution",
        Status::Blocked => "blocked",
        Status::Keep => "keep",
    }
}

pub fn markdown(map: &PortMap) -> String {
    markdown_with(map, Path::new("."), true)
}

pub fn markdown_with(map: &PortMap, repo: &Path, written: bool) -> String {
    let mut out = String::new();
    let _ = render(&mut out, map, repo, written);
    out
}

/// Write `PORT_MAP.md` in the mapped repository’s workspace and return its path.
/// A folder with nothing to map is refused before anything is created: the map would hold one
/// line, and a workspace in a docs folder or a mistyped path looks like the start of a port.
/// A map written before is left as it was, and the refusal says so.
pub fn write(map: &PortMap, repo: &Path) -> Result<PathBuf> {
    let file = crate::workspace::target(&map.root, MAP_FILE);
    let path = map.root.join(&file);
    if map.nothing_to_map() {
        let file = crate::workspace::source(&map.root, MAP_FILE);
        let kept = if map.root.join(&file).exists() {
            format!("left the existing {file} as it was")
        } else {
            format!("wrote no {file}")
        };
        bail!(
            "nothing to map under `{}`: {}; {kept}",
            crate::app::cli_path(repo),
            crate::analyze::NO_SOURCE
        );
    }
    crate::obligations::standing::write_in_repo(&map.root, &file, &markdown_with(map, repo, true))?;
    Ok(path)
}

fn render(out: &mut String, map: &PortMap, repo: &Path, written: bool) -> std::fmt::Result {
    let name = map.root.file_name().map_or_else(
        || map.root.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    writeln!(out, "# Port map: {name}\n")?;
    // "0 of 0 units have a Rust port" reads like a finished, empty port, where the path is most
    // likely wrong or `analyze` skipped every file (ignore rules, compiled files only).
    let cli_repo = crate::app::cli_path(repo);
    if map.nothing_to_map() {
        // No offer to write the map either: there is nothing to put in it.
        return writeln!(
            out,
            "Nothing to map under `{cli_repo}`: {}.",
            crate::analyze::NO_SOURCE
        );
    }
    let ported = map.ported_units();
    let target = if map.ports.iter().any(|p| p.kind == "py-worker") {
        if map.ports.iter().all(|p| p.kind == "py-worker") {
            "Python"
        } else {
            "Python or Rust"
        }
    } else if map.ports.is_empty() && crate::workspace::dir(&map.root) == "python" {
        "Python"
    } else {
        "Rust"
    };
    let total = ported + map.not_ported.len() + map.covered_by_broken;
    if total == 0 && map.analyze_error.is_none() {
        writeln!(
            out,
            "`analyze` found no unit to port under `{cli_repo}`, and no unit has a {target} port: \
             `python-anything analyze {cli_repo}` says why.\n"
        )?;
    } else {
        write!(
            out,
            "{} of {} {} a {target} port",
            ported,
            if map.analyze_error.is_some() {
                "the".to_string()
            } else {
                total.to_string()
            },
            // One unit reads "1 of 1 unit has", not "units have".
            if total == 1 && map.analyze_error.is_none() {
                "unit has"
            } else {
                "units have"
            }
        )?;
        match map.changed() {
            _ if map.ports.is_empty() => writeln!(out, ".\n")?,
            0 if !map.ports.iter().any(|p| p.recorded) => writeln!(out, "; none recorded yet.\n")?,
            0 => writeln!(out, "; no original changed since it was recorded.\n")?,
            1 => writeln!(
                out,
                "; **1 changed upstream** since it was recorded: re-record it and run `diff`.\n"
            )?,
            n => writeln!(
                out,
                "; **{n} changed upstream** since they were recorded: re-record them and run `diff`.\n"
            )?,
        }
    }

    if map.untrusted() > 0 {
        writeln!(
            out,
            "**{} {} cannot be trusted** (fingerprint missing, cases edited, removed or dropped): `python-anything record` it again.\n",
            map.untrusted(),
            if map.untrusted() == 1 {
                "recording"
            } else {
                "recordings"
            }
        )?;
    }

    let links = Links::new(map, written);
    progress(out, map, total)?;
    next_line(out, map, repo)?;

    if !map.crate_errors.is_empty() {
        writeln!(out, "## Crate folders that could not be read\n")?;
        writeln!(
            out,
            "A port folder whose manifest does not parse: fix its `python-anything.json` and run `map` again. A unit the file still names is not listed as unported, so it does not read as work to do:\n"
        )?;
        for e in &map.crate_errors {
            writeln!(out, "- {e}")?;
        }
        writeln!(out)?;
    }

    writeln!(out, "## Ports\n")?;
    if map.ports.is_empty() {
        writeln!(out, "None yet: `python-anything bridge` starts one.\n")?;
    } else {
        writeln!(
            out,
            "| Unit | Crate | Status | Cases | Last diff | Last gate | Next step |"
        )?;
        writeln!(out, "| --- | --- | --- | ---: | ---: | --- | --- |")?;
        for p in &map.ports {
            let mut status = stage(p).word().to_string();
            if p.enabled {
                status.push_str(", switched on");
            }
            writeln!(
                out,
                "| {} | {} | {status} | {} | {} | {} | {} |",
                links.unit(&p.unit),
                links.krate(&p.crate_dir, ""),
                p.cases,
                diff_cell(p),
                gate_cell(p),
                next_step(p).unwrap_or_else(|| "none".into()),
            )?;
        }
        writeln!(out)?;
    }
    if !map.glue.is_empty() {
        writeln!(out, "## Whole app\n")?;
        writeln!(out, "| Glue | Runs |")?;
        writeln!(out, "| --- | --- |")?;
        for g in &map.glue {
            writeln!(
                out,
                "| `{}` | {} |",
                g.file,
                match (g.file.ends_with(".py"), g.falls_back) {
                    (true, true) => "Python glue with a placeholder or explicit fallback",
                    (true, false) => "Python glue",
                    (false, true) => "Rust, handing some cases to the original",
                    (false, false) => "Rust only",
                }
            )?;
        }
        writeln!(out)?;
    }

    writeln!(out, "## Not ported yet\n")?;
    if let Some(e) = &map.analyze_error {
        writeln!(out, "`analyze` could not list the units: {e}\n")?;
    } else if total == 0 {
        writeln!(out, "No unit to port was found.\n")?;
    } else if map.not_ported.is_empty() {
        writeln!(out, "Every unit `analyze` found has a port.\n")?;
    } else {
        writeln!(out, "In the order `analyze` suggests.\n")?;
        writeln!(out, "| Unit | Status | Lines | Exports | Readiness |")?;
        writeln!(out, "| --- | --- | ---: | ---: | ---: |")?;
        for u in &map.not_ported {
            writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                links.unit(&u.unit),
                status_name(u.status),
                u.loc,
                u.exports,
                u.readiness
            )?;
        }
        writeln!(out)?;
        // A unit that stays in the original is not work to do: say so in its own short list,
        // with the reason `analyze` gave, or the table above reads as remaining work.
        let left: Vec<&Unported> = map
            .not_ported
            .iter()
            .filter(|u| !matches!(u.status, Status::Keep | Status::Blocked))
            .collect();
        let stays: Vec<&Unported> = map
            .not_ported
            .iter()
            .filter(|u| matches!(u.status, Status::Keep | Status::Blocked))
            .collect();
        if !stays.is_empty() {
            writeln!(
                out,
                "{} of these {} no port on purpose ({} blocked, {} kept in the original), so {} {} left to port:\n",
                stays.len(),
                // "of these units" keeps its plural noun however many stayed, so only the verb
                // agrees with the count: "1 of these units has", "2 of these units have".
                if stays.len() == 1 {
                    "units has"
                } else {
                    "units have"
                },
                map.not_ported
                    .iter()
                    .filter(|u| matches!(u.status, Status::Blocked))
                    .count(),
                map.not_ported
                    .iter()
                    .filter(|u| matches!(u.status, Status::Keep))
                    .count(),
                left.len(),
                if left.len() == 1 {
                    "unit is"
                } else {
                    "units are"
                },
            )?;
            for u in stays {
                let why = if u.reasons.is_empty() {
                    String::new()
                } else {
                    let reasons: Vec<&str> =
                        u.reasons.iter().map(|n| n.trim_end_matches('.')).collect();
                    format!(", {}", reasons.join("; "))
                };
                writeln!(out, "- `{}`: {}{why}", u.unit, status_name(u.status))?;
            }
            writeln!(out)?;
        }
    }
    details(out, map, &links)?;
    let cmd = format!(
        "python-anything map{} --write",
        crate::app::cli_root_arg(repo)
    );
    if written {
        writeln!(
            out,
            "Regenerate with `{cmd}`. Commit this file: when the original changes \
             upstream, the next map marks every port whose recording it outdated."
        )
    } else {
        let file = crate::workspace::target(&map.root, MAP_FILE);
        writeln!(
            out,
            "Write `{file}` with `{cmd}`: when the original changes \
             upstream, the next map marks every port whose recording it outdated."
        )
    }
}

struct Links<'a> {
    root: &'a Path,
    base: &'static str,
}

impl Links<'_> {
    fn new(map: &PortMap, written: bool) -> Links<'_> {
        Links {
            root: &map.root,
            base: if written { "../" } else { "" },
        }
    }

    fn path(&self, rel: &str, shown: &str) -> String {
        let rel_path = Path::new(rel);
        if rel.is_empty() || rel_path.is_absolute() || !self.root.join(rel_path).exists() {
            return format!("`{shown}`");
        }
        let target = rel
            .replace(' ', "%20")
            .replace('(', "%28")
            .replace(')', "%29");
        format!("[`{shown}`]({}{target})", self.base)
    }

    fn unit(&self, unit: &str) -> String {
        self.path(unit, unit)
    }

    fn krate(&self, crate_dir: &str, file: &str) -> String {
        if file.is_empty() {
            self.path(crate_dir, crate_dir)
        } else {
            self.path(&format!("{crate_dir}/{file}"), file)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Untrusted,
    NotRecorded,
    Changed,
    Recorded,
    Differs,
    Matching,
    GateFailed,
    GatePassed,
}

impl Stage {
    fn word(self) -> &'static str {
        match self {
            Stage::Untrusted => "recording not trusted",
            Stage::NotRecorded => "not recorded",
            Stage::Changed => "original changed",
            Stage::Recorded => "recorded",
            Stage::Differs => "differs",
            Stage::Matching => "matching",
            Stage::GateFailed => "gate failed",
            Stage::GatePassed => "gate passed",
        }
    }

    fn urgency(self) -> u8 {
        match self {
            Stage::Untrusted => 0,
            Stage::Changed => 1,
            Stage::GateFailed => 2,
            Stage::Differs => 3,
            Stage::Matching => 4,
            Stage::Recorded => 5,
            Stage::NotRecorded => 6,
            Stage::GatePassed => 7,
        }
    }

    fn recorded(self) -> bool {
        matches!(
            self,
            Stage::Recorded
                | Stage::Differs
                | Stage::Matching
                | Stage::GateFailed
                | Stage::GatePassed
        )
    }
}

fn current_diff(p: &Port) -> Option<(usize, usize)> {
    p.last_diff
        .filter(|_| p.last_diff_at.as_ref().is_none_or(|s| s.port == p.port))
}

fn stage(p: &Port) -> Stage {
    if !p.recording_problems.is_empty() {
        return Stage::Untrusted;
    }
    if !p.recorded {
        return Stage::NotRecorded;
    }
    if p.changed_upstream.is_some() {
        return Stage::Changed;
    }
    if let Some(gate) = p.last_gate.as_ref().filter(|g| g.port == p.port) {
        return if gate.passed {
            Stage::GatePassed
        } else {
            Stage::GateFailed
        };
    }
    match current_diff(p) {
        Some((matched, total)) if total > 0 && matched == total => Stage::Matching,
        Some((_, total)) if total > 0 => Stage::Differs,
        _ => Stage::Recorded,
    }
}

fn matches_original(p: &Port) -> bool {
    let s = stage(p);
    s == Stage::GatePassed
        || (s.recorded() && current_diff(p).is_some_and(|(m, t)| t > 0 && m == t))
}

fn next_step(p: &Port) -> Option<String> {
    let c = crate::app::cli_path(&p.crate_dir);
    Some(match stage(p) {
        Stage::Untrusted | Stage::NotRecorded => {
            format!("record it with `python-anything record {c}`")
        }
        Stage::Changed => {
            format!("record it again with `python-anything record {c}`, then diff it")
        }
        Stage::Recorded => format!("diff it with `python-anything diff {c}`"),
        Stage::Differs => format!("fix the port until `python-anything diff {c}` matches"),
        Stage::Matching => format!("gate it with `python-anything gate {c}`"),
        Stage::GateFailed => {
            let failed = p.last_gate.as_ref().map(|g| list(&g.failed));
            match failed.filter(|f| f != "-") {
                Some(f) => format!("fix {f}, then run `python-anything gate {c}`"),
                None => format!("fix the port, then run `python-anything gate {c}`"),
            }
        }
        Stage::GatePassed if p.can_enable && !p.enabled => {
            format!("switch it on with `python-anything enable {c}`")
        }
        Stage::GatePassed if p.kind == "py-worker" => return None,
        Stage::GatePassed if p.last_bench.is_none() => {
            format!("measure the speedup with `python-anything report {c}`")
        }
        Stage::GatePassed => return None,
    })
}

fn previous(saved_port: &str, p: &Port) -> &'static str {
    if saved_port == p.port {
        ""
    } else {
        " (previous port)"
    }
}

/// `229/229 cases match`, `1/1 case matches`: the noun comes from `report::count` and only the
/// verb is left to agree with the same `total`, as `diff` prints its verdict, so a port recorded
/// with one case does not read `1/1 cases match` on the `- **Last diff:**` line.
fn matched_cases(matched: usize, total: usize) -> String {
    format!(
        "{matched}/{} {}",
        crate::report::count(total, "case"),
        if total == 1 { "matches" } else { "match" }
    )
}

fn date(at: &str) -> &str {
    at.get(..10).unwrap_or(at)
}

fn diff_cell(p: &Port) -> String {
    p.last_diff.map_or_else(
        || "not run".into(),
        |(m, t)| {
            let prev = p.last_diff_at.as_ref().map_or("", |s| previous(&s.port, p));
            format!("{m}/{t}{prev}")
        },
    )
}

fn gate_cell(p: &Port) -> String {
    p.last_gate.as_ref().map_or_else(
        || "not run".into(),
        |gate| {
            let outcome = if gate.passed { "passed" } else { "failed" };
            format!("{outcome}{}", previous(&gate.port, p))
        },
    )
}

fn original_cell(p: &Port) -> String {
    if !p.recording_problems.is_empty() {
        format!(
            "**cannot be trusted**: `python-anything record {}`",
            crate::app::cli_path(&p.crate_dir)
        )
    } else if !p.recorded {
        "not recorded".into()
    } else if p.changed_upstream.is_some() {
        format!(
            "**changed**: `python-anything record {}`",
            crate::app::cli_path(&p.crate_dir)
        )
    } else {
        "unchanged".into()
    }
}

fn noun(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

fn bar(n: usize, of: usize) -> String {
    const WIDTH: usize = 20;
    let share = |scale: usize| {
        let rounded = (n * scale + of / 2) / of;
        if n > 0 && rounded == 0 {
            1
        } else if n < of && rounded == scale {
            scale - 1
        } else {
            rounded
        }
    };
    let filled = share(WIDTH);
    format!(
        "`{}{}` {}%",
        "█".repeat(filled),
        "░".repeat(WIDTH - filled),
        share(100)
    )
}

fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} {}", if bytes == 1 { "byte" } else { "bytes" })
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    }
}

fn progress(out: &mut String, map: &PortMap, total: usize) -> std::fmt::Result {
    let mut rows: Vec<(&str, usize, usize, &str, &str)> = Vec::new();
    if map.analyze_error.is_none() && total > 0 {
        rows.push(("Ported", map.ported_units(), total, "unit", "units"));
    }
    let ports = map.ports.len();
    if ports > 0 {
        let count = |f: &dyn Fn(&Port) -> bool| map.ports.iter().filter(|p| f(p)).count();
        rows.push((
            "Recorded",
            count(&|p| stage(p).recorded()),
            ports,
            "port",
            "ports",
        ));
        rows.push((
            "Matching the original",
            count(&matches_original),
            ports,
            "port",
            "ports",
        ));
        rows.push((
            "Gate passed",
            count(&|p| stage(p) == Stage::GatePassed),
            ports,
            "port",
            "ports",
        ));
        let switchable = count(&|p| p.can_enable);
        if switchable > 0 {
            rows.push((
                "Switched on",
                count(&|p| p.can_enable && p.enabled),
                switchable,
                "port",
                "ports",
            ));
        }
    }
    if rows.is_empty() {
        return Ok(());
    }
    writeln!(out, "| Stage | Done | Progress |")?;
    writeln!(out, "| --- | ---: | --- |")?;
    for (name, n, of, one, many) in rows {
        writeln!(
            out,
            "| {name} | {n} of {of} {} | {} |",
            noun(of, one, many),
            bar(n, of)
        )?;
    }
    writeln!(out)
}

fn next_line(out: &mut String, map: &PortMap, repo: &Path) -> std::fmt::Result {
    let mut steps: Vec<(u8, &Port, String)> = map
        .ports
        .iter()
        .filter_map(|p| next_step(p).map(|s| (stage(p).urgency(), p, s)))
        .collect();
    steps.sort_by_key(|(urgency, _, _)| *urgency);
    if let Some((_, p, step)) = steps.first() {
        write!(out, "**Next:** `{}` ({}): {step}.", p.unit, stage(p).word())?;
        let more = steps.len() - 1;
        if more > 0 {
            write!(
                out,
                " {more} more {} a next step in the table below.",
                noun(more, "port has", "ports have")
            )?;
        }
        return writeln!(out, "\n");
    }
    if map.analyze_error.is_some() {
        return Ok(());
    }
    let first_left = map
        .not_ported
        .iter()
        .find(|u| !matches!(u.status, Status::Keep | Status::Blocked));
    if let Some(u) = first_left {
        if repo.join(MANIFEST).is_file() {
            writeln!(
                out,
                "**Next:** port `{}`, the unit `analyze` suggests first.\n",
                u.unit
            )
        } else {
            writeln!(
                out,
                "**Next:** port `{}`, the unit `analyze` suggests first: `python-anything bridge {} {}`.\n",
                u.unit,
                crate::app::cli_path(repo),
                crate::app::cli_arg(&u.unit)
            )
        }
    } else if !map.ports.is_empty() {
        writeln!(
            out,
            "**Next:** nothing left. Every port passed its gate, and every other unit stays in the original on purpose.\n"
        )
    } else {
        Ok(())
    }
}

fn details(out: &mut String, map: &PortMap, links: &Links) -> std::fmt::Result {
    if map.ports.is_empty() {
        return Ok(());
    }
    writeln!(out, "## Port details\n")?;
    for p in &map.ports {
        writeln!(out, "### `{}` in `{}`\n", p.unit, p.crate_dir)?;
        let mut status = stage(p).word().to_string();
        if p.enabled {
            status.push_str(", switched on");
        }
        writeln!(out, "- **Status:** {status}")?;
        if let Some(step) = next_step(p) {
            writeln!(out, "- **Next step:** {step}")?;
        }
        let sources: Vec<String> = if p.files.is_empty() {
            vec![links.unit(&p.unit)]
        } else {
            p.files.iter().map(|f| links.unit(f)).collect()
        };
        writeln!(out, "- **Source:** {}", sources.join(", "))?;
        let port_file = if p.kind == "py-worker" {
            Manifest::load(&map.root.join(&p.crate_dir))
                .map(|m| format!("{}/port.py", crate::py_worker::package(&m)))
                .unwrap_or_else(|_| "pyproject.toml".to_owned())
        } else {
            "src/port.rs".to_owned()
        };
        let crate_files: Vec<String> = [port_file.as_str(), CASES, MANIFEST, "report/REPORT.md"]
            .iter()
            .filter(|f| {
                let dir = Path::new(&p.crate_dir);
                let dir = if dir.is_absolute() {
                    dir.to_path_buf()
                } else {
                    links.root.join(dir)
                };
                dir.join(f).is_file()
            })
            .map(|f| links.krate(&p.crate_dir, f))
            .collect();
        write!(
            out,
            "- **Crate:** {}, {} (`{}`)",
            links.krate(&p.crate_dir, ""),
            p.language_name,
            p.kind
        )?;
        if crate_files.is_empty() {
            writeln!(out)?;
        } else {
            writeln!(out, ": {}", crate_files.join(", "))?;
        }
        if p.cases == 0 {
            writeln!(out, "- **Recording:** no cases yet")?;
        } else {
            writeln!(
                out,
                "- **Recording:** {} {}, {}",
                p.cases,
                noun(p.cases, "case", "cases"),
                size(p.recording_bytes)
            )?;
        }
        writeln!(out, "- **Original:** {}", original_cell(p))?;
        let last_diff = match (p.last_diff, &p.last_diff_at) {
            (None, _) => "not run".to_string(),
            (Some((m, t)), None) => matched_cases(m, t),
            (Some((m, t)), Some(at)) => format!(
                "{}, {}{}",
                matched_cases(m, t),
                date(&at.at),
                previous(&at.port, p)
            ),
        };
        writeln!(out, "- **Last diff:** {last_diff}")?;
        let last_gate = p.last_gate.as_ref().map_or_else(
            || "not run".to_string(),
            |g| {
                let mut s = if g.passed {
                    "passed".to_string()
                } else if g.failed.is_empty() {
                    "failed".to_string()
                } else {
                    format!("failed ({})", list(&g.failed))
                };
                if let Some(b) = &g.behavior {
                    let _ = write!(s, ", {}/{} cases match", b.matched, b.total);
                }
                let _ = write!(s, ", {}{}", date(&g.at), previous(&g.port, p));
                s
            },
        );
        writeln!(out, "- **Last gate:** {last_gate}")?;
        if p.kind == "py-worker" {
            writeln!(out, "- **In Python:** {}", list(&p.in_python))?;
        } else {
            let speed = p.last_bench.as_ref().map_or_else(
                || "not measured (`python-anything report` measures it)".to_string(),
                |b| {
                    format!(
                        "{} (`report`, {}{})",
                        crate::harness::speed_phrase(b.speedup),
                        date(&b.at),
                        previous(&b.port, p)
                    )
                },
            );
            writeln!(out, "- **Speed:** {speed}")?;
            writeln!(out, "- **In Rust:** {}", list(&p.in_rust))?;
        }
        writeln!(
            out,
            "- **Kept in the original:** {}",
            list(&p.kept_in_original)
        )?;
        let switched = if !p.can_enable {
            format!(
                "`enable` does not switch a {} `{}` crate",
                p.language_name, p.kind
            )
        } else if p.enabled {
            "yes".into()
        } else {
            "no".into()
        };
        writeln!(out, "- **Switched on:** {switched}")?;
        let last_change = p.last_change.as_ref().map_or("none".into(), |e| {
            format!("{}: {}", date(&e.time), crate::audit::summary(e))
        });
        writeln!(out, "- **Last change:** {last_change}\n")?;
    }
    Ok(())
}

fn list(items: &[String]) -> String {
    if items.is_empty() {
        "-".into()
    } else {
        items
            .iter()
            .map(|i| format!("`{i}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_map() -> PortMap {
        PortMap {
            schema: crate::state::schema("map"),
            root: PathBuf::from("empty"),
            ports: Vec::new(),
            not_ported: Vec::new(),
            glue: Vec::new(),
            crate_errors: Vec::new(),
            covered_by_broken: 0,
            analyze_error: None,
            no_source: None,
        }
    }

    #[test]
    fn a_unit_that_stays_in_the_original_is_not_counted_as_work_to_do() {
        // `analyze` says why a unit is blocked or kept; without that column and the list under the
        // table, `map` reads as if every unported unit were remaining work.
        let mut map = empty_map();
        map.not_ported = vec![
            Unported {
                unit: "src/util.ts".into(),
                loc: 19,
                readiness: 94,
                exports: 3,
                status: crate::analyze::Status::Ready,
                reasons: Vec::new(),
            },
            Unported {
                unit: "src/view/".into(),
                loc: 3,
                readiness: 100,
                exports: 0,
                status: crate::analyze::Status::Keep,
                reasons: vec!["UI code: keep in the original language.".into()],
            },
            Unported {
                unit: "src/svelte.ts".into(),
                loc: 4,
                readiness: 92,
                exports: 0,
                status: crate::analyze::Status::Blocked,
                reasons: vec!["`svelte` has no Rust equivalent.".into()],
            },
        ];
        let text = markdown(&map);
        assert!(
            text.contains("| Unit | Status | Lines | Exports | Readiness |"),
            "{text}"
        );
        assert!(text.contains("| `src/util.ts` | ready |"), "{text}");
        assert!(text.contains("| `src/view/` | keep |"), "{text}");
        assert!(text.contains("| `src/svelte.ts` | blocked |"), "{text}");
        // The two that stay are named with their reason, and only the ready one counts as work.
        assert!(
            text.contains("2 of these units have no port on purpose (1 blocked, 1 kept in the original), so 1 unit is left to port:"),
            "{text}"
        );
        assert!(
            text.contains("- `src/svelte.ts`: blocked, `svelte` has no Rust equivalent\n"),
            "{text}"
        );
        assert!(
            text.contains("- `src/view/`: keep, UI code: keep in the original language\n"),
            "{text}"
        );
    }

    #[test]
    fn one_unit_that_stays_reads_as_english() {
        // Issue #1836: a single unit printed "1 of these unit has", mixing the plural noun after
        // "these" with a singular verb. Only the verb agrees with the count, and both numbers on
        // the line are checked: one stays, none is left to port.
        let mut map = empty_map();
        map.not_ported = vec![Unported {
            unit: "src/view/".into(),
            loc: 1,
            readiness: 100,
            exports: 0,
            status: crate::analyze::Status::Keep,
            reasons: vec!["UI code: keep in the original language.".into()],
        }];
        let text = markdown(&map);
        assert!(
            text.contains(
                "1 of these units has no port on purpose (0 blocked, 1 kept in the original), \
                 so 0 units are left to port:"
            ),
            "{text}"
        );
        assert!(!text.contains("1 of these unit has"), "{text}");
    }

    #[test]
    fn dropped_cases_a_passing_gate_accepted_do_not_make_the_recording_a_problem() {
        let dir = crate::app::temp_dir("map-accepted-dropped").unwrap();
        std::fs::write(
            dir.join("lib.ts"),
            "export function f(x: number) { return x }\n",
        )
        .unwrap();
        std::fs::write(dir.join(CASES), "{\"fn\":\"f\",\"args\":[1],\"ok\":1}\n").unwrap();
        let m: Manifest = serde_json::from_value(serde_json::json!({
            "schema": crate::bridge::SCHEMA,
            "root": dir,
            "unit": "lib.ts",
            "crate_name": "demo",
            "kind": "napi",
            "exports": [{"name": "f", "file": "lib.ts", "line": 1, "params": [], "returns": "number", "is_async": false}],
        }))
        .unwrap();
        let fingerprint = recording::snapshot(&m).unwrap();
        recording::save_recorded_from(
            &dir,
            &m,
            &fingerprint,
            None,
            serde_json::json!({"generated": 3, "dropped": 2}),
        )
        .unwrap();
        let before = port(&dir, &dir, &m, &[]).recording_problems;
        std::fs::create_dir_all(dir.join(".python-anything")).unwrap();
        std::fs::write(
            dir.join(".python-anything/tests.json"),
            "{\"tests\":0,\"asserts\":0,\"ignored\":0,\"should_panic\":0,\"dropped_accepted\":2}\n",
        )
        .unwrap();
        let after = port(&dir, &dir, &m, &[]).recording_problems;
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            before.iter().any(|p| p.contains("could not record 2")),
            "{before:?}"
        );
        assert!(after.is_empty(), "{after:?}");
    }

    #[test]
    fn an_empty_map_says_no_unit_was_found() {
        // Issue #1444: no "0 of 0" count; `analyze` is the one that says why.
        let text = markdown(&empty_map());
        assert!(
            text.contains(
                "`analyze` found no unit to port under `.`, and no unit has a Rust port: \
                 `python-anything analyze .` says why."
            ),
            "{text}"
        );
        assert!(text.contains("No unit to port was found."), "{text}");
        assert!(!text.contains("0 of 0"), "{text}");
        assert!(!text.contains("nothing to map"), "{text}");
        assert!(
            !text.contains("Every unit `analyze` found has a port."),
            "{text}"
        );
    }

    fn no_source_map() -> PortMap {
        PortMap {
            no_source: Some(format!("{} under x", crate::analyze::NO_SOURCE)),
            ..empty_map()
        }
    }

    fn unit(id: &str) -> Unported {
        Unported {
            unit: id.into(),
            loc: 19,
            readiness: 94,
            exports: 3,
            status: crate::analyze::Status::Ready,
            reasons: Vec::new(),
        }
    }

    #[test]
    fn a_folder_with_no_source_says_there_is_nothing_to_map() {
        let dir = std::env::temp_dir().join(format!("ra-map-no-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("README.md"), "# docs only\n").unwrap();
        let map = super::map(&dir, &[]).unwrap();
        let text = markdown_with(&map, Path::new("docs"), false);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            map.no_source
                .as_deref()
                .is_some_and(|w| w.starts_with(crate::analyze::NO_SOURCE)),
            "{:?}",
            map.no_source
        );
        assert!(
            text.contains(&format!(
                "Nothing to map under `docs`: {}.",
                crate::analyze::NO_SOURCE
            )),
            "{text}"
        );
        assert!(!text.contains("0 of 0"), "{text}");
        assert!(!text.contains("--write"), "{text}");
        assert!(!text.contains("## Ports"), "{text}");
    }

    #[test]
    fn a_folder_whose_source_is_all_ignored_is_not_called_empty() {
        // `analyze` warns that ignore rules hid the source, not that there is none: the map must
        // not say there is nothing to map.
        let dir = std::env::temp_dir().join(format!("ra-map-ignored-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join(".ignore"), "src/\n").unwrap();
        std::fs::write(dir.join("src/a.ts"), "export const a = 1;\n").unwrap();
        let map = super::map(&dir, &[]).unwrap();
        let text = markdown_with(&map, Path::new("app"), false);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(map.no_source.is_none(), "{:?}", map.no_source);
        assert!(!text.contains("nothing to map"), "{text}");
        assert!(
            text.contains("`python-anything analyze app` says why"),
            "{text}"
        );
        assert!(!text.contains("0 of 0"), "{text}");
    }

    #[test]
    fn whatever_else_is_in_the_map_keeps_it_from_reading_as_empty() {
        // Each of these makes a map with no source still worth reading.
        let glue = PortMap {
            glue: vec![Glue {
                file: "rust/app/src/units/foo.rs".into(),
                falls_back: true,
            }],
            ..no_source_map()
        };
        let broken = PortMap {
            crate_errors: vec!["rust/x: python-anything.json does not parse".into()],
            ..no_source_map()
        };
        let covered = PortMap {
            covered_by_broken: 1,
            ..no_source_map()
        };
        let failed = PortMap {
            analyze_error: Some("boom".into()),
            ..no_source_map()
        };
        let unported = PortMap {
            not_ported: vec![unit("src/util.ts")],
            ..no_source_map()
        };
        // A port whose original is gone: its crate still says what it ports.
        let ported = PortMap {
            ports: vec![Port {
                unit: "src/util.ts".into(),
                crate_dir: "rust/util-rs".into(),
                language: "ts".into(),
                language_name: "TypeScript/JavaScript".into(),
                kind: "napi".into(),
                port: String::new(),
                enabled: false,
                in_rust: Vec::new(),
                in_python: Vec::new(),
                kept_in_original: Vec::new(),
                cases: 0,
                recording_bytes: 0,
                recorded: false,
                can_enable: true,
                files: Vec::new(),
                last_diff: None,
                last_diff_at: None,
                last_gate: None,
                last_bench: None,
                changed_upstream: None,
                recording_problems: Vec::new(),
                last_change: None,
            }],
            ..no_source_map()
        };
        for (map, expect) in [
            (ported, "1 of 1 unit has a Rust port"),
            (glue, "rust/app/src/units/foo.rs"),
            (broken, "## Crate folders that could not be read"),
            (covered, "0 of 1 unit has a Rust port."),
            (failed, "`analyze` could not list the units: boom"),
            (unported, "0 of 1 unit has a Rust port."),
        ] {
            let text = markdown(&map);
            assert!(text.contains(expect), "{expect}: {text}");
            assert!(!text.contains("Nothing to map"), "{expect}: {text}");
        }
        assert!(markdown(&no_source_map()).contains("Nothing to map under `.`"));
    }

    #[test]
    fn footer_names_passed_root_and_omits_commit_claim_on_stdout() {
        let map = empty_map();
        let stdout_footer = markdown_with(&map, Path::new("tests/fixtures/mini"), false);
        assert!(
            stdout_footer.contains("`python-anything map tests/fixtures/mini --write`"),
            "{stdout_footer}"
        );
        assert!(
            !stdout_footer.contains("Commit this file"),
            "{stdout_footer}"
        );

        let written_footer = markdown_with(&map, Path::new("my repo"), true);
        // Single quotes for POSIX shells, double quotes on Windows, where cmd takes no others.
        let quoted = if cfg!(windows) && std::env::var_os("MSYSTEM").is_none() {
            "\"my repo\""
        } else {
            "'my repo'"
        };
        assert!(
            written_footer.contains(&format!(
                "Regenerate with `python-anything map {quoted} --write`. Commit this file:"
            )),
            "{written_footer}"
        );
    }

    fn sample_port(unit: &str, crate_dir: &str) -> Port {
        Port {
            unit: unit.into(),
            crate_dir: crate_dir.into(),
            language: "ts".into(),
            language_name: "TypeScript/JavaScript".into(),
            kind: "napi".into(),
            port: "now".into(),
            enabled: false,
            in_rust: vec!["f".into()],
            in_python: Vec::new(),
            kept_in_original: Vec::new(),
            cases: 40,
            recording_bytes: 3 * 1024,
            recorded: true,
            can_enable: true,
            files: Vec::new(),
            last_diff: None,
            last_diff_at: None,
            last_gate: None,
            last_bench: None,
            changed_upstream: None,
            recording_problems: Vec::new(),
            last_change: None,
        }
    }

    fn saved(port: &str) -> Saved {
        Saved {
            at: "2026-12-05T08:00:00Z".into(),
            port: port.into(),
        }
    }

    fn gate(passed: bool, failed: &[&str], port: &str) -> LastGate {
        LastGate {
            passed,
            failed: failed.iter().map(|f| (*f).to_string()).collect(),
            behavior: Some(crate::audit::Count {
                matched: 40,
                total: 40,
            }),
            at: "2026-12-06T09:00:00Z".into(),
            port: port.into(),
        }
    }

    #[test]
    fn the_map_opens_with_progress_and_the_most_urgent_next_step() {
        let mut map = empty_map();
        let fresh = Port {
            recorded: false,
            cases: 0,
            recording_bytes: 0,
            ..sample_port("src/a.ts", "rust/a-rs")
        };
        let differs = Port {
            last_diff: Some((31, 40)),
            last_diff_at: Some(saved("now")),
            ..sample_port("src/b.ts", "rust/b-rs")
        };
        let done = Port {
            enabled: true,
            last_diff: Some((40, 40)),
            last_diff_at: Some(saved("now")),
            last_gate: Some(gate(true, &[], "now")),
            last_bench: Some(LastBench {
                speedup: 7.42,
                at: "2026-12-06T10:00:00Z".into(),
                port: "now".into(),
            }),
            ..sample_port("src/c.ts", "rust/c-rs")
        };
        map.ports = vec![fresh, differs, done];
        map.not_ported = vec![unit("src/d.ts")];
        let text = markdown(&map);
        assert!(text.contains("| Stage | Done | Progress |"), "{text}");
        assert!(
            text.contains("| Ported | 3 of 4 units | `███████████████░░░░░` 75% |"),
            "{text}"
        );
        assert!(
            text.contains("| Recorded | 2 of 3 ports | `█████████████░░░░░░░` 67% |"),
            "{text}"
        );
        assert!(
            text.contains("| Matching the original | 1 of 3 ports | `███████░░░░░░░░░░░░░` 33% |"),
            "{text}"
        );
        assert!(text.contains("| Gate passed | 1 of 3 ports |"), "{text}");
        assert!(text.contains("| Switched on | 1 of 3 ports |"), "{text}");
        assert!(
            text.contains(
                "**Next:** `src/b.ts` (differs): fix the port until `python-anything diff rust/b-rs` matches. \
                 1 more port has a next step in the table below."
            ),
            "{text}"
        );
        let progress = text.find("| Stage |").unwrap();
        let ports = text.find("## Ports").unwrap();
        let details = text.find("## Port details").unwrap();
        assert!(progress < ports && ports < details, "{text}");
        assert!(text.find("## Not ported yet").unwrap() < details, "{text}");
    }

    #[test]
    fn each_port_gets_one_status_word_and_a_detail_section() {
        let mut map = empty_map();
        map.ports = vec![
            Port {
                recorded: false,
                cases: 0,
                recording_bytes: 0,
                ..sample_port("src/a.ts", "rust/a-rs")
            },
            Port {
                last_diff: Some((31, 40)),
                last_diff_at: Some(saved("now")),
                ..sample_port("src/b.ts", "rust/b-rs")
            },
            Port {
                last_diff: Some((40, 40)),
                last_diff_at: Some(saved("now")),
                last_gate: Some(gate(false, &["clippy", "size"], "now")),
                ..sample_port("src/c.ts", "rust/c-rs")
            },
            Port {
                enabled: true,
                last_diff: Some((40, 40)),
                last_diff_at: Some(saved("now")),
                last_gate: Some(gate(true, &[], "now")),
                last_bench: Some(LastBench {
                    speedup: 7.42,
                    at: "2026-12-06T10:00:00Z".into(),
                    port: "now".into(),
                }),
                ..sample_port("src/d.ts", "rust/d-rs")
            },
        ];
        let text = markdown(&map);
        assert!(
            text.contains("| Unit | Crate | Status | Cases | Last diff | Last gate | Next step |"),
            "{text}"
        );
        for row in [
            "| `src/a.ts` | `rust/a-rs` | not recorded | 0 | not run | not run | record it with `python-anything record rust/a-rs` |",
            "| `src/b.ts` | `rust/b-rs` | differs | 40 | 31/40 | not run | fix the port until `python-anything diff rust/b-rs` matches |",
            "| `src/c.ts` | `rust/c-rs` | gate failed | 40 | 40/40 | failed | fix `clippy`, `size`, then run `python-anything gate rust/c-rs` |",
            "| `src/d.ts` | `rust/d-rs` | gate passed, switched on | 40 | 40/40 | passed | none |",
        ] {
            assert!(text.contains(row), "{row}\n{text}");
        }
        assert!(text.contains("### `src/d.ts` in `rust/d-rs`\n"), "{text}");
        for line in [
            "- **Status:** gate passed, switched on\n",
            "- **Recording:** 40 cases, 3.0 KB\n",
            "- **Last diff:** 40/40 cases match, 2026-12-05\n",
            "- **Last gate:** passed, 40/40 cases match, 2026-12-06\n",
            "- **Speed:** 7.4x faster (`report`, 2026-12-06)\n",
            "- **In Rust:** `f`\n",
            "- **Switched on:** yes\n",
            "- **Last gate:** failed (`clippy`, `size`), 40/40 cases match, 2026-12-06\n",
            "- **Recording:** no cases yet\n",
            "- **Speed:** not measured (`python-anything report` measures it)\n",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert!(!text.contains("- **Next step:** none"), "{text}");
    }

    #[test]
    fn a_result_from_a_previous_port_does_not_count_as_matching() {
        let mut map = empty_map();
        map.ports = vec![Port {
            last_diff: Some((40, 40)),
            last_diff_at: Some(saved("before")),
            last_gate: Some(gate(true, &[], "before")),
            ..sample_port("src/a.ts", "rust/a-rs")
        }];
        let text = markdown(&map);
        assert!(
            text.contains(
                "| `src/a.ts` | `rust/a-rs` | recorded | 40 | 40/40 (previous port) | passed (previous port) | diff it with `python-anything diff rust/a-rs` |"
            ),
            "{text}"
        );
        assert!(
            text.contains("| Matching the original | 0 of 1 port |"),
            "{text}"
        );
        assert!(text.contains("| Gate passed | 0 of 1 port |"), "{text}");
        assert!(
            text.contains("- **Last diff:** 40/40 cases match, 2026-12-05 (previous port)\n"),
            "{text}"
        );
    }

    #[test]
    fn one_case_reads_one_case_matches_on_the_last_diff_line() {
        // The whole line, so the noun and the verb are both pinned: `report::count` gives the
        // noun and one case is the only singular, which is a closed set.
        for (last_diff, last_diff_at, line) in [
            (None, None, "- **Last diff:** not run"),
            (Some((1, 1)), None, "- **Last diff:** 1/1 case matches"),
            (Some((0, 1)), None, "- **Last diff:** 0/1 case matches"),
            (
                Some((1, 1)),
                Some(saved("now")),
                "- **Last diff:** 1/1 case matches, 2026-12-05",
            ),
            (Some((40, 40)), None, "- **Last diff:** 40/40 cases match"),
        ] {
            let mut map = empty_map();
            map.ports = vec![Port {
                cases: 1,
                last_diff,
                last_diff_at,
                ..sample_port("src/a.ts", "rust/a-rs")
            }];
            let text = markdown(&map);
            let printed: Vec<&str> = text
                .lines()
                .filter(|l| l.starts_with("- **Last diff:**"))
                .collect();
            assert_eq!(printed, [line], "{text}");
        }
    }

    #[test]
    fn a_changed_or_untrusted_recording_comes_before_every_other_next_step() {
        let mut map = empty_map();
        map.ports = vec![
            Port {
                last_diff: Some((1, 40)),
                ..sample_port("src/a.ts", "rust/a-rs")
            },
            Port {
                changed_upstream: Some("src/b.ts changed".into()),
                ..sample_port("src/b.ts", "rust/b-rs")
            },
        ];
        let text = markdown(&map);
        assert!(
            text.contains(
                "**Next:** `src/b.ts` (original changed): record it again with `python-anything record rust/b-rs`, then diff it."
            ),
            "{text}"
        );
        assert!(
            text.contains("- **Original:** **changed**: `python-anything record rust/b-rs`\n"),
            "{text}"
        );
        map.ports[0].recording_problems = vec!["cases edited".into()];
        let text = markdown(&map);
        assert!(
            text.contains("**Next:** `src/a.ts` (recording not trusted): record it with"),
            "{text}"
        );
    }

    #[test]
    fn with_no_step_left_on_a_port_next_names_the_unit_to_port_or_says_it_is_done() {
        let mut map = empty_map();
        map.ports = vec![Port {
            enabled: true,
            last_gate: Some(gate(true, &[], "now")),
            last_bench: Some(LastBench {
                speedup: 2.0,
                at: "2026-12-06T10:00:00Z".into(),
                port: "now".into(),
            }),
            ..sample_port("src/a.ts", "rust/a-rs")
        }];
        map.not_ported = vec![
            Unported {
                status: crate::analyze::Status::Keep,
                ..unit("src/view/")
            },
            unit("src/b.ts"),
        ];
        let text = markdown_with(&map, Path::new("app"), false);
        assert!(
            text.contains(
                "**Next:** port `src/b.ts`, the unit `analyze` suggests first: `python-anything bridge app src/b.ts`."
            ),
            "{text}"
        );
        map.not_ported.pop();
        let text = markdown(&map);
        assert!(
            text.contains("**Next:** nothing left. Every port passed its gate"),
            "{text}"
        );
        assert!(
            text.contains("| gate passed, switched on | 40 | not run | passed | none |"),
            "{text}"
        );
    }

    #[test]
    fn units_and_crates_link_to_their_files_from_where_the_map_is_read() {
        let dir = crate::app::temp_dir("map-links").unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("rust/a-rs/src")).unwrap();
        std::fs::write(dir.join("src/a b.ts"), "").unwrap();
        std::fs::write(dir.join("src/next.ts"), "").unwrap();
        std::fs::write(dir.join("rust/a-rs/src/port.rs"), "").unwrap();
        std::fs::write(dir.join("rust/a-rs/cases.jsonl"), "{}\n").unwrap();
        let mut map = empty_map();
        map.root = dir.clone();
        map.ports = vec![Port {
            files: vec!["src/a b.ts".into(), "src/gone.ts".into()],
            ..sample_port("src/a b.ts", "rust/a-rs")
        }];
        map.not_ported = vec![unit("src/next.ts")];
        let written = markdown_with(&map, Path::new("."), true);
        let printed = markdown_with(&map, Path::new("."), false);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            written.contains("| [`src/a b.ts`](../src/a%20b.ts) | [`rust/a-rs`](../rust/a-rs) |"),
            "{written}"
        );
        assert!(
            written.contains("| [`src/next.ts`](../src/next.ts) | ready |"),
            "{written}"
        );
        assert!(
            written.contains("- **Source:** [`src/a b.ts`](../src/a%20b.ts), `src/gone.ts`\n"),
            "{written}"
        );
        assert!(
            written.contains(
                "- **Crate:** [`rust/a-rs`](../rust/a-rs), TypeScript/JavaScript (`napi`): \
                 [`src/port.rs`](../rust/a-rs/src/port.rs), [`cases.jsonl`](../rust/a-rs/cases.jsonl)\n"
            ),
            "{written}"
        );
        assert!(
            printed.contains("| [`src/a b.ts`](src/a%20b.ts) | [`rust/a-rs`](rust/a-rs) |"),
            "{printed}"
        );
    }

    #[test]
    fn the_progress_bar_is_never_full_or_empty_unless_the_count_is() {
        assert_eq!(bar(0, 3), "`░░░░░░░░░░░░░░░░░░░░` 0%");
        assert_eq!(bar(3, 3), "`████████████████████` 100%");
        assert_eq!(bar(1, 1000), "`█░░░░░░░░░░░░░░░░░░░` 1%");
        assert_eq!(bar(999, 1000), "`███████████████████░` 99%");
        assert_eq!(size(1), "1 byte");
        assert_eq!(size(1536), "1.5 KB");
        assert_eq!(size(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn the_speedup_comes_from_the_last_report_when_it_timed_anything() {
        let dir = crate::app::temp_dir("map-last-bench").unwrap();
        let none = last_bench(&dir);
        std::fs::create_dir_all(dir.join("report")).unwrap();
        let card = |bench: serde_json::Value| {
            serde_json::json!({
                "schema": crate::card::SCHEMA,
                "at": "2026-12-06T10:00:00Z",
                "port": "abc",
                "speedup": 3.5,
                "bench": bench,
            })
            .to_string()
        };
        std::fs::write(
            dir.join("report/report.json"),
            card(serde_json::json!([{"failing": true}])),
        )
        .unwrap();
        let all_failing = last_bench(&dir);
        std::fs::write(
            dir.join("report/report.json"),
            card(serde_json::json!([{"failing": true}, {"failing": false}])),
        )
        .unwrap();
        let timed = last_bench(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(none, None);
        assert_eq!(all_failing, None);
        assert_eq!(
            timed,
            Some(LastBench {
                speedup: 3.5,
                at: "2026-12-06T10:00:00Z".into(),
                port: "abc".into(),
            })
        );
    }
}
