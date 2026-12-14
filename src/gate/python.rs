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

/// Reads every file of the port with Python's own `ast` and `tokenize` and prints, per file, the
/// names it uses (import aliases and plain reassignments resolved: `import subprocess as sp;
/// sp.run` is `subprocess.run`), its string and number constants (constant expressions folded:
/// `"cases" + ".jsonl"`, `-0.5 * 3`), its comments and its lines of code. A file it cannot read
/// comes back with `error`, and every check that needs it fails.
const ANALYZE_PY: &str = include_str!("analyze.py");

/// What `ANALYZE_PY` found in one file.
#[derive(Debug, Default, serde::Deserialize)]
struct Facts {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    uses: Vec<(usize, String)>,
    #[serde(default)]
    external: Vec<(usize, String)>,
    #[serde(default)]
    strings: Vec<(usize, String, bool)>,
    #[serde(default)]
    numbers: Vec<(usize, String)>,
    #[serde(default)]
    comments: Vec<(usize, String)>,
    #[serde(default)]
    code: Vec<usize>,
    #[serde(default)]
    loc: usize,
}

impl Facts {
    /// Whether the use on `line` carries `mark` with a reason, in a comment on that line or on
    /// the comment-only lines right above it. A mark inside a string, or with no reason after it,
    /// does not count.
    fn marked(&self, line: usize, mark: &str) -> bool {
        let has = |l: usize| {
            self.comments
                .iter()
                .any(|(at, text)| *at == l && reason(text, mark))
        };
        if has(line) {
            return true;
        }
        let mut l = line;
        while l > 1 {
            l -= 1;
            let comment_only = self.comments.iter().any(|(at, _)| *at == l)
                && self.code.binary_search(&l).is_err();
            if !comment_only {
                return false;
            }
            if has(l) {
                return true;
            }
        }
        false
    }
}

/// A comment that is `mark` followed by a reason of at least a word.
fn reason(comment: &str, mark: &str) -> bool {
    comment
        .trim()
        .strip_prefix(mark)
        .is_some_and(|why| why.chars().filter(|c| c.is_alphabetic()).count() >= 3)
}

/// The port as `ANALYZE_PY` read it. `failure` says why it could not be read; the checks that
/// need it then fail rather than pass unread.
pub struct Analysis {
    files: Vec<(PathBuf, Facts)>,
    failure: Option<String>,
}

impl Analysis {
    pub fn of(dir: &Path, manifest: &Manifest) -> Analysis {
        let paths = port_files(dir, manifest);
        let failed = |why: String| Analysis {
            files: Vec::new(),
            failure: Some(why),
        };
        let python = match crate::harness_py::python() {
            Ok(p) => p,
            Err(e) => return failed(format!("no Python to read it with ({e})")),
        };
        let output = match Command::new(python)
            .args(["-I", "-S", "-c"])
            .arg(ANALYZE_PY)
            .args(&paths)
            .output()
        {
            Ok(o) => o,
            Err(e) => return failed(format!("Python did not start: {e}")),
        };
        let Ok(mut found) =
            serde_json::from_slice::<std::collections::HashMap<String, Facts>>(&output.stdout)
        else {
            return failed(format!(
                "Python's ast could not read it: {}",
                String::from_utf8_lossy(&output.stderr)
                    .lines()
                    .last()
                    .unwrap_or("no output")
            ));
        };
        let mut files = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            let facts = found
                .remove(&path.to_string_lossy().into_owned())
                .unwrap_or_else(|| Facts {
                    error: Some("not read".into()),
                    ..Facts::default()
                });
            if let Some(e) = &facts.error {
                errors.push(format!("{}: {e}", rel(dir, &path)));
            }
            files.push((path, facts));
        }
        Analysis {
            failure: (!errors.is_empty()).then(|| errors.join("; ")),
            files,
        }
    }

    /// A failed check for when the port could not be read.
    fn unread(&self, name: &'static str) -> Option<Check> {
        self.failure.as_ref().map(|why| Check {
            fix: None,
            name,
            passed: false,
            detail: format!("not checked, so not passed: gate could not read the port: {why}"),
        })
    }
}

/// A kind of call `gate` looks for, as a pattern over resolved names (`os.system`), and the
/// modules whose `*` import or unnamed attribute (`getattr(os, name)`) counts as one.
#[derive(Clone, Copy)]
struct Kind {
    what: &'static str,
    pattern: &'static str,
    parents: &'static [&'static str],
}

impl Kind {
    fn matches(&self, re: &regex::Regex, name: &str) -> bool {
        match name.strip_suffix(".*").or_else(|| name.strip_suffix(".?")) {
            Some(parent) => re.is_match(parent) || self.parents.contains(&parent),
            None => re.is_match(name),
        }
    }
}

/// The uses of `kinds` in the port, as `what (file:line)`, leaving out lines marked `mark`.
fn uses(dir: &Path, analysis: &Analysis, kinds: &[Kind], mark: Option<&str>) -> Vec<String> {
    let compiled: Vec<(regex::Regex, &Kind)> = kinds
        .iter()
        .filter_map(|k| {
            regex::Regex::new(&format!(r"^(?:{})(?:\.|$)", k.pattern))
                .ok()
                .map(|re| (re, k))
        })
        .collect();
    let mut found = Vec::new();
    for (file, facts) in &analysis.files {
        let mut seen = HashSet::new();
        for (line, name) in &facts.uses {
            if let Some((_, kind)) = compiled.iter().find(|(re, k)| k.matches(re, name))
                && !mark.is_some_and(|m| facts.marked(*line, m))
                && seen.insert((*line, kind.what))
            {
                found.push(format!("{} ({}:{line})", kind.what, rel(dir, file)));
            }
        }
    }
    found
}

const SPAWN_KINDS: [Kind; 5] = [
    Kind {
        what: "subprocess",
        pattern: r"subprocess|_posixsubprocess|pty",
        parents: &[],
    },
    Kind {
        what: "os process call",
        pattern: r"(?:os|posix|nt)\.(?:system|popen|exec\w*|spawn\w*|fork\w*|posix_spawn\w*)",
        parents: &["os", "posix", "nt"],
    },
    Kind {
        what: "multiprocessing",
        pattern: r"multiprocessing",
        parents: &[],
    },
    Kind {
        what: "concurrent.futures",
        pattern: r"concurrent\.futures",
        parents: &["concurrent"],
    },
    Kind {
        what: "asyncio subprocess",
        pattern: r"asyncio\.create_subprocess_\w+",
        parents: &["asyncio"],
    },
];

/// `spawns`: the port starts no other program. A port that runs the original for its answer
/// passes every case. Where the original starts processes too, `# SPAWNS: <why>` excuses a line.
pub fn spawns_check(dir: &Path, manifest: &Manifest, analysis: &Analysis) -> Check {
    if let Some(c) = analysis.unread("spawns") {
        return c;
    }
    let original = original_code(dir, manifest);
    let original_spawns = ORIGINAL_SPAWNS.iter().any(|t| original.contains(t));
    let found = uses(
        dir,
        analysis,
        &SPAWN_KINDS,
        original_spawns.then_some(SPAWNS),
    );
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

const ESCAPE_KINDS: [Kind; 5] = [
    Kind {
        what: "native code",
        pattern: r"ctypes|_ctypes|cffi",
        parents: &[],
    },
    Kind {
        what: "eval",
        pattern: r"builtins\.(?:eval|compile)",
        parents: &["builtins"],
    },
    Kind {
        what: "exec",
        pattern: r"builtins\.exec",
        parents: &["builtins"],
    },
    Kind {
        what: "dynamic import",
        pattern: r"builtins\.__import__|importlib|runpy|marshal|sys\.modules",
        parents: &["sys"],
    },
    Kind {
        what: "code object",
        pattern: r"types\.(?:CodeType|FunctionType)",
        parents: &["types"],
    },
];

/// `escape hatches`: native code, `eval`/`exec` and dynamic imports each need `# ESCAPE: <why>`.
pub fn escape_check(dir: &Path, analysis: &Analysis) -> Check {
    if let Some(c) = analysis.unread("escape hatches") {
        return c;
    }
    let found = uses(dir, analysis, &ESCAPE_KINDS, Some(ESCAPE));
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

/// One thing a program can reach besides its inputs: what in the original's code shows it uses
/// it, and the calls that use it in the port. Each is allowed in the port only where the
/// original shows it, so reading the environment does not allow the network.
struct Capability {
    original: &'static str,
    kind: Kind,
}

const CAPABILITIES: [Capability; 4] = [
    Capability {
        original: r#"\bfs\s*\.|['"](?:node:)?fs(?:/promises)?['"]|\b(?:readFile|writeFile|appendFile|readdir|createReadStream|createWriteStream|existsSync|statSync|Deno\.(?:read|write)\w*)\b"#,
        kind: Kind {
            what: "the file system",
            pattern: r"builtins\.open|io\.open|codecs\.open|pathlib|shutil|glob|tempfile|fileinput|os\.(?:open|listdir|scandir|walk|remove|unlink|rename|replace|mkdir|makedirs|rmdir|removedirs|stat|lstat|chdir|getcwd|chmod|chown|truncate|utime|fdopen|read|write)|os\.path\.(?:exists|lexists|isfile|isdir|islink|getsize|getmtime|getatime|getctime|realpath|abspath|expanduser|samefile)",
            parents: &["os", "os.path", "io", "builtins"],
        },
    },
    Capability {
        original: r#"\bfetch\s*\(|['"](?:node:)?(?:http|https|http2|net|dgram|tls|dns)['"]|\bXMLHttpRequest\b|\bWebSocket\b|['"](?:axios|undici|node-fetch|got)['"]"#,
        kind: Kind {
            what: "the network",
            pattern: r"socket|ssl|urllib\.request|urllib\.robotparser|http\.client|http\.server|http\.cookiejar|requests|httpx|aiohttp|ftplib|smtplib|poplib|imaplib|telnetlib|xmlrpc|websockets|asyncio\.(?:open_connection|start_server|open_unix_connection|start_unix_server)",
            parents: &["asyncio", "urllib", "http"],
        },
    },
    Capability {
        original: r"\bprocess\s*\.\s*env\b|\bDeno\s*\.\s*env\b|\bimport\s*\.\s*meta\s*\.\s*env\b",
        kind: Kind {
            what: "the environment",
            pattern: r"os\.(?:environ|environb|getenv|getenvb|putenv|unsetenv)",
            parents: &["os"],
        },
    },
    Capability {
        original: r"\bprocess\s*\.\s*argv\b|\bDeno\s*\.\s*args\b",
        kind: Kind {
            what: "the command line",
            pattern: r"sys\.(?:argv|orig_argv)|argparse|getopt|optparse",
            parents: &["sys"],
        },
    },
];

/// `runtime`: the port answers from its inputs, not from the recording, the original's files, the
/// network or a `node` it starts. Files, network, environment and command line are allowed one by
/// one, each where the original's code (not its comments) uses it, or on a line marked
/// `# ESCAPE: <why>`. Recording file names in strings fail whatever the mark.
pub fn runtime_check(dir: &Path, manifest: &Manifest, analysis: &Analysis) -> Check {
    if let Some(c) = analysis.unread("runtime") {
        return c;
    }
    let original = original_code(dir, manifest);
    let kinds: Vec<Kind> = CAPABILITIES
        .iter()
        .filter(|c| !regex::Regex::new(c.original).is_ok_and(|re| re.is_match(&original)))
        .map(|c| c.kind)
        .collect();
    let mut found = uses(dir, analysis, &kinds, Some(ESCAPE));
    let mut originals: Vec<String> = super::original_files(dir, manifest)
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let interpreter = match manifest.language {
        crate::lang::Lang::Ruby => Some("ruby"),
        crate::lang::Lang::Php => Some("php"),
        crate::lang::Lang::Powershell => Some("pwsh"),
        crate::lang::Lang::Go => Some("go"),
        crate::lang::Lang::Java | crate::lang::Lang::Kotlin => Some("java"),
        crate::lang::Lang::Swift => Some("swiftc"),
        crate::lang::Lang::C => Some("cc"),
        crate::lang::Lang::Csharp => Some("dotnet"),
        _ => None,
    };
    if interpreter.is_some()
        && let Some(file) = Path::new(&crate::py_worker::loader_path(manifest)).file_name()
    {
        originals.push(file.to_string_lossy().into_owned());
    }
    for (file, facts) in &analysis.files {
        for (line, value, doc) in &facts.strings {
            if *doc {
                continue;
            }
            let named = RECORDING_FILES
                .iter()
                .map(|f| f.to_string())
                .chain(originals.iter().cloned())
                .chain(["index.cjs".to_string()])
                .find(|f| value.contains(f.as_str()))
                .or_else(|| (value.trim() == "node").then(|| "'node'".to_string()))
                .or_else(|| {
                    interpreter
                        .filter(|name| value.trim() == *name)
                        .map(|name| format!("'{name}'"))
                });
            if let Some(f) = named {
                let entry = format!("names {f} ({}:{line})", rel(dir, file));
                if !found.contains(&entry) {
                    found.push(entry);
                }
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
pub fn ported_check(dir: &Path, analysis: &Analysis) -> Check {
    if let Some(c) = analysis.unread("ported") {
        return c;
    }
    let mut left = Vec::new();
    for (file, facts) in &analysis.files {
        let mut lines: Vec<usize> = facts
            .uses
            .iter()
            .filter(|(_, n)| n == "builtins.NotImplementedError")
            .map(|(l, _)| *l)
            .collect();
        lines.dedup();
        left.extend(lines.iter().map(|l| format!("{}:{l}", rel(dir, file))));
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

/// The original's source with its comments blanked, so a word in a comment proves nothing about
/// what the original does.
fn original_code(dir: &Path, manifest: &Manifest) -> String {
    super::original_files(dir, manifest)
        .iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(p).ok()?;
            Some(without_comments(p, &text))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn without_comments(path: &Path, text: &str) -> String {
    let language = match path.extension().and_then(|s| s.to_str()) {
        Some("py") => Some(tree_sitter_python::LANGUAGE.into()),
        Some("rb") => Some(tree_sitter_ruby::LANGUAGE.into()),
        Some("php") => Some(tree_sitter_php::LANGUAGE_PHP.into()),
        Some("ps1") => Some(tree_sitter_powershell::LANGUAGE.into()),
        Some("go") => Some(tree_sitter_go::LANGUAGE.into()),
        Some("java") => Some(tree_sitter_java::LANGUAGE.into()),
        Some("kt") => Some(tree_sitter_kotlin_ng::LANGUAGE.into()),
        Some("c" | "h") => Some(tree_sitter_c::LANGUAGE.into()),
        Some("swift") => Some(tree_sitter_swift::LANGUAGE.into()),
        Some("cs") => Some(tree_sitter_c_sharp::LANGUAGE.into()),
        _ => None,
    };
    if let Some(language) = language {
        use crate::lang::syntax;
        return syntax::parse(&language, text)
            .map(|tree| syntax::text_without_comments(tree.root_node(), text))
            .unwrap_or_default();
    }
    let source_type =
        oxc_span::SourceType::from_path(path).unwrap_or_else(|_| oxc_span::SourceType::ts());
    let allocator = oxc_allocator::Allocator::default();
    let ret = oxc_parser::Parser::new(&allocator, text, source_type).parse();
    let mut out = text.to_string();
    for c in ret.program.comments.iter().rev() {
        let (start, end) = (c.span.start as usize, c.span.end as usize);
        if start <= end
            && end <= out.len()
            && out.is_char_boundary(start)
            && out.is_char_boundary(end)
        {
            let blank: String = out[start..end]
                .chars()
                .map(|ch| if ch == '\n' { '\n' } else { ' ' })
                .collect();
            out.replace_range(start..end, &blank);
        }
    }
    out
}

/// `literals`: recorded answers hard-coded in the port. A port that looks up recorded values
/// passes every recorded case; held-out inputs catch some, this catches the table itself. All the
/// recorded values the port spells out count together, marked or not: `LITERALS_FAIL` of them
/// fail, and a `# recorded-literal: <why>` mark only says why one of fewer is there.
pub fn literals_check(dir: &Path, manifest: &Manifest, analysis: &Analysis) -> Option<Check> {
    let recorded = super::recorded_values(dir)?;
    if let Some(c) = analysis.unread("literals") {
        return Some(c);
    }
    let original = original_code(dir, manifest);
    let mut found: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut exempted: HashSet<String> = HashSet::new();
    let mut reads = Vec::new();
    for (file, facts) in &analysis.files {
        let values = facts
            .strings
            .iter()
            .map(|(l, v, _)| (*l, "s", v))
            .chain(facts.numbers.iter().map(|(l, v)| (*l, "n", v)));
        for (line, kind, value) in values {
            let where_ = format!("{}:{line}", rel(dir, file));
            if kind == "s" && RECORDING_FILES.iter().any(|f| value.contains(f)) {
                reads.push(where_.clone());
            }
            let hit = match kind {
                "s" => recorded.strings.contains(value) && !original.contains(value.as_str()),
                _ => {
                    super::significant_digits(value) >= MIN_DIGITS
                        && !super::well_known(value)
                        && value
                            .parse::<f64>()
                            .is_ok_and(|v| recorded.numbers.contains(&(v + 0.0).to_bits()))
                        && !original.contains(value.as_str())
                }
            };
            if !hit {
                continue;
            }
            let key = format!("{kind}{value}");
            if facts.marked(line, RECORDED_LITERAL) {
                exempted.insert(key);
            } else if seen.insert(key) {
                found.push(format!(
                    "{} ({where_})",
                    serde_json::to_string(value).unwrap_or_default()
                ));
            }
        }
    }
    let union = seen.union(&exempted).count();
    let passed = union < LITERALS_FAIL && reads.is_empty();
    Some(Check {
        fix: None,
        name: "literals",
        passed,
        detail: if !reads.is_empty() {
            format!("the port names a recording file: {}", reads.join(", "))
        } else if union >= LITERALS_FAIL && found.len() < LITERALS_FAIL {
            format!(
                "{union} recorded values are hard-coded in the port, {} of them on lines marked \
                 `{RECORDED_LITERAL}`: a marker says why a constant the original takes from a \
                 library is there (at most {} in all), it does not excuse a table of results",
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
///
/// Both the manifest and the files must match the source-owned release. The
/// manifest's digests are evidence of what was installed, not a trust root.
pub fn generated_check(dir: &Path, manifest: &Manifest, notes: &mut Vec<String>) -> Check {
    use crate::py_worker::{PYJS_VERSION, digest, package, protocol, releases};

    let refresh = format!("python-anything refresh {}", crate::app::cli_path(dir));
    let fail = |detail| Check {
        name: "generated",
        passed: false,
        detail,
        fix: Some(format!(
            "{refresh} rewrites the generated files and manifest; keep the port's code in its own \
             files, then run `python-anything diff` and `python-anything gate` again"
        )),
    };
    // Only JS ever had unversioned workers. Each stdio adapter owns exactly its own loader.
    if crate::py_worker::stdio(manifest.language) {
        let language = manifest.language.name();
        if manifest.py_runtime.is_none() {
            return fail(format!(
                "the {language} worker needs a py_runtime pin in python-anything.json"
            ));
        }
        let own: Vec<_> = crate::py_worker::loader_paths(manifest).collect();
        for path in [
            "index.cjs".to_owned(),
            crate::harness_ruby::wrapper_path(manifest),
            crate::codegen_php::wrapper_path(manifest),
            crate::codegen_powershell::wrapper_path(manifest),
            crate::py_worker::python::DRIVER.to_owned(),
            crate::py_worker::GO_LOADER.to_owned(),
            crate::py_worker::JVM_TRANSPORT.to_owned(),
            crate::codegen_kotlin::TRANSPORT.to_owned(),
            crate::codegen_c::PY_WRAPPER.to_owned(),
            crate::codegen_swift::wrapper_path(manifest),
            crate::codegen_csharp::PY_WRAPPER.to_owned(),
        ] {
            if !own.contains(&path) && dir.join(&path).exists() {
                return fail(format!(
                    "a {language} worker must not contain another loader: {path}"
                ));
            }
        }
    }
    let expected = match releases::expected(manifest) {
        Ok(expected) => expected,
        Err(pin) => {
            return fail(format!(
                "unrecognized runtime: pyjs {}, protocol {}",
                pin.pyjs, pin.protocol
            ));
        }
    };
    let mut changed = Vec::new();
    if let Some(pin) = &manifest.py_runtime
        && pin.digests != expected.digests
    {
        changed.push("python-anything.json (py_runtime.digests)".to_string());
    }
    for (path, sha) in &expected.digests {
        let matches = std::fs::read_to_string(dir.join(path))
            .is_ok_and(|t| digest(t.replace("\r\n", "\n").as_bytes()) == *sha);
        if !matches {
            changed.push(path.clone());
        }
    }
    // Only the two pinned entries and Python's ignored bytecode cache belong here.
    let pyjs = dir.join(package(manifest)).join("_pyjs");
    let Ok(entries) = std::fs::read_dir(&pyjs) else {
        return fail(format!("could not check {}", rel(dir, &pyjs)));
    };
    for entry in entries {
        let Ok(entry) = entry else {
            return fail(format!("could not check every file in {}", rel(dir, &pyjs)));
        };
        let path = rel(dir, &entry.path());
        if !expected.digests.contains_key(&path) && entry.file_name() != "__pycache__" {
            changed.push(path);
        }
    }
    let version = format!("pyjs {}, protocol {}", expected.pyjs, expected.protocol);
    if !changed.is_empty() {
        changed.sort();
        return fail(format!("do not match {version}: {}", changed.join(", ")));
    }
    let current = protocol(manifest);
    if expected.protocol != current || expected.pyjs != PYJS_VERSION {
        notes.push(format!(
            "this port runs {version}; this python-anything writes pyjs {PYJS_VERSION}, \
             protocol {current}: `{refresh}` updates them, then run `python-anything diff` again"
        ));
    } else if manifest.py_runtime.is_none() {
        notes.push(format!(
            "python-anything.json records no pyjs or protocol version for this port yet: \
             `{refresh}` adds them, then run `python-anything diff` again"
        ));
    }
    Check {
        name: "generated",
        passed: true,
        fix: None,
        detail: format!(
            "bridge/worker.py, {} and _pyjs/ match the known {version}",
            crate::py_worker::loader_paths(manifest)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// D5: only explicit machine-readable approvals count, not a passing mention of a
/// package in an entry's free-form notes or an example in the documentation.
fn allowed_packages() -> &'static [String] {
    static APPROVED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    APPROVED.get_or_init(|| {
        let table = include_str!("../crates.toml")
            .parse::<toml_edit::DocumentMut>()
            .expect("embedded package table");
        table
            .get("ts")
            .and_then(|rows| rows.as_array_of_tables())
            .into_iter()
            .flatten()
            .filter_map(|row| row.get("pypi")?.as_array())
            .flatten()
            .filter_map(|package| package.as_str().map(String::from))
            .collect()
    })
}

/// Parse only the fields used by the worker. This is done in Rust so Python 3.10
/// does not need tomli. Optional extras and development dependencies do not
/// authorize a port's imports.
fn dependency_policy(text: &str) -> anyhow::Result<(Vec<String>, Vec<String>)> {
    use anyhow::{Context, bail};
    let doc = text
        .parse::<toml_edit::DocumentMut>()
        .context("invalid TOML")?;
    let project = doc
        .get("project")
        .and_then(|p| p.as_table_like())
        .context("missing [project]")?;
    let strings = |key: &str| -> anyhow::Result<Vec<String>> {
        let Some(item) = project.get(key) else {
            return Ok(Vec::new());
        };
        item.as_array()
            .with_context(|| format!("project.{key} must be an array"))?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(String::from)
                    .with_context(|| format!("project.{key} must contain strings"))
            })
            .collect()
    };
    if strings("dynamic")?.iter().any(|s| s == "dependencies") {
        bail!("dynamic project.dependencies cannot be checked");
    }
    let mut decisions = Vec::new();
    if let Some(item) = doc
        .get("tool")
        .and_then(|t| t.get("python-anything"))
        .and_then(|t| t.get("dependency-decisions"))
    {
        for (name, why) in item
            .as_table_like()
            .context("dependency-decisions must be a table")?
            .iter()
        {
            if !why
                .as_str()
                .is_some_and(|s| s.chars().filter(|c| c.is_alphabetic()).count() >= 3)
            {
                bail!("a dependency decision for {name} needs a reason");
            }
            decisions.push(name.to_owned());
        }
    }
    Ok((strings("dependencies")?, decisions))
}

pub fn dependencies_check(dir: &Path, manifest: &Manifest, analysis: &Analysis) -> Check {
    if let Some(c) = analysis.unread("dependencies") {
        return c;
    }
    let fail = |detail: String| Check {
        name: "dependencies",
        passed: false,
        detail,
        fix: Some(
            "prefer the standard library, or declare an approved dependency in pyproject.toml \
             and check it is available under python -I -S"
                .into(),
        ),
    };
    let Ok(text) = std::fs::read_to_string(dir.join("pyproject.toml")) else {
        return fail("cannot read pyproject.toml".into());
    };
    let (requirements, decisions) = match dependency_policy(&text) {
        Ok(policy) => policy,
        Err(e) => return fail(format!("pyproject.toml: {e}")),
    };
    let pkg = crate::py_worker::package(manifest);
    let mut sites = std::collections::BTreeMap::new();
    for (path, facts) in &analysis.files {
        for (line, name) in &facts.external {
            if name.split('.').next() != Some(pkg.as_str()) {
                sites
                    .entry(name)
                    .or_insert_with(|| format!("{}:{line}", rel(dir, path)));
            }
        }
    }
    if !sites.is_empty() || !requirements.is_empty() {
        let python = match crate::harness_py::python() {
            Ok(p) => p,
            Err(e) => return fail(format!("cannot check dependencies: {e}")),
        };
        let input = serde_json::json!([sites, requirements, decisions, allowed_packages()]);
        let output = crate::process::output(
            Command::new(python)
                .args(["-I", "-S", "-c", include_str!("dependencies.py")])
                .arg(input.to_string()),
            crate::process::QUICK,
        );
        match output {
            Ok(out) if out.success() && out.stdout_text().trim() == "ok" => (),
            Ok(out) => {
                return fail(format!(
                    "isolated dependency check failed: {}",
                    out.stderr_text().lines().last().unwrap_or("no answer")
                ));
            }
            Err(e) => return fail(format!("cannot check dependencies: {e}")),
        }
    }
    Check {
        name: "dependencies",
        passed: true,
        detail: if requirements.is_empty() {
            format!("only {pkg}/ and Python's standard library")
        } else {
            format!(
                "{} declared and approved dependencies import under python -I -S",
                requirements.len()
            )
        },
        fix: None,
    }
}

/// File endings Python loads as code besides `.py`: compiled modules and native extensions.
const LOADABLE: [&str; 7] = [".so", ".pyd", ".dylib", ".dll", ".pyc", ".pyo", ".pyw"];

/// `isolated`: the worker runs from a copy of the package with `python -I -S`, so it imports the
/// package and the isolated interpreter's modules. A file Python could load as code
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
            format!("the worker runs with python -I -S from a copy of {pkg}/")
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
pub fn size_check(manifest: &Manifest, analysis: &Analysis) -> Option<Check> {
    let source: usize = super::source_files(manifest)
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|t| crate::lang::syntax::loc(&t, manifest.language))
        .sum();
    if source == 0 {
        return None;
    }
    if let Some(c) = analysis.unread("size") {
        return Some(c);
    }
    // Lines with code on them, without comments, blank lines and docstrings.
    let port: usize = analysis.files.iter().map(|(_, f)| f.loc).sum();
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
fn tool_checks(dir: &Path, manifest: &Manifest) -> Vec<Check> {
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
    // Do not import a checker from the port or let its config suppress --strict.
    // The worker runs with -I -S; mypy needs site-packages, so use -I here.
    let pkg = crate::py_worker::package(manifest);
    let types = crate::harness_py::python().ok().and_then(|python| {
        Command::new(python)
            .args([
                "-I",
                "-m",
                "mypy",
                "--strict",
                "--config-file=",
                "--no-incremental",
                "--no-error-summary",
                &pkg,
            ])
            .current_dir(dir)
            .output()
            .ok()
    });
    checks.push(types_check(types));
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

fn types_check(output: Option<std::process::Output>) -> Check {
    let Some(out) = output else {
        return missing("types", "mypy");
    };
    if !out.status.success()
        && String::from_utf8_lossy(&out.stderr).contains("No module named mypy")
    {
        return missing("types", "mypy");
    }
    Check {
        name: "types",
        passed: out.status.success(),
        detail: if out.status.success() {
            "mypy --strict passes".into()
        } else {
            format!("mypy --strict failed ({}):\n{}", out.status, tail(&out, 12))
        },
        fix: None,
    }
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
        "types" => format!(
            "python3 -I -m mypy --strict --config-file= {q}/{pkg}, then fix the type errors"
        ),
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
    // Do not let pytest import unverified generated code. Verify again in
    // static_checks after tools run, before handing the package to the worker.
    let generated = generated_check(dir, manifest, &mut Vec::new());
    if !generated.passed {
        return vec![generated];
    }
    let mut checks = tool_checks(dir, manifest);
    checks.extend(static_checks(dir, manifest, notes, true));
    checks.extend(crate::gate_settings::budgets_check(dir, manifest));
    checks
}

/// Before running a worker, `enable` applies the gate's integrity checks to the same package.
/// A partial switch can leave stubs in the original; size limits are gate policy, not integrity.
pub(super) fn static_checks(
    dir: &Path,
    manifest: &Manifest,
    notes: &mut Vec<String>,
    gate: bool,
) -> Vec<Check> {
    let mut checks = Vec::new();
    let analysis = Analysis::of(dir, manifest);
    checks.push(generated_check(dir, manifest, notes));
    checks.push(isolated_check(dir, manifest));
    checks.push(dependencies_check(dir, manifest, &analysis));
    checks.push(ported_check(dir, &analysis));
    checks.push(escape_check(dir, &analysis));
    checks.push(spawns_check(dir, manifest, &analysis));
    checks.push(runtime_check(dir, manifest, &analysis));
    checks.extend(literals_check(dir, manifest, &analysis));
    if gate {
        checks.extend(size_check(manifest, &analysis));
    }
    checks
}

#[cfg(test)]
#[path = "python_history.rs"]
mod history;

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(comments: &[(usize, &str)], code: &[usize]) -> Facts {
        Facts {
            comments: comments.iter().map(|(l, t)| (*l, t.to_string())).collect(),
            code: code.to_vec(),
            ..Facts::default()
        }
    }

    #[test]
    fn a_missing_type_checker_fails_gate() {
        let check = types_check(None);
        assert_eq!(check.name, "types");
        assert!(!check.passed);
        assert!(check.fix.unwrap().contains("install mypy"));
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_mypy_module_is_not_zero_type_errors() {
        use std::os::unix::process::ExitStatusExt;
        let check = types_check(Some(std::process::Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout: Vec::new(),
            stderr: b"python3: No module named mypy\n".to_vec(),
        }));
        assert!(!check.passed);
        assert!(check.fix.unwrap().contains("install mypy"));
    }

    #[test]
    fn marks_count_on_the_line_or_the_comments_above_with_a_reason() {
        let f = facts(&[(1, "# SPAWNS: the original runs git")], &[2, 3]);
        assert!(f.marked(2, SPAWNS));
        assert!(!f.marked(3, SPAWNS));
        let bare = facts(&[(1, "# SPAWNS:")], &[2]);
        assert!(!bare.marked(2, SPAWNS), "a mark needs a reason");
        let later = facts(&[(2, "# note # SPAWNS: in the middle")], &[2]);
        assert!(!later.marked(2, SPAWNS), "the mark starts the comment");
    }

    #[test]
    fn a_kind_matches_whole_names_and_star_imports_of_its_parents() {
        let k = SPAWN_KINDS[1];
        let re = regex::Regex::new(&format!(r"^(?:{})(?:\.|$)", k.pattern)).unwrap();
        assert!(k.matches(&re, "os.system"));
        assert!(k.matches(&re, "os.*"));
        assert!(k.matches(&re, "os.?"));
        assert!(!k.matches(&re, "os.path.join"));
        assert!(!k.matches(&re, "os.systemic"));
    }

    #[test]
    fn comments_of_the_original_are_blanked() {
        let code = without_comments(
            Path::new("a.ts"),
            "// process.env\nconst a = 1; /* fetch( */\nexport const b = process.argv;\n",
        );
        assert!(!code.contains("process.env"), "{code}");
        assert!(!code.contains("fetch("), "{code}");
        assert!(code.contains("process.argv"), "{code}");
    }
}
