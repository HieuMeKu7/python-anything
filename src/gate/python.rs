//! `gate` checks for a pure-Python port (`py-worker`). They take the place of the Rust ones
//! (fmt, clippy, cargo test, unsafe, spawns, runtime, literals, size, ported); the checks that look
//! at the recording (behavior, held-out, known diffs, ...) are the same for every port.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Check, LITERALS_FAIL, MIN_DIGITS, ORIGINAL_SPAWNS, RECORDING_FILES};
use crate::bridge::Manifest;

/// A line that may start a process, where the original starts one too.
pub const SPAWNS: &str = "# SPAWNS:";
/// A line that uses an escape hatch, with the reason.
pub const ESCAPE: &str = "# ESCAPE:";
/// A literal that is the original's own value, with the reason.
pub const RECORDED_LITERAL: &str = "# recorded-literal:";

/// The port's own Python files: the package without `_pyjs`, and its tests are left out.
pub fn port_files(dir: &Path, manifest: &Manifest) -> Vec<PathBuf> {
    let pkg = dir.join(crate::py_worker::package(manifest));
    let mut out = Vec::new();
    walk(&pkg, &mut out);
    out.retain(|p| !p.components().any(|c| c.as_os_str() == "_pyjs"));
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        if p.is_dir() {
            if name != "__pycache__" && !name.starts_with('.') {
                walk(&p, out);
            }
        } else if name.ends_with(".py") {
            out.push(p);
        }
    }
}

fn rel(dir: &Path, p: &Path) -> String {
    p.strip_prefix(dir)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Lines of `text` (1-based) with their comment marks: a mark counts on its line or on the
/// comment lines right above it.
fn marked(lines: &[&str], i: usize, mark: &str) -> bool {
    lines.get(i).is_some_and(|l| l.contains(mark))
        || lines[..i.min(lines.len())]
            .iter()
            .rev()
            .take_while(|l| l.trim_start().starts_with('#'))
            .any(|l| l.contains(mark))
}

/// Code without comments and string contents, line for line, for pattern scans.
fn code_only(text: &str) -> Vec<String> {
    strip(text, false)
}

/// Code and one-line strings, without comments and triple-quoted strings (docstrings), so a file
/// name in a string counts and one in a comment or docstring does not.
fn code_and_strings(text: &str) -> Vec<String> {
    strip(text, true)
}

fn strip(text: &str, keep_strings: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_triple: Option<&str> = None;
    for line in text.lines() {
        let mut code = String::new();
        let mut rest = line;
        loop {
            if let Some(q) = in_triple {
                match rest.find(q) {
                    Some(at) => {
                        rest = &rest[at + 3..];
                        in_triple = None;
                    }
                    None => break,
                }
            }
            let Some(at) = rest.find(['#', '"', '\'']) else {
                code.push_str(rest);
                break;
            };
            code.push_str(&rest[..at]);
            let c = rest.as_bytes()[at];
            if c == b'#' {
                break;
            }
            let triple = if c == b'"' { "\"\"\"" } else { "'''" };
            if rest[at..].starts_with(triple) {
                in_triple = Some(triple);
                rest = &rest[at + 3..];
                code.push_str("\"\"");
                continue;
            }
            // A one-line string: skip to its closing quote, honouring backslashes.
            let bytes = rest.as_bytes();
            let mut j = at + 1;
            while j < bytes.len() && bytes[j] != c {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            if keep_strings {
                code.push_str(&rest[at..(j + 1).min(rest.len())]);
            } else {
                code.push_str("\"\"");
            }
            rest = if j < bytes.len() { &rest[j + 1..] } else { "" };
        }
        out.push(code);
    }
    out
}

fn scan(
    dir: &Path,
    manifest: &Manifest,
    patterns: &[(&str, &'static str)],
    mark: &str,
) -> Vec<String> {
    let regexes: Vec<(regex::Regex, &str)> = patterns
        .iter()
        .filter_map(|(re, what)| regex::Regex::new(re).ok().map(|re| (re, *what)))
        .collect();
    let mut found = Vec::new();
    for file in port_files(dir, manifest) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let raw: Vec<&str> = text.lines().collect();
        for (i, code) in code_only(&text).iter().enumerate() {
            if let Some((_, what)) = regexes.iter().find(|(re, _)| re.is_match(code))
                && !marked(&raw, i, mark)
            {
                found.push(format!("{what} ({}:{})", rel(dir, &file), i + 1));
            }
        }
    }
    found
}

const SPAWN_PATTERNS: [(&str, &str); 6] = [
    (r"\bsubprocess\b", "subprocess"),
    (
        r"\bos\s*\.\s*(?:system|popen|exec\w*|spawn\w*|fork\w*|posix_spawn\w*)\b",
        "os process call",
    ),
    (r"\bpty\b", "pty"),
    (r"\bmultiprocessing\b", "multiprocessing"),
    (r"\bconcurrent\s*\.\s*futures\b", "concurrent.futures"),
    (
        r"\basyncio\s*\.\s*create_subprocess_\w+",
        "asyncio subprocess",
    ),
];

/// `spawns`: the port starts no other program. A port that runs the original for its answer
/// passes every case. Where the original starts processes too, `# SPAWNS: <why>` excuses a line.
pub fn spawns_check(dir: &Path, manifest: &Manifest) -> Check {
    let original = original_text(dir, manifest);
    let original_spawns = ORIGINAL_SPAWNS.iter().any(|t| original.contains(t));
    let mark = if original_spawns {
        SPAWNS
    } else {
        "\u{0}never"
    };
    let found = scan(dir, manifest, &SPAWN_PATTERNS, mark);
    Check {
        fix: None,
        name: "spawns",
        passed: found.is_empty(),
        detail: if found.is_empty() {
            "the port starts no other program".into()
        } else {
            format!(
                "the port starts another program: {}. A port that runs the original for its \
                 answer is not a port. Where the original starts that process too, mark the line \
                 `{SPAWNS} <why>`; that counts only when the original's source starts processes",
                found.join(", ")
            )
        },
    }
}

const ESCAPE_PATTERNS: [(&str, &str); 6] = [
    (r"\bctypes\b", "ctypes"),
    (r"\bcffi\b", "cffi"),
    (r"(?:^|[^.\w])eval\s*\(", "eval"),
    (r"(?:^|[^.\w])exec\s*\(", "exec"),
    (r"\b__import__\s*\(", "__import__"),
    (r"\bimportlib\b", "importlib"),
];

/// `escape hatches`: native code, `eval`/`exec` and dynamic imports each need `# ESCAPE: <why>`.
pub fn escape_check(dir: &Path, manifest: &Manifest) -> Check {
    let found = scan(dir, manifest, &ESCAPE_PATTERNS, ESCAPE);
    Check {
        fix: None,
        name: "escape hatches",
        passed: found.is_empty(),
        detail: if found.is_empty() {
            "no ctypes, cffi, eval, exec or dynamic import".into()
        } else {
            format!(
                "{} without a reason: mark each line `{ESCAPE} <why>` or remove it",
                found.join(", ")
            )
        },
    }
}

const RUNTIME_PATTERNS: [(&str, &str); 5] = [
    (
        r"^\s*(?:import|from)\s+(?:socket|ssl|urllib|http|requests|httpx|aiohttp|ftplib|smtplib)\b",
        "a network module",
    ),
    (r"\bopen\s*\(", "a file read"),
    (r"\bpathlib\b", "pathlib"),
    (
        r"\bos\s*\.\s*(?:environ|getenv|listdir|scandir|walk)\b",
        "the environment or file system",
    ),
    (r"\bsys\s*\.\s*argv\b", "sys.argv"),
];

/// `runtime`: the port answers from its inputs, not from the recording, the original's files, the
/// network or a `node` it starts. Recording file names in strings fail whatever the mark.
pub fn runtime_check(dir: &Path, manifest: &Manifest) -> Check {
    let original = original_text(dir, manifest);
    let reads_files = [
        "readFile",
        "fs.",
        "require('fs')",
        "from 'fs'",
        "fetch(",
        "process.env",
    ]
    .iter()
    .any(|t| original.contains(t));
    let mut found = if reads_files {
        Vec::new()
    } else {
        scan(dir, manifest, &RUNTIME_PATTERNS, ESCAPE)
    };
    let originals: Vec<String> = super::original_files(dir, manifest)
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    for file in port_files(dir, manifest) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (i, line) in code_and_strings(&text).iter().enumerate() {
            let named = RECORDING_FILES
                .iter()
                .map(|f| f.to_string())
                .chain(originals.iter().cloned())
                .chain(["index.cjs".to_string(), "'node'".into(), "\"node\"".into()])
                .find(|f| line.contains(f.as_str()));
            if let Some(f) = named {
                found.push(format!("names {f} ({}:{})", rel(dir, &file), i + 1));
            }
        }
    }
    Check {
        fix: None,
        name: "runtime",
        passed: found.is_empty(),
        detail: if found.is_empty() {
            "the port reads no recording, original file, network or environment".into()
        } else {
            format!(
                "the port reaches outside its inputs: {}. It must compute its answers; where the \
                 original reads files or the environment too, mark the line `{ESCAPE} <why>`",
                found.join(", ")
            )
        },
    }
}

/// `ported`: no `NotImplementedError` stub is left.
pub fn ported_check(dir: &Path, manifest: &Manifest) -> Check {
    let mut left = Vec::new();
    for file in port_files(dir, manifest) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (i, code) in code_only(&text).iter().enumerate() {
            if code.contains("NotImplementedError") {
                left.push(format!("{}:{}", rel(dir, &file), i + 1));
            }
        }
    }
    Check {
        fix: None,
        name: "ported",
        passed: left.is_empty(),
        detail: if left.is_empty() {
            "no NotImplementedError left".into()
        } else {
            format!(
                "{} still raise NotImplementedError: {}",
                left.len(),
                left.join(", ")
            )
        },
    }
}

fn original_text(dir: &Path, manifest: &Manifest) -> String {
    super::original_files(dir, manifest)
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Prints `[line, "s"|"n", value]` for each string and number token of the files given.
const TOKENS_PY: &str = r#"
import ast, io, json, sys, tokenize
out = {}
for path in sys.argv[1:]:
    toks = []
    with open(path, 'rb') as f:
        try:
            for t in tokenize.tokenize(f.readline):
                if t.type == tokenize.STRING:
                    try:
                        v = ast.literal_eval(t.string)
                    except Exception:
                        continue
                    if isinstance(v, str):
                        toks.append([t.start[0], 's', v])
                elif t.type == tokenize.NUMBER:
                    toks.append([t.start[0], 'n', t.string.replace('_', '')])
        except (tokenize.TokenError, SyntaxError):
            pass
    out[path] = toks
json.dump(out, sys.stdout)
"#;

/// `literals`: recorded answers hard-coded in the port. A port that looks up recorded values
/// passes every recorded case; held-out inputs catch some, this catches the table itself.
pub fn literals_check(dir: &Path, manifest: &Manifest) -> Option<Check> {
    let recorded = super::recorded_values(dir)?;
    let original = original_text(dir, manifest);
    let files = port_files(dir, manifest);
    let python = crate::harness_py::python().ok()?;
    let output = Command::new(python)
        .arg("-I")
        .arg("-c")
        .arg(TOKENS_PY)
        .args(&files)
        .output()
        .ok()?;
    let tokens: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&output.stdout).ok()?;
    let mut found: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    // Recorded values on marked lines: a marker excuses a constant of the original, at most
    // `LITERALS_FAIL - 1` of them, never a table.
    let mut exempted: HashSet<String> = HashSet::new();
    let mut reads = Vec::new();
    for file in &files {
        let raw = std::fs::read_to_string(file).unwrap_or_default();
        let lines: Vec<&str> = raw.lines().collect();
        let Some(list) = tokens
            .get(&file.to_string_lossy().into_owned())
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for t in list {
            let (Some(line), Some(kind), Some(value)) = (
                t.get(0).and_then(serde_json::Value::as_u64),
                t.get(1).and_then(serde_json::Value::as_str),
                t.get(2).and_then(serde_json::Value::as_str),
            ) else {
                continue;
            };
            let line = usize::try_from(line).unwrap_or(1);
            let where_ = format!("{}:{line}", rel(dir, file));
            if kind == "s" && RECORDING_FILES.iter().any(|f| value.contains(f)) {
                reads.push(where_.clone());
            }
            let hit = match kind {
                "s" => recorded.strings.contains(value) && !original.contains(value),
                _ => {
                    super::significant_digits(value) >= MIN_DIGITS
                        && !super::well_known(value)
                        && value
                            .parse::<f64>()
                            .is_ok_and(|v| recorded.numbers.contains(&(v + 0.0).to_bits()))
                        && !original.contains(value)
                }
            };
            if hit && marked(&lines, line.saturating_sub(1), RECORDED_LITERAL) {
                exempted.insert(format!("{kind}{value}"));
                continue;
            }
            if hit && seen.insert(format!("{kind}{value}")) {
                found.push(format!(
                    "{} ({where_})",
                    serde_json::to_string(value).unwrap_or_default()
                ));
            }
        }
    }
    let passed = found.len() < LITERALS_FAIL && exempted.len() < LITERALS_FAIL && reads.is_empty();
    Some(Check {
        fix: None,
        name: "literals",
        passed,
        detail: if !reads.is_empty() {
            format!("the port names a recording file: {}", reads.join(", "))
        } else if exempted.len() >= LITERALS_FAIL && found.len() < LITERALS_FAIL {
            format!(
                "{} recorded values are hard-coded on lines marked `{RECORDED_LITERAL}`: a marker \
                 excuses a constant the original takes from a library (at most {}), not a table \
                 of results",
                exempted.len(),
                LITERALS_FAIL - 1
            )
        } else if found.is_empty() {
            "no recorded value is hard-coded".into()
        } else {
            format!(
                "{} recorded value{} hard-coded in the port{}: {}. Compute them; a value that is \
                 the original's own constant is marked `{RECORDED_LITERAL} <why>`",
                found.len(),
                if found.len() == 1 { " is" } else { "s are" },
                if passed { " (below the limit)" } else { "" },
                found.join(", ")
            )
        },
    })
}

/// `generated`: the worker, the loader and the pinned `pyjs` are as `bridge` wrote them, and
/// `_pyjs/` holds nothing else. The other checks skip these files, so an edit there would hide
/// a table of answers or a call to the original from them.
pub fn generated_check(dir: &Path, manifest: &Manifest) -> Check {
    let expected = crate::py_worker::generated(manifest);
    let mut changed: Vec<String> = expected
        .iter()
        .filter(|(path, text)| {
            std::fs::read_to_string(dir.join(path))
                .map_or(true, |t| t.replace("\r\n", "\n") != *text)
        })
        .map(|(path, _)| path.clone())
        .collect();
    let pyjs = dir.join(crate::py_worker::package(manifest)).join("_pyjs");
    let mut extra = Vec::new();
    walk(&pyjs, &mut extra);
    for p in extra {
        let path = rel(dir, &p);
        if !expected.iter().any(|(e, _)| *e == path) {
            changed.push(path);
        }
    }
    changed.sort();
    Check {
        fix: (!changed.is_empty()).then(|| {
            format!(
                "python-anything refresh {} writes them again; put the port's code in its own files",
                dir.display()
            )
        }),
        name: "generated",
        passed: changed.is_empty(),
        detail: if changed.is_empty() {
            "bridge/worker.py, index.cjs and _pyjs/ are as bridge wrote them".into()
        } else {
            format!(
                "changed or added since bridge wrote them: {}; the port goes in the package's own \
                 files, never in the generated ones",
                changed.join(", ")
            )
        },
    }
}

/// File endings Python loads as code besides `.py`: compiled modules and native extensions.
const LOADABLE: [&str; 7] = [".so", ".pyd", ".dylib", ".dll", ".pyc", ".pyo", ".pyw"];

/// `isolated`: the worker runs from a copy of the package with `python -I -S`, so it imports the
/// package and the standard library only. A file in the package that Python could load as code
/// but `gate` cannot read (a native extension, a compiled module) fails, and so does a Python
/// module next to the package, which the worker can no longer import.
pub fn isolated_check(dir: &Path, manifest: &Manifest) -> Check {
    fn all_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                all_files(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let pkg = crate::py_worker::package(manifest);
    let mut files = Vec::new();
    all_files(&dir.join(&pkg), &mut files);
    let mut found: Vec<String> = files
        .iter()
        .filter(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            LOADABLE.iter().any(|end| name.ends_with(end)) || name.contains(".cpython-")
        })
        .map(|p| rel(dir, p))
        .collect();
    // A module beside the package: in the port's folder itself, outside the package, the
    // generated worker and the tests.
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let p = e.path();
            let module = p.is_file() && name.ends_with(".py")
                || p.is_dir() && name != pkg && p.join("__init__.py").is_file();
            if module && !["bridge", "tests"].contains(&name.as_str()) {
                found.push(rel(dir, &p));
            }
        }
    }
    found.sort();
    Check {
        name: "isolated",
        passed: found.is_empty(),
        fix: (!found.is_empty()).then(|| {
            format!(
                "move the code into {pkg}/ as plain .py files, or keep the original for what needs \
                 a native module"
            )
        }),
        detail: if found.is_empty() {
            format!(
                "the worker imports {pkg}/ and the standard library only (python -I -S, from a copy)"
            )
        } else {
            format!(
                "code the worker cannot run or gate cannot read: {}",
                found.join(", ")
            )
        },
    }
}

/// `size`: the port is not much bigger than the original (3x plus 50 lines), which a table of
/// answers would be.
pub fn size_check(dir: &Path, manifest: &Manifest) -> Option<Check> {
    let source: usize = super::source_files(manifest)
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|t| crate::lang::syntax::loc(&t, manifest.language))
        .sum();
    if source == 0 {
        return None;
    }
    let port: usize = port_files(dir, manifest)
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|t| {
            code_only(&t)
                .iter()
                .filter(|l| !l.trim().is_empty() && l.trim() != "\"\"")
                .count()
        })
        .sum();
    let limit = source * 3 + 50;
    Some(Check {
        fix: None,
        name: "size",
        passed: port <= limit,
        detail: format!(
            "{port} lines of Python for {source} of the original (limit {limit}: 3x plus 50)"
        ),
    })
}

fn tool(dir: &Path, program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new(program).args(args).current_dir(dir).output()
}

fn python_module(dir: &Path, module: &str, args: &[&str]) -> Option<std::process::Output> {
    let python = crate::harness_py::python().ok()?;
    Command::new(python)
        .arg("-m")
        .arg(module)
        .args(args)
        .current_dir(dir)
        .output()
        .ok()
}

fn tail(out: &std::process::Output, n: usize) -> String {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Runs ruff (on `PATH`, or `python -m ruff`).
fn ruff(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
    tool(dir, "ruff", args)
        .ok()
        .or_else(|| python_module(dir, "ruff", args))
}

/// The paths the tools look at: the package and the tests, without the generated parts.
fn targets(manifest: &Manifest) -> (String, Vec<String>) {
    let pkg = crate::py_worker::package(manifest);
    (format!("{pkg}/_pyjs"), vec![pkg, "tests".to_string()])
}

/// `format`, `lint`, `types` and `tests`: ruff, mypy and pytest on the port.
pub fn tool_checks(dir: &Path, manifest: &Manifest, notes: &mut Vec<String>) -> Vec<Check> {
    let (generated, paths) = targets(manifest);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut checks = Vec::new();
    let mut fmt = vec!["format", "--check", "--exclude", generated.as_str()];
    fmt.extend(&paths);
    checks.push(match ruff(dir, &fmt) {
        Some(out) => Check {
            fix: None,
            name: "format",
            passed: out.status.success(),
            detail: if out.status.success() {
                "ruff format --check passes".into()
            } else {
                tail(&out, 8)
            },
        },
        None => missing("format", "ruff"),
    });
    let mut lint = vec!["check", "--exclude", generated.as_str()];
    lint.extend(&paths);
    checks.push(match ruff(dir, &lint) {
        Some(out) => Check {
            fix: None,
            name: "lint",
            passed: out.status.success(),
            detail: if out.status.success() {
                "ruff check passes".into()
            } else {
                tail(&out, 15)
            },
        },
        None => missing("lint", "ruff"),
    });
    // mypy --strict warns until M6 (docs/python-anything/PLAN.md): reported, never failing.
    let pkg = crate::py_worker::package(manifest);
    match python_module(dir, "mypy", &["--strict", "--no-error-summary", &pkg]) {
        Some(out) if out.status.success() => checks.push(Check {
            fix: None,
            name: "types",
            passed: true,
            detail: "mypy --strict passes".into(),
        }),
        Some(out) => {
            let errors = String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter(|l| l.contains(": error:"))
                .count();
            notes.push(format!(
                "mypy --strict: {errors} error(s), a warning for now (it fails gate from M6 on):\n{}",
                tail(&out, 8)
            ));
            checks.push(Check {
                fix: None,
                name: "types",
                passed: true,
                detail: format!("warning: mypy --strict reports {errors} error(s)"),
            });
        }
        None => notes.push("mypy is not installed: types were not checked".into()),
    }
    checks.push(
        match python_module(dir, "pytest", &["-q", "-p", "no:cacheprovider", "tests"]) {
            Some(out) => Check {
                fix: None,
                name: "tests",
                passed: out.status.success(),
                detail: tail(&out, if out.status.success() { 1 } else { 15 }),
            },
            None => missing("tests", "pytest"),
        },
    );
    checks
}

fn missing(name: &'static str, tool: &str) -> Check {
    Check {
        fix: Some(format!("python3 -m pip install {tool}")),
        name,
        passed: false,
        detail: format!("{tool} is not installed (python-anything doctor lists what a port needs)"),
    }
}

/// The next step for a failed Python check, where the check gave none.
fn fix(check: &Check, dir: &Path, manifest: &Manifest) -> Option<String> {
    let q = crate::app::cli_path(dir);
    let pkg = crate::py_worker::package(manifest);
    Some(match check.name {
        "format" => format!("ruff format {q}"),
        "lint" => format!("ruff check --fix {q}, then fix what is left by hand"),
        "tests" => format!("python3 -m pytest {q}/tests, then fix the port or the test"),
        "ported" => format!(
            "port the functions still raising NotImplementedError in {q}/{pkg}/port.py, then \
             `python-anything gate {q}` again"
        ),
        "escape hatches" | "spawns" | "runtime" => "compute the results in Python: a port that \
            starts the original, loads code at run time or reads the recording only repeats what \
            it was shown"
            .into(),
        "literals" => format!(
            "compute these values the way the original does; a constant the original takes from \
             a library can stay with a `{RECORDED_LITERAL} <reason>` comment"
        ),
        "size" => "fold repeated code and use the standard library where the original uses a \
                   library"
            .into(),
        _ => return None,
    })
}

/// Every Python-specific check, in the order `gate` reports them.
pub fn checks(dir: &Path, manifest: &Manifest, notes: &mut Vec<String>) -> Vec<Check> {
    let mut checks = all_checks(dir, manifest, notes);
    for c in checks.iter_mut().filter(|c| !c.passed && c.fix.is_none()) {
        c.fix = fix(c, dir, manifest);
    }
    checks
}

fn all_checks(dir: &Path, manifest: &Manifest, notes: &mut Vec<String>) -> Vec<Check> {
    let mut checks = tool_checks(dir, manifest, notes);
    checks.push(generated_check(dir, manifest));
    checks.push(isolated_check(dir, manifest));
    checks.push(ported_check(dir, manifest));
    checks.push(escape_check(dir, manifest));
    checks.push(spawns_check(dir, manifest));
    checks.push(runtime_check(dir, manifest));
    checks.extend(literals_check(dir, manifest));
    checks.extend(size_check(dir, manifest));
    checks.extend(crate::gate_settings::budgets_check(dir, manifest));
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_only_drops_comments_and_strings() {
        let code = code_only(
            "x = 'subprocess'  # subprocess\nimport subprocess\ns = \"\"\"\nos.system\n\"\"\"\n",
        );
        assert!(!code[0].contains("subprocess"), "{code:?}");
        assert!(code[1].contains("subprocess"));
        assert!(!code[3].contains("os.system"), "{code:?}");
    }

    #[test]
    fn marks_count_on_the_line_or_the_comments_above() {
        let lines = [
            "# SPAWNS: the original runs git",
            "subprocess.run(x)",
            "y()",
        ];
        assert!(marked(&lines, 1, SPAWNS));
        assert!(!marked(&lines, 2, SPAWNS));
    }
}
