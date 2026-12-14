//! The `py-worker` bridge: a TS/JS, Python, Ruby, PHP, PowerShell, Go, Java, Kotlin, C#, C or Swift unit ported to pure Python.
//!
//! `bridge` writes a Python package with typed stubs (`<pkg>/port.py`), a pinned copy of `pyjs`
//! (`<pkg>/_pyjs/`), a generated worker (`bridge/worker.py`) and a wrapper in the source
//! language. JS uses a Node worker thread to pump standard I/O for synchronous callers.
//! The other source adapters use standard I/O without Node.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::bridge::{JsOnly, Manifest, Outcome};
use crate::lang::Lang;
use crate::ts::exports::{ExportedClass, ExportedFn, Param};

pub(crate) mod python;
pub(crate) mod releases;

/// Reject unsupported comparison overrides before editing a saved manifest
/// or capturing inputs through the native test adapter.
pub fn check_record_policy(
    m: &Manifest,
    no_messages: bool,
    tolerance: Option<f64>,
    ignore_order: bool,
    from_tests: bool,
) -> Result<()> {
    if python::active(m)
        && (no_messages || tolerance.is_some_and(|t| t != 0.0) || ignore_order || from_tests)
    {
        bail!(
            "Python source workers require exact types, values and exception messages: omit --no-messages, --float-tolerance, --ignore-key-order and --from-tests; use positional --inputs"
        );
    }
    Ok(())
}

/// The generated worker; `__PACKAGE__` and `__FUNCTIONS__` are filled in per port.
const WORKER_PY: &str = include_str!("py_worker/worker.py");
/// The generated loader; `__CODEC__` and `__FUNCTIONS__` are filled in per port.
const INDEX_CJS: &str = include_str!("py_worker/index.cjs");
/// `pyjs`, copied pinned into each port as `<pkg>/_pyjs/`.
pub const PYJS_INIT: &str = include_str!("../pyjs/pyjs/__init__.py");
/// The `pyjs` version a port gets, recorded in `<pkg>/_pyjs/VERSION`.
pub const PYJS_VERSION: &str = "0.4.0";
/// The version of the line protocol between `index.cjs` and `worker.py`. 2: the worker writes a
/// ready line first, and replies name a failure kind (`failure`).
/// 3: typed-array bytes, RegExp lastIndex and per-request case identifiers.
/// 4: failures carry a kind separately from error text, including in JS observations.
/// 5: JS uses a dedicated thread to drive the worker over standard I/O, including on Windows.
pub const PROTOCOL: u32 = 5;

/// Existing non-JS adapters retain their unchanged version-4 bytes and pins.
pub(crate) fn protocol(m: &Manifest) -> u32 {
    if m.language == Lang::Ts { PROTOCOL } else { 4 }
}

/// What a port's generated files were written with (`python-anything.json`, `py_runtime`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Runtime {
    pub protocol: u32,
    pub pyjs: String,
    /// The SHA-256 of each generated file, by its path in the port.
    pub digests: std::collections::BTreeMap<String, String>,
}

/// The [`Runtime`] this version of the tool writes for `m`.
pub fn runtime(m: &Manifest) -> Runtime {
    Runtime {
        protocol: protocol(m),
        pyjs: PYJS_VERSION.into(),
        digests: generated(m)
            .into_iter()
            .map(|(path, text)| (path, digest(text.as_bytes())))
            .collect(),
    }
}

pub fn digest(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The worker inside a port folder.
pub const WORKER: &str = "bridge/worker.py";
pub(crate) const GO_LOADER: &str = "go/wrapper.go";
pub(crate) const JVM_TRANSPORT: &str = "java/pythonanything/JvmWorker.java";

/// Both JVM adapters need a per-unit wrapper and a distinct pinned transport.
pub(crate) fn loader_paths(m: &Manifest) -> impl Iterator<Item = String> {
    let transport = match m.language {
        Lang::Java => Some(JVM_TRANSPORT),
        Lang::Kotlin => Some(crate::codegen_kotlin::TRANSPORT),
        _ => None,
    };
    std::iter::once(loader_path(m)).chain(transport.map(str::to_owned))
}

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "match", "case", "type",
];

/// A Python identifier for a JS name: `snake_case`, with `_` after a keyword.
pub fn py_name(js: &str) -> String {
    let snake = crate::bridge::snake_case(js);
    let snake = snake.trim_start_matches("r#").to_string();
    if KEYWORDS.contains(&snake.as_str()) {
        format!("{snake}_")
    } else {
        snake
    }
}

/// The import name of the port's package: `text-py` gives `text_py`.
pub fn package(m: &Manifest) -> String {
    m.crate_name.replace('-', "_")
}

/// The default port name for a unit: `src/text.ts` gives `text-py`.
pub fn default_name(unit_id: &str) -> String {
    let base = unit_id
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("unit")
        .split('.')
        .next()
        .unwrap_or("unit");
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        "unit-py".into()
    } else if trimmed.as_bytes()[0].is_ascii_digit() {
        format!("unit-{trimmed}-py")
    } else {
        format!("{trimmed}-py")
    }
}

pub(crate) fn function_reason(f: &ExportedFn, method: bool) -> Option<&'static str> {
    if f.is_generator {
        Some("it is a generator")
    } else if method && crate::codegen::is_async(f) {
        Some("it is an async method")
    } else if f.params.iter().any(|p| p.rest) {
        Some("it takes a rest parameter")
    } else {
        None
    }
}

pub(crate) fn class_reason(c: &ExportedClass) -> Option<&str> {
    if c.constructor.iter().any(|p| p.rest) {
        return Some("its constructor takes a rest parameter");
    }
    c.blocker
        .as_deref()
        .or_else(|| c.methods.iter().find_map(|f| function_reason(f, true)))
}

/// Source adapters that bind arguments before sending them over standard I/O.
/// TS/JS uses the JS codec, not these adapters, even though it also uses stdio since P5.
pub(crate) fn stdio(language: Lang) -> bool {
    matches!(
        language,
        Lang::Python
            | Lang::Ruby
            | Lang::Php
            | Lang::Powershell
            | Lang::Go
            | Lang::Java
            | Lang::Kotlin
            | Lang::Csharp
            | Lang::C
            | Lang::Swift
    )
}

/// Ruby binds the defaults before calling the worker. A call, constant or interpolation in a
/// default would otherwise need the original module loaded during replay. Accept literals only.
fn ruby_literal(value: &str) -> bool {
    use crate::lang::syntax;
    let Some(tree) = syntax::parse(&tree_sitter_ruby::LANGUAGE.into(), value) else {
        return false;
    };
    let root = tree.root_node();
    if root.has_error() || root.named_child_count() != 1 {
        return false;
    }
    let mut literal = true;
    syntax::walk(root, |node| {
        if node.is_named() {
            literal &= matches!(
                node.kind(),
                "program"
                    | "string"
                    | "string_content"
                    | "escape_sequence"
                    | "integer"
                    | "float"
                    | "true"
                    | "false"
                    | "nil"
                    | "array"
                    | "hash"
                    | "pair"
            ) || (node.kind() == "unary"
                && syntax::text(node, value).starts_with(['-', '+'])
                && node
                    .named_child(0)
                    .is_some_and(|n| matches!(n.kind(), "integer" | "float")));
        }
    });
    literal
}

pub(crate) fn ruby_reason(f: &ExportedFn) -> Option<String> {
    if f.prints || !f.mutates.is_empty() {
        return Some("the Ruby worker cannot replay output or argument mutation".into());
    }
    let mut names = std::collections::HashSet::new();
    for p in &f.params {
        if !names.insert(py_name(&p.name)) {
            return Some("two parameters have the same Python name".into());
        }
        if let Some(default) = &p.default
            && !ruby_literal(default)
        {
            return Some(format!(
                "the Ruby worker needs a literal default for `{}`",
                p.name
            ));
        }
    }
    None
}

/// What the worker cannot carry yet, as a reason to refuse the bridge.
fn unsupported(m: &Manifest) -> Option<String> {
    if stdio(m.language) {
        let language = m.language.name();
        if !m.classes.is_empty() {
            return Some(format!("the {language} worker does not bridge classes"));
        }
        if m.language == Lang::Python {
            return python::check(m).err().map(|e| e.to_string());
        }
        if m.language == Lang::Go {
            return crate::codegen_go::py_manifest_reason(m);
        }
        if m.language == Lang::Swift {
            if !cfg!(all(unix, target_pointer_width = "64")) {
                return Some("the Swift worker needs a 64-bit Unix host".into());
            }
            return crate::codegen_swift::py_check(m)
                .err()
                .map(|e| e.to_string());
        }
        if m.language == Lang::C {
            return crate::codegen_c::py_manifest_reason(m);
        }
        if m.language == Lang::Csharp {
            return crate::codegen_csharp::py_manifest_reason(m);
        }
        if matches!(m.language, Lang::Java | Lang::Kotlin) {
            if cfg!(windows) {
                return Some(format!("the {language} worker needs a Unix host"));
            }
            let check = if m.language == Lang::Java {
                crate::codegen_java::py_check(m)
            } else {
                crate::codegen_kotlin::py_check(m)
            };
            return check.err().map(|e| e.to_string());
        }
        let mut names = std::collections::HashSet::new();
        for f in &m.exports {
            if !names.insert(py_name(&f.name)) {
                return Some(format!("two {language} exports have the same Python name"));
            }
            let reason = match m.language {
                Lang::Php => crate::codegen_php::py_reason(f),
                Lang::Powershell => crate::codegen_powershell::py_reason(f),
                _ => ruby_reason(f),
            };
            if let Some(reason) = reason {
                return Some(format!("`{}`: {reason}", f.name));
            }
        }
    }
    for c in &m.classes {
        if let Some(why) = class_reason(c) {
            return Some(format!("class `{}` ({}:{}): {why}", c.name, c.file, c.line));
        }
    }
    for f in &m.exports {
        if let Some(why) = function_reason(f, false) {
            return Some(format!(
                "`{}` ({}:{}): {why}, which the py-worker bridge does not carry yet",
                f.name, f.file, f.line
            ));
        }
    }
    None
}

/// Compile static patterns with *the same* translator that will run in the staged
/// port. Pattern text is JSON data, never Python source. Dynamic patterns are checked
/// on the wire. Do not require a Python interpreter for a unit with no static regexps.
fn check_regexps(m: &Manifest) -> Result<()> {
    let files: std::collections::BTreeSet<_> = m
        .exports
        .iter()
        .map(|f| &f.file)
        .chain(m.classes.iter().map(|c| &c.file))
        .collect();
    let mut patterns = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(m.root.join(file))
            .with_context(|| format!("reading {file} for regular expressions"))?;
        for (line, source, flags) in
            crate::ts::scan::scan(file, &crate::ts::script_of(file, &text)).regexps
        {
            patterns.push((file, line, source, flags));
        }
    }
    if patterns.is_empty() {
        return Ok(());
    }
    const CHECK: &str = r#"
import json, sys
for filename, line, source, flags in json.loads(sys.argv[1]):
    try:
        RegExp(source, flags)
    except (ValueError, RecursionError) as e:
        sys.exit(f"{filename}:{line}: /{source}/{flags}: {e}")
"#;
    let out = crate::process::output(
        Command::new(crate::harness_py::python()?)
            .args(["-I", "-S", "-c"])
            .arg(format!("{PYJS_INIT}\n{CHECK}"))
            .arg(serde_json::to_string(&patterns)?),
        crate::process::QUICK,
    )?;
    if !out.success() {
        bail!(
            "py-worker cannot translate this regular expression: {}",
            out.stderr_text().trim()
        );
    }
    Ok(())
}

pub(crate) fn typed_kind(t: &str) -> bool {
    matches!(
        t,
        "Int8Array"
            | "Uint8ClampedArray"
            | "Int16Array"
            | "Uint16Array"
            | "Int32Array"
            | "Uint32Array"
            | "Float16Array"
            | "Float32Array"
            | "Float64Array"
            | "BigInt64Array"
            | "BigUint64Array"
    )
}

/// The indexes of the parameters a function changes in place.
fn changed(f: &ExportedFn) -> Vec<usize> {
    f.params
        .iter()
        .enumerate()
        .filter(|(_, p)| f.mutates.contains(&p.name))
        .map(|(i, _)| i)
        .collect()
}

/// A TS type from the TS-like dialect as a Python type hint.
pub fn py_type(ts: &str) -> String {
    let t = ts.trim();
    if t.is_empty() {
        return "Any".into();
    }
    if let Some(parts) = split_top(t, '|') {
        let mut hints: Vec<String> = Vec::new();
        for p in parts {
            let h = py_type(&p);
            if !hints.contains(&h) {
                hints.push(h);
            }
        }
        if hints.iter().any(|h| h == "Any") {
            return "Any".into();
        }
        return hints.join(" | ");
    }
    if let Some(inner) = t.strip_suffix("[]") {
        return format!("list[{}]", py_type(inner));
    }
    if let Some(inner) = t
        .strip_prefix("Array<")
        .or_else(|| t.strip_prefix("ReadonlyArray<"))
        .and_then(|r| r.strip_suffix('>'))
    {
        return format!("list[{}]", py_type(inner));
    }
    if let Some(inner) = t.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        return py_type(inner);
    }
    if let Some(inner) = t.strip_prefix("Record<").and_then(|r| r.strip_suffix('>'))
        && let Some(parts) = split_top(inner, ',')
        && parts.len() == 2
    {
        return format!("dict[str, {}]", py_type(&parts[1]));
    }
    if let Some(inner) = t
        .strip_prefix("Map<")
        .or_else(|| t.strip_prefix("ReadonlyMap<"))
        .and_then(|r| r.strip_suffix('>'))
        && let Some(parts) = split_top(inner, ',')
        && parts.len() == 2
    {
        return format!("pyjs.JSMap[{}, {}]", py_type(&parts[0]), py_type(&parts[1]));
    }
    if t.starts_with("Set<") || t.starts_with("ReadonlySet<") {
        return "pyjs.JSSet".into();
    }
    if t.starts_with('"') || t.starts_with('\'') {
        return "str".into();
    }
    match t {
        "bigint" => "pyjs.BigInt".into(),
        "Uint8Array" => "bytearray".into(),
        "Buffer" => "pyjs.Buffer".into(),
        "Date" => "pyjs.JSDate".into(),
        "RegExp" => "pyjs.RegExp".into(),
        _ if typed_kind(t) => "pyjs.TypedArray".into(),
        "string" => "str".into(),
        "number" | "float" => "float".into(),
        "int" | "integer" => "int".into(),
        "boolean" | "bool" => "bool".into(),
        "true" | "false" => "bool".into(),
        "null" | "void" => "None".into(),
        "undefined" => "pyjs.Undefined".into(),
        _ if t.parse::<f64>().is_ok() => "float".into(),
        _ if t.starts_with('{') => "dict[str, Any]".into(),
        _ => "Any".into(),
    }
}

/// `s` split at `sep` outside brackets and quotes; `None` when there is no such separator.
fn split_top(s: &str, sep: char) -> Option<Vec<String>> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut parts = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
                cur.push(c);
                continue;
            }
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                cur.push(c);
                continue;
            }
            None => {}
        }
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            _ => {}
        }
        if c == sep && depth == 0 {
            parts.push(std::mem::take(&mut cur).trim().to_string());
        } else {
            cur.push(c);
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(cur.trim().to_string());
    parts.retain(|p| !p.is_empty());
    Some(parts)
}

fn param_hint(p: &Param) -> String {
    let hint = py_type(&p.ts_type);
    if p.optional && hint != "Any" && !hint.contains("pyjs.Undefined") {
        format!("{hint} | pyjs.Undefined = pyjs.UNDEFINED")
    } else if p.optional {
        format!("{hint} = pyjs.UNDEFINED")
    } else {
        hint
    }
}

/// `<pkg>/port.py`: one typed stub per export, to fill in.
pub fn port_py(m: &Manifest) -> String {
    let mut out = if m.language == Lang::Python {
        "\"\"\"Implement the pure Python functions here, without importing the original.\n\nPreserve exact scalar and list types and the original exception class and arguments.\n\"\"\"\n\nfrom __future__ import annotations\n\nfrom typing import Any\n\n".to_owned()
    } else if m.language == Lang::Swift {
        format!(
            "\"\"\"The Python port of {}.\n\nSwift binds max before replay. Int? uses None for nil.\n\
             Return a signed 64-bit int, or raise ScoreError with the original case and payload.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::C {
        format!(
            "\"\"\"The Python port of {}.\n\nUse exact integers in the declared int32_t or uint32_t range.\n\
             Compute any unsigned wraparound here. None and bool are not C integers.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Csharp {
        format!(
            "\"\"\"The Python port of `{}`.\n\nC# binds defaults first. Use None for nullable inputs only.\n\
             Return signed 32-bit integers. Raise OverflowError for checked overflow.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Kotlin {
        format!(
            "\"\"\"The Python port of `{}`.\n\nA Kotlin Int? is a signed 32-bit int or None, never omitted.\n\
             Preserve signed wraparound; bool and float results are not integers.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Java {
        format!(
            "\"\"\"The Python port of `{}`.\n\nA Java String contains UTF-16 units, not code points.\n\
             Return a signed 32-bit int. Raise the exact exception defined here for Java errors.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Go {
        format!(
            "\"\"\"The Python port of `{}`.\n\nReturn exact signed int64 values, using a tuple for multiple slots.\n\
             A trailing error is None or a declared sentinel name. Preserve the other slots.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Powershell {
        format!(
            "\"\"\"The Python port of `{}`.\n\nPowerShell binds switches and defaults before each call.\n\
             Return a list of success items: [] is silence, [None] emits a null,\n\
             and [[1, 2]] emits one array. Raise ValueError for InvalidOperationException.\n\"\"\"\n\n\
             from __future__ import annotations\n\nfrom typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Php {
        format!(
            "\"\"\"The Python port of `{}`.\n\nPHP supplies defaults and binds named arguments before each call.\n\
             Use None for null and raise ValueError for InvalidArgumentException.\n\"\"\"\n\nfrom __future__ import annotations\n\n\
             from typing import Any\n\n",
            m.unit
        )
    } else if m.language == Lang::Ruby {
        format!(
            "\"\"\"The Python port of `{}`.\n\nRuby supplies defaults and binds keyword arguments before each call.\n\
             Use None for nil and raise ValueError for ArgumentError.\n\"\"\"\n\nfrom __future__ import annotations\n\n\
             from typing import Any\n\n",
            m.unit
        )
    } else {
        format!(
            "\"\"\"The Python port of `{unit}`.\n\nFill in each function so it does what the original does. \
         `pyjs` has JS semantics where\nPython differs (string length in UTF-16 units, `undefined`, \
         JS error classes): raise\n`pyjs.TypeError(...)` where the original throws a `TypeError`.\n\
         Never edit `bridge/worker.py`, `index.cjs` or `_pyjs/`.\n\"\"\"\n\nfrom __future__ import annotations\n\n\
         from typing import Any\n\nfrom . import _pyjs as pyjs\n\n",
            unit = m.unit,
        )
    };
    let mut names = exported_names(m);
    names.sort_by_key(|n| isort_key(n));
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    out.push_str(&formatted("__all__ = [", &quoted, "]"));
    // Silences "unused import" for ports that never name these.
    out.push_str(if stdio(m.language) {
        "_ = Any\n"
    } else {
        "_ = (Any, pyjs)\n"
    });
    if m.language == Lang::Java {
        out.push_str("\n\nclass IllegalArgumentException(Exception):\n    pass\n");
    }
    if m.language == Lang::Swift {
        out.push_str("\n\nclass ScoreError(Exception):\n    \"\"\"Use ScoreError('missing') or ScoreError('tooHigh', n).\"\"\"\n");
    }
    for f in &m.exports {
        out.push_str(&stub(f, m.language));
    }
    for c in &m.classes {
        out.push_str(&class_stub(c));
    }
    out
}

/// The Python names a port exports: its functions, then its classes as they are named in JS.
fn exported_names(m: &Manifest) -> Vec<String> {
    m.exports
        .iter()
        .map(|f| py_name(&f.name))
        .chain(m.classes.iter().map(|c| c.name.clone()))
        .chain((m.language == Lang::Swift).then(|| "ScoreError".to_string()))
        .chain((m.language == Lang::Java).then(|| "IllegalArgumentException".to_string()))
        .collect()
}

fn class_stub(c: &crate::ts::exports::ExportedClass) -> String {
    let params: Vec<String> = c
        .constructor
        .iter()
        .map(|p| format!(", {}: {}", py_name(&p.name), param_hint(p)))
        .collect();
    let mut out = format!(
        "\n\nclass {name}:\n    \"\"\"`{name}` in {}:{}. Keep its state in attributes; each JS method is a\n    \
         method here, in snake_case.\"\"\"\n\n    def __init__(self{}) -> None:\n        \
         raise NotImplementedError(\"{name} is not ported yet\")\n",
        c.file,
        c.line,
        params.concat(),
        name = c.name,
    );
    for f in &c.methods {
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| format!(", {}: {}", py_name(&p.name), param_hint(p)))
            .collect();
        let _ = write!(
            out,
            "\n    def {}(self{}) -> {}:\n        raise NotImplementedError(\"{}.{} is not ported yet\")\n",
            py_name(&f.name),
            params.concat(),
            py_type(&f.returns),
            c.name,
            f.name
        );
    }
    out
}

fn resolved_type(f: &ExportedFn) -> &str {
    let ts = f.returns.trim();
    ts.strip_prefix("Promise<")
        .and_then(|r| r.strip_suffix('>'))
        .unwrap_or(ts)
        .trim()
}

fn async_json(m: &Manifest) -> String {
    let names: Vec<_> = m
        .exports
        .iter()
        .filter(|f| crate::codegen::is_async(f))
        .map(|f| &f.name)
        .collect();
    serde_json::to_string(&names).unwrap_or_else(|_| "[]".into())
}

// The shared dialect uses undefined for Ruby nil, PHP null and C# or Kotlin nullable
// values. A bound argument reaches the Python implementation as a value or None.
fn bound_hint(t: &str) -> String {
    py_type(&t.replace("undefined", "null"))
}

fn stub(f: &ExportedFn, language: Lang) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            let hint = if language == Lang::Python {
                python::hint(p.native_type.as_deref())
            } else if language == Lang::Swift && p.native_type.as_deref() == Some("Int") {
                // The only supported labeled parameter is max: Int = 100.
                "int = 100".into()
            } else if language == Lang::Go {
                "int".into()
            } else if stdio(language) {
                bound_hint(&p.ts_type)
            } else {
                param_hint(p)
            };
            format!("{}: {hint}", py_name(&p.name))
        })
        .collect();
    let mut out = String::new();
    let _ = write!(
        out,
        "\n\n{}def {}({}) -> {}:\n    \"\"\"`{}` in {}:{}.\"\"\"\n    raise NotImplementedError(\"{} is not ported yet\")\n",
        if crate::codegen::is_async(f) {
            "async "
        } else {
            ""
        },
        py_name(&f.name),
        params.join(", "),
        if language == Lang::Python {
            python::hint(f.native_return.as_deref())
        } else if language == Lang::Go {
            crate::codegen_go::py_return(f)
        } else if language == Lang::Powershell {
            "list[object]".into()
        } else if stdio(language) {
            bound_hint(&f.returns)
        } else {
            py_type(resolved_type(f))
        },
        f.name,
        f.file,
        f.line,
        f.name
    );
    out
}

fn functions_json(m: &Manifest) -> String {
    let map: serde_json::Map<String, serde_json::Value> = m
        .exports
        .iter()
        .map(|f| (f.name.clone(), serde_json::Value::String(py_name(&f.name))))
        .collect();
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".into())
}

fn classes_json(m: &Manifest) -> String {
    let map: serde_json::Map<String, serde_json::Value> = m
        .classes
        .iter()
        .map(|c| {
            let methods: serde_json::Map<String, serde_json::Value> = c
                .methods
                .iter()
                .map(|f| (f.name.clone(), serde_json::Value::String(py_name(&f.name))))
                .collect();
            (c.name.clone(), serde_json::json!([c.name, methods]))
        })
        .collect();
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".into())
}

/// `bridge/worker.py`, generated from the manifest.
pub fn worker_py(m: &Manifest) -> String {
    match m.language {
        Lang::Python => python::worker(m),
        Lang::Ruby => crate::codegen_ruby::py_worker(m),
        Lang::Php => crate::codegen_php::py_worker(m),
        Lang::Powershell => crate::codegen_powershell::py_worker(m),
        Lang::Go => crate::codegen_go::py_worker(m),
        Lang::Java => crate::codegen_java::py_worker(m),
        Lang::Swift => crate::codegen_swift::py_worker(m),
        Lang::Kotlin => crate::codegen_kotlin::py_worker(m),
        Lang::C => crate::codegen_c::py_worker(m),
        Lang::Csharp => crate::codegen_csharp::py_worker(m),
        _ => render_worker(m, WORKER_PY, PROTOCOL),
    }
}

/// The loader is part of the generated, pinned runtime and the port's replay fingerprint.
pub(crate) fn loader_path(m: &Manifest) -> String {
    match m.language {
        Lang::Python => python::DRIVER.into(),
        Lang::Ruby => crate::harness_ruby::wrapper_path(m),
        Lang::Php => crate::codegen_php::wrapper_path(m),
        Lang::Powershell => crate::codegen_powershell::wrapper_path(m),
        Lang::Go => GO_LOADER.into(),
        Lang::Java => crate::codegen_java::wrapper_path(m),
        Lang::Swift => crate::codegen_swift::wrapper_path(m),
        Lang::Kotlin => crate::codegen_kotlin::wrapper_path(m),
        Lang::C => crate::codegen_c::PY_WRAPPER.into(),
        Lang::Csharp => crate::codegen_csharp::PY_WRAPPER.into(),
        _ => "index.cjs".into(),
    }
}

fn loader(m: &Manifest) -> (String, String) {
    let text = match m.language {
        Lang::Python => python::driver(m),
        Lang::Ruby => crate::codegen_ruby::py_wrapper(m),
        Lang::Php => crate::codegen_php::py_wrapper(m),
        Lang::Powershell => crate::codegen_powershell::py_wrapper(m),
        Lang::Go => crate::codegen_go::py_wrapper(m),
        Lang::Java => crate::codegen_java::py_wrapper(m),
        Lang::Swift => crate::codegen_swift::py_wrapper(m),
        Lang::Kotlin => crate::codegen_kotlin::py_wrapper(m),
        Lang::C => crate::codegen_c::py_wrapper(m),
        Lang::Csharp => crate::codegen_csharp::py_wrapper(m),
        _ => index_cjs(m),
    };
    (loader_path(m), text)
}

fn render_worker(m: &Manifest, template: &str, protocol: u32) -> String {
    // A JSON object is a valid Python dict literal for string keys and values.
    let worker = template
        .replace("__PACKAGE__", &package(m))
        .replace("__FUNCTIONS__", &functions_json(m))
        .replace("__CLASSES__", &classes_json(m));
    let worker = if protocol >= 3 {
        worker.replace("__ASYNC__", &async_json(m))
    } else {
        worker
    };
    worker.replace("__VOID__", &void_json(m, protocol))
}

/// Functions and methods declared `void` (or `undefined`): a Python `None` from them is JS
/// `undefined`, not `null`.
fn void_json(m: &Manifest, protocol: u32) -> String {
    let void = |f: &ExportedFn| {
        let ty = if protocol >= 3 {
            resolved_type(f)
        } else {
            f.returns.trim()
        };
        matches!(ty, "void" | "undefined")
    };
    let names: Vec<String> = m
        .exports
        .iter()
        .filter(|f| void(f))
        .map(|f| f.name.clone())
        .chain(m.classes.iter().flat_map(|c| {
            c.methods
                .iter()
                .filter(|f| void(f))
                .map(move |f| format!("{}.{}", c.name, f.name))
        }))
        .collect();
    serde_json::to_string(&names).unwrap_or_else(|_| "[]".into())
}

/// `index.cjs`, generated from the manifest.
pub fn index_cjs(m: &Manifest) -> String {
    render_index(m, INDEX_CJS, crate::codegen::CODEC_CJS)
}

fn render_index(m: &Manifest, template: &str, codec: &str) -> String {
    let functions: serde_json::Map<String, serde_json::Value> = m
        .exports
        .iter()
        .map(|f| (f.name.clone(), serde_json::json!(changed(f))))
        .collect();
    let classes: serde_json::Map<String, serde_json::Value> = m
        .classes
        .iter()
        .map(|c| {
            let methods: serde_json::Map<String, serde_json::Value> = c
                .methods
                .iter()
                .map(|f| (f.name.clone(), serde_json::json!(changed(f))))
                .collect();
            (c.name.clone(), serde_json::Value::Object(methods))
        })
        .collect();
    template
        .replace("__ASYNC__", &async_json(m))
        .replace("__CODEC__", codec)
        .replace(
            "__PACKAGE_JSON__",
            &serde_json::to_string(&package(m)).unwrap_or_else(|_| "\"\"".into()),
        )
        .replace(
            "__FUNCTIONS__",
            &serde_json::to_string(&functions).unwrap_or_else(|_| "{}".into()),
        )
        .replace(
            "__CLASSES__",
            &serde_json::to_string(&classes).unwrap_or_else(|_| "{}".into()),
        )
}

fn pyproject(m: &Manifest) -> String {
    format!(
        "[project]\nname = \"{}\"\nversion = \"0.1.0\"\ndescription = \"Python port of {}\"\nrequires-python = \">=3.10\"\ndependencies = []\n\n\
         [tool.ruff]\nextend-exclude = [\"{}/_pyjs\", \"bridge\"]\n",
        m.crate_name,
        m.unit.replace('"', "'"),
        package(m)
    )
}

fn tests_py(m: &Manifest) -> String {
    format!(
        "\"\"\"Your own tests for the port; `pytest` runs them.\"\"\"\n\nimport {pkg}\n\n\ndef test_imports() -> None:\n    assert {pkg}.port is not None\n",
        pkg = package(m)
    )
}

fn readme(m: &Manifest) -> String {
    if stdio(m.language) {
        return format!(
            "# {}\n\nPython port of `{}`. Implement `{}/port.py`. Run `python-anything record .` once, \
             then `python-anything build .`, `python-anything diff .` and `python-anything gate .`.\n\n\
             `{}` sends calls to `bridge/worker.py` over stdio. Both are generated: use `refresh`, \
             then rebuild and replay. No native extension or Node is needed.\n",
            m.crate_name,
            m.unit,
            package(m),
            loader_path(m)
        );
    }
    format!(
        "# {name}\n\nPython port of `{unit}`, checked against the original by recording it and \
         diffing.\n\n1. Fill in `{pkg}/port.py`.\n2. `python-anything record .` once, then `python-anything \
         build .` and `python-anything diff .` after each change.\n\n`index.cjs` keeps the original \
         API in JS and runs the port in a Python worker (`bridge/worker.py`). Both are generated: \
         `refresh` rewrites them.\n",
        name = m.crate_name,
        unit = m.unit,
        pkg = package(m)
    )
}

/// Every file of a new port, path and text.
pub fn files(m: &Manifest, on_disk: &Manifest) -> Result<Vec<(String, String)>> {
    let pkg = package(m);
    let mut files = vec![
        (format!("{pkg}/__init__.py"), init_py(m)),
        (format!("{pkg}/port.py"), port_py(m)),
    ];
    files.extend(generated(m));
    files.extend([
        ("pyproject.toml".into(), pyproject(m)),
        ("tests/test_port.py".into(), tests_py(m)),
        (
            ".gitignore".into(),
            "__pycache__/\n.python-anything/\n.venv/\n".into(),
        ),
        ("README.md".into(), readme(m)),
        (crate::bridge::MANIFEST.into(), {
            let mut on_disk = on_disk.clone();
            on_disk.py_runtime = Some(runtime(m));
            serde_json::to_string_pretty(&on_disk)? + "\n"
        }),
    ]);
    Ok(files)
}

fn init_py(m: &Manifest) -> String {
    let mut names = exported_names(m);
    names.sort_by_key(|n| isort_key(n));
    let mut all = names.clone();
    all.push("port".into());
    all.sort_by_key(|n| isort_key(n));
    let quoted: Vec<String> = all.iter().map(|n| format!("\"{n}\"")).collect();
    format!(
        "\"\"\"Python port of `{}`.\"\"\"\n\nfrom . import port\n{}\n{}",
        m.unit,
        formatted("from .port import (", &names, ")"),
        formatted("__all__ = [", &quoted, "]"),
    )
}

/// `open items close` as ruff format writes it: on one line when it fits in 88 columns, else one
/// item a line with a trailing comma. An import that fits loses its parentheses.
fn formatted(open: &str, items: &[String], close: &str) -> String {
    let line = format!("{open}{}{close}", items.join(", "));
    if line.chars().count() <= 88 {
        return if open.ends_with("import (") {
            format!("{}{}\n", open.trim_end_matches('('), items.join(", "))
        } else {
            format!("{line}\n")
        };
    }
    let mut out = format!("{open}\n");
    for item in items {
        out.push_str(&format!("    {item},\n"));
    }
    out.push_str(close);
    out.push('\n');
    out
}

/// The order ruff's isort and `__all__` sorting want: CONSTANTS, then Classes, then the rest.
fn isort_key(name: &str) -> (u8, String) {
    let group = if name.len() > 1 && name.chars().all(|c| !c.is_lowercase()) {
        0
    } else if name.starts_with(char::is_uppercase) {
        1
    } else {
        2
    };
    (group, name.to_lowercase())
}

/// The files that `refresh` regenerates (never the port or the tests): the worker, the loader
/// and the pinned `pyjs`.
pub fn generated(m: &Manifest) -> Vec<(String, String)> {
    let pkg = package(m);
    let mut files = vec![
        (WORKER.into(), worker_py(m)),
        loader(m),
        (format!("{pkg}/_pyjs/__init__.py"), PYJS_INIT.to_string()),
        (format!("{pkg}/_pyjs/VERSION"), format!("{PYJS_VERSION}\n")),
    ];
    if m.language == Lang::Java {
        files.push((
            JVM_TRANSPORT.into(),
            include_str!("py_worker/java_transport.java").to_string(),
        ));
    } else if m.language == Lang::Kotlin {
        files.push((
            crate::codegen_kotlin::TRANSPORT.into(),
            crate::codegen_kotlin::py_transport(),
        ));
    }
    files
}

/// `refresh` on a py-worker port: rewrites [`generated`] from the manifest. The port, its tests
/// and `pyproject.toml` stay as they are.
pub fn refresh(crate_dir: &Path, m: &Manifest) -> Result<crate::bridge::Refreshed> {
    if python::active(m) {
        python::check(m)?;
    }
    let files = generated(m);
    for (path, text) in &files {
        let path = crate_dir.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    }
    let before = m.py_runtime.as_ref();
    let mut m = m.clone();
    m.py_runtime = Some(runtime(&m));
    m.save(crate_dir)?;
    let mut notes = Vec::new();
    if before != m.py_runtime.as_ref() {
        let was = before.map_or_else(
            || "no recorded version".to_string(),
            |b| format!("pyjs {} and protocol {}", b.pyjs, b.protocol),
        );
        let current = protocol(&m);
        notes.push(format!(
            "the port now runs pyjs {PYJS_VERSION} and protocol {current} (was {was}): \
             run `python-anything diff` again before you trust it"
        ));
    }
    Ok(crate::bridge::Refreshed {
        functions: m
            .exports
            .iter()
            .map(|f| f.name.clone())
            .chain(m.classes.iter().map(|c| c.name.clone()))
            .collect(),
        files: files.into_iter().map(|(p, _)| p).collect(),
        not_exports: Vec::new(),
        allocator: None,
        notes,
    })
}

/// `bridge --kind py-worker`.
pub fn bridge(
    manifest: &Manifest,
    on_disk: &Manifest,
    dir: &Path,
    kept: &[JsOnly],
) -> Result<Outcome> {
    if manifest.language != Lang::Ts && !stdio(manifest.language) {
        bail!(
            "--kind py-worker is for TS/JS, Ruby, PHP, PowerShell, Go, Java, Kotlin, C#, C or Swift units; {} is {}",
            manifest.unit,
            manifest.language.name()
        );
    }
    if let Some(why) = unsupported(manifest) {
        bail!("{why}. Bridge the other exports on their own, or wait for a later milestone.");
    }
    if manifest.language == Lang::Ts {
        check_regexps(manifest)?;
    }
    for (path, text) in files(manifest, on_disk)? {
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&target, text).with_context(|| format!("writing {}", target.display()))?;
    }
    let pkg = package(manifest);
    let mut notes = vec![format!(
        "Port each function in {pkg}/port.py, then: python-anything record {0} && python-anything build {0} && python-anything diff {0}",
        crate::app::cli_path(dir)
    )];
    for j in kept {
        if stdio(manifest.language) {
            notes.push(format!(
                "`{}` stays in {}: {}. It is not exported by this worker.",
                j.name,
                manifest.language.name(),
                j.reason
            ));
            continue;
        }
        notes.push(format!(
            "`{}` stays in {}: {}. The shadow module re-exports the original.",
            j.name,
            manifest.language.name(),
            j.reason
        ));
    }
    Ok(Outcome {
        crate_dir: dir.to_path_buf(),
        kind: manifest.kind,
        language: manifest.language,
        files: files(manifest, on_disk)?
            .into_iter()
            .map(|(p, _)| p)
            .collect(),
        exports: manifest.exports.iter().map(|f| f.name.clone()).collect(),
        kept: kept.to_vec(),
        notes,
    })
}

/// A copy of what the worker may import, as `index.cjs` makes it: the package (without hidden
/// folders and `__pycache__`) and `bridge/worker.py`, in a new temporary folder.
pub fn stage(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    if python::active(manifest) {
        python::check(manifest)?;
    }
    fn copy_tree(from: &Path, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
            let e = e?;
            let name = e.file_name();
            let text = name.to_string_lossy();
            if text.starts_with('.') || text == "__pycache__" {
                continue;
            }
            let kind = e.file_type()?;
            if kind.is_dir() {
                copy_tree(&e.path(), &to.join(&name))?;
            } else if kind.is_file() {
                std::fs::copy(e.path(), to.join(&name))?;
            }
        }
        Ok(())
    }
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let staged = std::env::temp_dir().join(format!(
        "py-port-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&staged);
    let pkg = package(manifest);
    copy_tree(&dir.join(&pkg), &staged.join(&pkg))?;
    let worker = staged.join(WORKER);
    std::fs::create_dir_all(worker.parent().unwrap_or(&staged))?;
    std::fs::copy(dir.join(WORKER), &worker)
        .with_context(|| format!("copying {}", dir.join(WORKER).display()))?;
    if stdio(manifest.language) {
        for path in loader_paths(manifest) {
            let target = staged.join(&path);
            std::fs::create_dir_all(target.parent().unwrap_or(&staged))?;
            std::fs::copy(dir.join(&path), target).with_context(|| format!("staging {path}"))?;
        }
    }
    // Pinned adapters must validate every generated file against this release,
    // not just a digest supplied by the port's manifest.
    if matches!(
        manifest.language,
        Lang::Python | Lang::Java | Lang::Kotlin | Lang::Csharp | Lang::C | Lang::Swift
    ) {
        let expected = runtime(manifest);
        if manifest.py_runtime.as_ref() != Some(&expected)
            || !staged.join(&pkg).join("port.py").is_file()
            || !expected.digests.iter().all(|(path, hash)| {
                std::fs::read_to_string(staged.join(path))
                    .is_ok_and(|s| digest(s.replace("\r\n", "\n").as_bytes()) == *hash)
            })
        {
            let _ = std::fs::remove_dir_all(staged);
            bail!(
                "stale {} worker files; refresh the bridge",
                manifest.language.name()
            );
        }
    }
    Ok(staged)
}

/// `build` for a py-worker port: no compiler; the worker must start, import the port and answer.
pub fn build(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    ensure_built(dir, manifest)?;
    let python = crate::harness_py::python()?;
    let worker = dir.join(WORKER);
    // Run as the generated wrapper runs it: from an isolated copy with `python -I -S` and under
    // a deadline, so a port whose import never ends fails `build` instead of hanging it.
    let staged = stage(dir, manifest)?;
    let output = crate::process::output(
        Command::new(&python)
            .args(["-I", "-S"])
            .arg(staged.join(WORKER))
            .arg("--ping")
            .current_dir(&staged),
        crate::process::QUICK,
    );
    let _ = std::fs::remove_dir_all(&staged);
    let output =
        output.with_context(|| format!("starting the Python worker in {}", dir.display()))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let reply: serde_json::Value = serde_json::from_str(text.lines().next().unwrap_or(""))
        .with_context(|| {
            format!(
                "the Python worker gave no answer ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )
        })?;
    // A P5 ping is a single, correlated response from a cleanly exited worker.
    // Historical JS workers retain their original ping format.
    let strict_ping = stdio(manifest.language)
        || manifest
            .py_runtime
            .as_ref()
            .is_some_and(|p| p.protocol >= 5);
    if (strict_ping
        && (!output.status.success()
            || text.lines().count() != 1
            || reply.get("id") != Some(&serde_json::json!(0))))
        || reply.get("ok").and_then(serde_json::Value::as_str) != Some("pong")
        || reply.get("error").is_some()
        || reply.get("failure").is_some()
        || reply.get("panic").is_some()
    {
        let why = reply
            .get("error")
            .or_else(|| reply.get("panic")) // older workers
            .and_then(serde_json::Value::as_str)
            .unwrap_or("an unexpected reply");
        bail!(
            "the Python worker in {} does not start: {why}",
            dir.display()
        );
    }
    Ok(worker)
}

/// A py-worker port runs from source: it only needs its generated files.
pub fn ensure_built(dir: &Path, manifest: &Manifest) -> Result<()> {
    for path in
        loader_paths(manifest).chain([WORKER.to_string(), format!("{}/port.py", package(manifest))])
    {
        if !dir.join(&path).exists() {
            bail!(
                "{} has no {path} (run `python-anything refresh {}` to regenerate it)",
                dir.display(),
                crate::app::cli_path(dir)
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruby_worker_binds_literal_defaults_and_maps_nil_to_none() {
        for default in [
            "nil",
            "-3.25",
            "true",
            r#""hello""#,
            "[2, false]",
            r#"{"k" => 3}"#,
        ] {
            assert!(ruby_literal(default), "{default}");
        }
        for default in [
            "build()",
            "DEFAULT",
            r##""#{n}""##,
            ":symbol",
            "[f()]",
            "3; f()",
        ] {
            assert!(!ruby_literal(default), "{default}");
        }
        assert_eq!(bound_hint("int | undefined"), "int | None");
        assert_eq!(bound_hint("Array<string | undefined>"), "list[str | None]");
    }

    #[test]
    fn maps_ts_types_to_python_hints() {
        assert_eq!(py_type("string"), "str");
        assert_eq!(py_type("number[]"), "list[float]");
        assert_eq!(py_type("Array<string | null>"), "list[str | None]");
        assert_eq!(py_type("string | undefined"), "str | pyjs.Undefined");
        assert_eq!(py_type("Record<string, number>"), "dict[str, float]");
        assert_eq!(py_type("'a' | 'b'"), "str");
        assert_eq!(py_type("Foo"), "Any");
        assert_eq!(py_type("bigint"), "pyjs.BigInt");
        assert_eq!(py_type("Map<string, number>"), "pyjs.JSMap[str, float]");
        assert_eq!(py_type("Set<number>"), "pyjs.JSSet");
        assert_eq!(py_type("Uint8Array"), "bytearray");
    }

    #[test]
    fn python_names_are_snake_case_and_avoid_keywords() {
        assert_eq!(py_name("toUpperCase"), "to_upper_case");
        assert_eq!(py_name("from"), "from_");
    }

    #[test]
    fn default_names_end_in_py() {
        assert_eq!(default_name("src/text.ts"), "text-py");
        assert_eq!(default_name("lib/"), "lib-py");
    }
}
