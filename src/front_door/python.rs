//! Python front doors use the existing app recording and user-owned glue. The
//! routing ledger is data, never interpolated into generated Python code.
use super::{
    AppKind, FrontDoorOptions, FrontDoorOutcome, STATE_FILE, State, WireOptions, WireOutcome,
    WiredUnit,
};
use crate::walk::Canonical;
use crate::{app, bridge, front_door_http, py_worker};
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

pub const DIR: &str = "python/app";
const SCHEMA: &str = "python-anything/front-door-python@1";
pub(crate) const ENTRY: &str = "main.py";
const MAIN: &str = include_str!("python/main.py.in");
const MIXED: &str = include_str!("python/mixed.py.in");
const LIFTED: &str = include_str!("python/lifted.py.in");
const ORIGINAL: &str = include_str!("python/original.py.in");
const HTTP: &str = include_str!("python/http.py.in");
const PROXY: &str = include_str!("python/proxy.py.in");
pub(crate) const STUB: &str = "raise NotImplementedError(\"write the app glue\")";

fn exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        other => other.map(|_| true).map_err(Into::into),
    }
}

fn regular(path: &Path, directory: bool) -> Result<()> {
    let m = path
        .symlink_metadata()
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(
        if directory { m.is_dir() } else { m.is_file() },
        "not a regular {}: {}",
        if directory { "directory" } else { "file" },
        path.display()
    );
    Ok(())
}

/// Never resolve a link, an absolute path or a parent written into state as a unit.
pub(crate) fn under(root: &Path, relative: &Path) -> Result<PathBuf> {
    let mut current = root.to_path_buf();
    for part in relative.components() {
        if let Component::Normal(name) = part {
            current.push(name);
            regular(&current, true)?;
        } else {
            bail!("expected a directory under {}", root.display())
        }
    }
    ensure!(current != root, "expected a subdirectory");
    Ok(current)
}

pub(crate) fn active(repo: &Path) -> Result<bool> {
    let app = repo.join(DIR);
    if !exists(&app.join(STATE_FILE))? {
        return Ok(false);
    }
    ensure!(
        crate::workspace::dir(repo) == "python",
        "missing Python workspace marker for {DIR}"
    );
    regular(&app, true)?;
    regular(&app.join(STATE_FILE), false)?;
    ensure!(
        !exists(&super::state_file(repo))?,
        "ambiguous front doors in rust/app and python/app"
    );
    Ok(true)
}

fn json(value: &impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file =
        fs::File::create_new(path).with_context(|| format!("creating {}", path.display()))?;
    file.write_all(bytes)?;
    Ok(())
}

fn recorded(repo: &Path) -> Result<app::Config> {
    let config = app::Config::load(repo)?.context("run app record first")?;
    ensure!(
        !config.run.is_empty() && !crate::spec::is_new_app(repo),
        "app front-door needs app record, not spec examples"
    );
    ensure!(
        config.http.as_ref().is_none_or(|h| h.port.is_none()),
        "make the original take its port from PORT or {{port}}, then record again without --port"
    );
    ensure!(
        !config.recorded.is_empty(),
        "no recorded cases: run app record first"
    );
    if config.http.is_none() {
        // Ordinary replay accepts legacy hand-written cases. Do not lose
        // removal/edits detection when claiming a Python migration proof.
        let meta = app::CaseMeta::load(&app::cases_dir(repo))?
            .context("missing case metadata: run app record again")?;
        ensure!(
            meta.schema == "python-anything-cases/1"
                && config
                    .recorded
                    .iter()
                    .all(|name| meta.cases.contains_key(name)),
            "incomplete case metadata: run app record again"
        );
    }
    Ok(config)
}

// The only files the generator owns. Check their bytes before trusting
// telemetry or replacing the mixed door. Glue is never rewritten.
pub(crate) fn generated(
    state: &State,
    config: &app::Config,
) -> Result<BTreeMap<&'static str, String>> {
    let tail = if state.lifted { LIFTED } else { MIXED };
    let mut files = BTreeMap::from([(ENTRY, format!("{MAIN}{tail}")), (STATE_FILE, json(state)?)]);
    if !state.lifted {
        files.insert("_original.py", ORIGINAL.into());
        files.insert(
            "_original.json",
            json(&serde_json::json!({"run":config.run,"http":config.http}))?,
        );
        if state.kind == AppKind::Http {
            files.insert("_proxy.py", PROXY.into());
        }
    }
    if state.kind == AppKind::Http {
        files.insert("_server.py", HTTP.into());
    }
    Ok(files)
}

pub(crate) fn interpreter() -> Result<PathBuf> {
    let python = crate::harness_py::python()?;
    if Path::new(&python).is_absolute() {
        return Ok(python.into());
    }
    let paths = std::env::var_os("PATH").context("no PATH for Python front door")?;
    crate::process::find_on_path(&python, &paths, None)
        .filter(|p| p.is_absolute())
        .context("cannot find Python 3.10+ for app front-door")
}

pub(crate) fn command(dir: &Path) -> Result<String> {
    let quote = |p: &Path| -> Result<String> {
        Ok(app::shell_quote(
            p.to_str().context("expected a UTF-8 path")?,
        ))
    };
    let entry = dir.join(ENTRY);
    regular(&entry, false)?;
    Ok(format!(
        "{} -I -S -B -Xutf8 {}",
        quote(&interpreter()?)?,
        quote(&entry)?
    ))
}

pub(crate) fn replay(repo: &Path, dir: &Path, lifting: bool) -> Result<app::ReplayOutcome> {
    let result = app::replay_front_door(
        &app::ReplayOptions {
            repo,
            build: Some(&command(dir)?),
            case: None,
            timeout_secs: None,
            port: None,
        },
        lifting,
    )?;
    ensure!(
        result.total > 0 && result.skipped == 0,
        "requires a nonempty replay without skipped cases"
    );
    Ok(result)
}

/// Retain the public Rust API for native consumers. CLI/MCP choose Python
/// for recorded CLIs and servers; only Rust has a library front door.
pub fn create(
    opts: &FrontDoorOptions,
    command_flag: &str,
    target: Option<&str>,
) -> Result<FrontDoorOutcome> {
    ensure!(
        matches!(target, None | Some("python" | "rust")),
        "target must be python or rust"
    );
    let repo = crate::walk::resolve_root(opts.repo)?;
    let _lock = super::WireLock::take(&repo)?;
    ensure!(!active(&repo)?, "{DIR} already exists");
    if target == Some("rust")
        || (target.is_none() && (opts.library || app::Config::load(&repo)?.is_none()))
    {
        return super::front_door_as(opts, command_flag);
    }
    ensure!(!opts.library, "a library needs --target rust");
    let config = recorded(&repo)?;
    let dir = repo.join(DIR);
    ensure!(
        !exists(&repo.join(super::APP_DIR))? && !exists(&dir)?,
        "an app folder already exists; refusing to overwrite it"
    );
    for cmd in opts.commands {
        ensure!(
            app::is_word(cmd),
            "`{command_flag}` `{cmd}` must be a word (letters, digits, `-`, `_`)"
        );
    }
    let (kind, commands, flags, routes, note) = if config.http.is_some() {
        ensure!(
            opts.commands.is_empty(),
            "`{command_flag}` only applies to CLI front doors, not HTTP servers"
        );
        let routes = crate::http::recorded_routes(&repo, opts.repo)?;
        ensure!(
            !routes.is_empty(),
            "record HTTP cases before app front-door"
        );
        (AppKind::Http, vec![], BTreeMap::new(), routes, None)
    } else {
        let cases = app::recorded_args(&repo)?;
        ensure!(!cases.is_empty(), "record CLI cases before app front-door");
        let (commands, flags, note) = super::infer_cli(&cases, opts.commands);
        (AppKind::Cli, commands, flags, vec![], note)
    };
    let state = State {
        schema: SCHEMA.into(),
        name: config.name.clone(),
        commands: commands.clone(),
        units: vec![],
        lifted: false,
        kind,
        routes: routes.clone(),
        api: vec![],
    };
    let workspace = repo.join("python");
    if exists(&workspace)? {
        regular(&workspace, true)?;
        let marker = workspace.join(bridge::PYTHON_DIR_MARKER);
        if exists(&marker)? {
            regular(&marker, false)?;
        }
    }
    bridge::claim_python_dir(&workspace)?;
    let sources = generated(&state, &config)?;
    fs::create_dir(&dir)?;
    fs::create_dir(dir.join("units"))?;
    for (path, text) in &sources {
        write_new(&dir.join(path), text.as_bytes())?;
    }
    let replay = opts.check.then(|| replay(&repo, &dir, false)).transpose()?;
    if let Some(run) = &replay {
        ensure!(
            run.fallback.as_ref().is_some_and(|r| r.cases == run.total),
            "a new Python front door must report fallback for every case"
        );
    }
    Ok(FrontDoorOutcome {
        dir,
        binary: ENTRY.into(),
        commands,
        routes,
        api: vec![],
        flags,
        files: sources.keys().map(|p| p.to_string()).collect(),
        notes: note.into_iter().collect(),
        replay,
    })
}

fn manifest(repo: &Path, dir: &Path) -> Result<bridge::Manifest> {
    regular(&dir.join(bridge::MANIFEST), false)?;
    let manifest = bridge::Manifest::load(dir)?;
    ensure!(
        manifest.kind == bridge::Kind::PyWorker && manifest.root.canonical()? == repo,
        "expected a py-worker port of this repository"
    );
    let module = py_worker::package(&manifest);
    ensure!(
        module
            .bytes()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && module
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        "invalid Python import name: {module}"
    );
    let package = dir.join(module);
    regular(&package, true)?;
    for file in ["__init__.py", "port.py"] {
        regular(&package.join(file), false)?;
    }
    Ok(manifest)
}

fn find(repo: &Path, requested: &str) -> Result<PathBuf> {
    let workspace = repo.join("python");
    for dir in [
        repo.join(requested),
        workspace.join(requested),
        workspace.join(format!("{requested}-py")),
    ] {
        if dir.join(bridge::MANIFEST).is_file() {
            return under(
                repo,
                dir.strip_prefix(repo)
                    .context("port outside this repository")?,
            );
        }
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(workspace)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Ok(m) = bridge::Manifest::load(&entry.path())
            && m.unit.trim_end_matches('/') == requested.trim_end_matches('/')
        {
            found.push(entry.path());
        }
    }
    ensure!(
        found.len() == 1,
        "expected one py-worker port for {requested}; give the port folder"
    );
    Ok(found.remove(0))
}

pub(crate) fn gate(dir: &Path) -> Result<()> {
    let _lock = crate::fuzz::RecordingLock::take_recovered(dir)?;
    let verdict = crate::gate::gate(dir, &[])?;
    ensure!(
        verdict.passed,
        "gate failed: {}",
        crate::gate::text(&verdict)
    );
    let (matched, total) = verdict.cases.context("gate did not replay the port")?;
    ensure!(
        verdict.stamp.port == crate::state::port_version(dir)
            && total > 0
            && matched == total
            && total == crate::cases::read(dir)?.len()
            && verdict.comparison.is_exact(),
        "gate requires an unchanged port and a nonempty exact replay"
    );
    Ok(())
}

fn validate_routes(routes: &[String]) -> Result<()> {
    let script = format!("{HTTP}\nvalidate(json.loads(sys.argv[1]))\n");
    let run = crate::process::output(
        Command::new(interpreter()?)
            .args(["-I", "-S", "-B", "-Xutf8", "-c"])
            .arg(format!("import json, sys\n{script}"))
            .arg(serde_json::to_string(routes)?),
        crate::process::QUICK,
    )?;
    ensure!(run.success(), "invalid Python route: {}", run.stderr_text());
    Ok(())
}

fn validate(repo: &Path, state: &State) -> Result<()> {
    let mut switches = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for u in &state.units {
        let dir = under(repo, Path::new(&u.path))?;
        let m = manifest(repo, &dir)?;
        ensure!(
            u.name == py_worker::package(&m)
                && u.crate_name == m.crate_name
                && u.unit.as_ref() == Some(&m.unit)
                && u.switch == super::kill_switch(&m.crate_name)
                && switches.insert(&u.switch),
            "invalid or conflicting Python unit: {}",
            u.name
        );
        if state.kind == AppKind::Http {
            ensure!(
                u.commands.is_empty() && !u.routes.is_empty(),
                "HTTP units need --route, not --command"
            );
            front_door_http::check_routes(state, &u.name, &u.routes)?;
            validate_routes(&u.routes)?;
        } else {
            ensure!(
                u.routes.is_empty() && !u.commands.is_empty(),
                "CLI units need --command, not --route"
            );
            for cmd in &u.commands {
                ensure!(
                    state.commands.contains(cmd) || cmd == &state.name,
                    "unknown command {cmd}"
                );
                ensure!(seen.insert(cmd), "command {cmd} is already wired");
            }
        }
    }
    Ok(())
}

pub(crate) fn load(repo: &Path) -> Result<(State, app::Config)> {
    let dir = repo.join(DIR);
    let state: State = serde_json::from_slice(&fs::read(dir.join(STATE_FILE))?)?;
    ensure!(
        state.schema == SCHEMA && !state.lifted,
        "invalid Python front door or already lifted"
    );
    let config = recorded(repo)?;
    ensure!(
        state.name == config.name
            && state.kind
                == if config.http.is_some() {
                    AppKind::Http
                } else {
                    AppKind::Cli
                },
        "recording and Python front door disagree"
    );
    regular(&dir.join("units"), true)?;
    for (name, expected) in generated(&state, &config)? {
        let file = dir.join(name);
        regular(&file, false)?;
        ensure!(
            fs::read_to_string(&file)?.replace("\r\n", "\n") == expected.replace("\r\n", "\n"),
            "generated file {} changed; restore it before wire or lift",
            file.display()
        );
    }
    validate(repo, &state)?;
    Ok((state, config))
}

pub(crate) fn wire(repo: &Path, opts: &WireOptions) -> Result<WireOutcome> {
    let (mut state, _) = load(repo)?;
    let dir = repo.join(DIR);
    let crate_dir = find(repo, opts.unit)?;
    let m = manifest(repo, &crate_dir)?;
    let name = py_worker::package(&m);
    let switch = super::kill_switch(&m.crate_name);
    let previous = state.units.iter().position(|u| u.name == name);
    let mut unit = WiredUnit {
        name: name.clone(),
        crate_name: m.crate_name,
        path: crate_dir
            .strip_prefix(repo)?
            .to_str()
            .context("expected a UTF-8 port path")?
            .replace('\\', "/"),
        commands: opts.commands.to_vec(),
        routes: opts.routes.to_vec(),
        switch: switch.clone(),
        unit: Some(m.unit),
        shadow: None,
        kept: vec![],
    };
    if let Some(i) = previous {
        let old = &state.units[i];
        ensure!(
            unit.path == old.path && unit.crate_name == old.crate_name,
            "{name} already belongs to another unit"
        );
        if unit.commands.is_empty() {
            unit.commands.clone_from(&old.commands);
        }
        if unit.routes.is_empty() {
            unit.routes.clone_from(&old.routes);
        }
    }
    if state.kind == AppKind::Http {
        unit.routes = front_door_http::check_routes(&state, &name, &unit.routes)?
            .iter()
            .map(front_door_http::Route::key)
            .collect();
    }
    let commands = unit.commands.clone();
    let routes = unit.routes.clone();
    match previous {
        Some(i) => state.units[i] = unit,
        None => state.units.push(unit),
    }
    validate(repo, &state)?;
    let glue = dir.join("units").join(format!("{name}.py"));
    let present = exists(&glue)?;
    if present {
        regular(&glue, false)?;
    }
    let gate = if opts.skip_gate {
        None
    } else {
        gate(&crate_dir)?;
        Some(true)
    };
    if !present {
        let args = if state.kind == AppKind::Cli {
            "command, args"
        } else {
            "route, params, request"
        };
        let code = format!(
            "# Call port's functions and reproduce the original response.\ndef handle(port, {args}):\n    {STUB}\n"
        );
        write_new(&glue, code.as_bytes())?;
    }
    let glue_pending = fs::read_to_string(&glue)?.contains(STUB);
    let path = dir.join(STATE_FILE);
    let tmp = dir.join(format!(".wire-{}.tmp", std::process::id()));
    write_new(&tmp, json(&state)?.as_bytes())?;
    fs::rename(tmp, path)?;
    let replay = (opts.check && !glue_pending)
        .then(|| replay(repo, &dir, false))
        .transpose()?;
    Ok(WireOutcome {
        shadow: None,
        unit: name,
        crate_dir,
        commands,
        routes,
        switch,
        glue,
        glue_pending,
        gate,
        replay,
    })
}
