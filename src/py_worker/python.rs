//! The explicit Python-to-Python path. Native PyO3 keeps its own recorder and codec.
//! Signatures here describe the actual Python values the worker can transport;
//! the looser type dialect used for analysis is not a runtime conversion rule.
use crate::bridge::{Kind, Manifest};
use crate::harness::{self, CASES, DiffOutcome, Rng, Scratch, WORK_DIR};
use crate::lang::{Lang, syntax};
use crate::ts::exports::{ExportedFn, Param};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

pub(crate) const DRIVER: &str = "bridge/python_driver.py";

pub(crate) fn active(m: &Manifest) -> bool {
    m.language == Lang::Python && m.kind == Kind::PyWorker
}

fn scalar(ty: &str) -> bool {
    matches!(ty, "int" | "float" | "bool" | "str")
}

fn element(ty: &str) -> Option<&str> {
    ty.strip_prefix("list[")?
        .strip_suffix(']')
        .filter(|t| scalar(t))
}

fn supported(ty: &str) -> bool {
    ty == "None" || scalar(ty.strip_suffix('?').unwrap_or(ty)) || element(ty).is_some()
}

fn declared(text: &str) -> Result<String> {
    let spelling: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let kind = if let Some(inner) = spelling
        .strip_suffix("|None")
        .or_else(|| spelling.strip_prefix("None|"))
    {
        ensure!(
            scalar(inner),
            "unsupported Python worker annotation: {text}"
        );
        format!("{inner}?")
    } else {
        ensure!(
            !spelling.contains('?') && supported(&spelling),
            "unsupported Python worker annotation: {text}"
        );
        spelling
    };
    Ok(kind)
}

pub(super) fn hint(kind: Option<&str>) -> String {
    let ty = kind.unwrap_or("Any");
    ty.strip_suffix('?')
        .map_or_else(|| ty.to_owned(), |t| format!("{t} | None"))
}

/// Preserve only declarations actually written in this module. Inference such
/// as an unannotated numeric argument must not silently narrow the source API.
pub(crate) fn prepare(source: &str, functions: &mut [ExportedFn]) -> Result<()> {
    let tree = crate::lang::python::parse(source).context("cannot parse Python source")?;
    let root = tree.root_node();
    ensure!(!root.has_error(), "invalid Python worker source");
    let declarations = syntax::named_children(root);
    for f in functions {
        let node = declarations
            .iter()
            .find(|n| {
                n.kind() == "function_definition"
                    && syntax::line(**n) == f.line
                    && n.child_by_field_name("name")
                        .is_some_and(|id| syntax::text(id, source) == f.name)
            })
            .with_context(|| {
                format!(
                    "Python worker needs an undecorated, module-level function: {}",
                    f.name
                )
            })?;
        ensure!(
            node.child_by_field_name("type_parameters").is_none(),
            "Python worker does not support generic functions"
        );
        let params = node
            .child_by_field_name("parameters")
            .context("missing Python parameters")?;
        let args: Vec<_> = syntax::named_children(params)
            .into_iter()
            .filter(|p| !matches!(p.kind(), "comment" | "positional_separator"))
            .collect();
        ensure!(
            args.len() == f.params.len() && args.iter().all(|n| n.kind() == "typed_parameter"),
            "Python worker needs required, annotated positional arguments: {}",
            f.name
        );
        for (arg, p) in args.iter().zip(&mut f.params) {
            let ty = arg
                .child_by_field_name("type")
                .context("annotate every Python worker parameter")?;
            p.native_type = Some(declared(syntax::text(ty, source))?);
        }
        let ret = node.child_by_field_name("return_type").with_context(|| {
            format!(
                "annotate the return type of Python worker function {}",
                f.name
            )
        })?;
        f.native_return = Some(declared(syntax::text(ret, source))?);
        check_function(f)?;
    }
    Ok(())
}

fn check_function(f: &ExportedFn) -> Result<()> {
    let mut names = BTreeSet::new();
    ensure!(
        !f.is_async
            && !f.is_generator
            && !f.prints
            && f.mutates.is_empty()
            && f.blocker.is_none()
            && f.type_params.is_empty()
            && f.native_return.as_deref().is_some_and(supported)
            && f.params.iter().all(|p| !p.rest
                && !p.optional
                && !p.keyword_only
                && p.default.is_none()
                && names.insert(super::py_name(&p.name))
                && p.native_type.as_deref().is_some_and(supported)),
        "unsupported Python worker function {}: use pure synchronous functions with typed positional arguments and a declared return type",
        f.name
    );
    Ok(())
}

pub(crate) fn check(m: &Manifest) -> Result<()> {
    let file = m
        .exports
        .first()
        .context("no Python worker functions")?
        .file
        .as_str();
    ensure!(
        active(m)
            && m.classes.is_empty()
            && m.batches.is_empty()
            && file.ends_with(".py")
            && Path::new(file)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "the Python worker needs functions from a single Python module"
    );
    let mut names = BTreeSet::new();
    for f in &m.exports {
        let binding = super::py_name(&f.name);
        ensure!(
            f.file == file && binding != "port" && names.insert(binding),
            "the Python worker needs one module and distinct bindings"
        );
        check_function(f)?;
    }
    ensure!(
        m.messages && !m.no_messages && m.float_tolerance.is_none() && !m.ignore_key_order,
        "Python source workers always compare exact types, values, exception classes, arguments and messages"
    );
    Ok(())
}

fn signatures(m: &Manifest) -> String {
    let map: BTreeMap<_, _> = m
        .exports
        .iter()
        .map(|f| {
            let args: Vec<_> = f
                .params
                .iter()
                .map(|p| p.native_type.as_deref().unwrap_or(""))
                .collect();
            (
                &f.name,
                json!([
                    super::py_name(&f.name),
                    args,
                    f.native_return.as_deref().unwrap_or("")
                ]),
            )
        })
        .collect();
    serde_json::to_string(&map).expect("Python signatures are strings")
}

pub(super) fn worker(m: &Manifest) -> String {
    // The two processes share a strict predicate for supported observations,
    // never a module loader, caller, candidate or collection of answers.
    let (_, body) = include_str!("python_driver.py")
        .split_once("# BEGIN OBSERVATION")
        .expect("observation start");
    let (observation, _) = body
        .split_once("# END OBSERVATION")
        .expect("observation end");
    include_str!("python_worker.py")
        .replace("__OBSERVATION__", observation.trim())
        .replace("__PACKAGE__", &super::package(m))
        .replace("__FUNCTIONS__", &signatures(m))
}

pub(super) fn driver(m: &Manifest) -> String {
    include_str!("python_driver.py").replace("__FUNCTIONS__", &signatures(m))
}

fn accepts(v: &Value, kind: &str) -> bool {
    if let Some(t) = kind.strip_suffix('?') {
        return v.is_null() || accepts(v, t);
    }
    if let Some(t) = element(kind) {
        return v
            .as_array()
            .is_some_and(|a| a.iter().all(|x| accepts(x, t)));
    }
    match kind {
        "bool" => v.is_boolean(),
        "int" => v.is_i64(),
        "float" => v.is_f64() && v.as_f64().is_some_and(f64::is_finite),
        "str" => v.is_string(),
        "None" => v.is_null(),
        _ => false,
    }
}

pub(crate) fn inputs(params: &[Param], args: &[Value]) -> bool {
    params.len() == args.len()
        && params
            .iter()
            .zip(args)
            .all(|(p, v)| p.native_type.as_deref().is_some_and(|t| accepts(v, t)))
}

fn call<'a>(m: &'a Manifest, row: &Value) -> Result<&'a ExportedFn> {
    let f = m
        .exports
        .iter()
        .find(|f| row["fn"].as_str() == Some(&f.name))
        .context("unknown Python worker function")?;
    ensure!(
        row.get("kwargs").is_none() && row["args"].as_array().is_some_and(|a| inputs(&f.params, a)),
        "{}: expected exact typed positional arguments for the Python worker",
        f.name
    );
    Ok(f)
}

pub(crate) fn observation(m: &Manifest, row: &Value) -> Result<()> {
    let f = call(m, row)?;
    let fields = row
        .as_object()
        .context("invalid Python worker observation")?;
    ensure!(
        row["python_source"].as_u64() == Some(1)
            && fields.keys().all(|k| matches!(
                k.as_str(),
                "fn" | "args"
                    | "from"
                    | "python_source"
                    | "ok"
                    | "error"
                    | "exception"
                    | "exception_args"
            )),
        "Python source worker needs a fresh recording"
    );
    if let Some(ok) = row.get("ok") {
        ensure!(
            row.get("error").is_none()
                && row.get("exception").is_none()
                && row.get("exception_args").is_none()
                && f.native_return.as_deref().is_some_and(|ty| accepts(ok, ty)),
            "invalid Python worker return observation"
        );
    } else {
        let name = row["exception"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("missing Python exception class")?;
        ensure!(
            row["error"]
                .as_str()
                .is_some_and(|s| s.starts_with(&format!("{name}: ")))
                && row["exception_args"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(|v| v.is_null()
                        || v.is_i64()
                        || v.is_f64()
                        || v.is_boolean()
                        || v.is_string())),
            "invalid Python worker exception observation"
        );
    }
    Ok(())
}

fn sample(kind: &str, rng: &mut Rng) -> Value {
    if let Some(t) = kind.strip_suffix('?') {
        return if rng.below(5) == 0 {
            Value::Null
        } else {
            sample(t, rng)
        };
    }
    if let Some(t) = element(kind) {
        return Value::Array((0..rng.below(7)).map(|_| sample(t, rng)).collect());
    }
    match kind {
        "int" => json!(rng.below(2001) as i64 - 1000),
        "float" => json!((rng.below(20001) as f64 - 10000.0) / 8.0),
        "str" => {
            let alphabet = [
                'a', 'Z', '0', '_', ' ', '\\', '\n', 'ư', 'ø', '🐍', '中', '\u{301}',
            ];
            let s: String = (0..rng.below(17))
                .map(|_| alphabet[rng.below(alphabet.len())])
                .collect();
            json!(s)
        }
        "bool" => json!(rng.below(2) == 1),
        _ => Value::Null,
    }
}

pub(crate) fn generate(params: &[Param], count: usize, salt: u64) -> Vec<Value> {
    let mut rng = Rng::new(0x50595f534f555243 ^ salt.rotate_left(1));
    (0..count)
        .map(|_| {
            Value::Array(
                params
                    .iter()
                    .map(|p| sample(p.native_type.as_deref().unwrap_or(""), &mut rng))
                    .collect(),
            )
        })
        .collect()
}

pub(crate) fn edges(params: &[Param], base: &[Value]) -> Vec<Vec<Value>> {
    if params.len() != base.len() {
        return vec![];
    }
    let mut extra = Vec::new();
    for (i, p) in params.iter().enumerate() {
        let kind = p.native_type.as_deref().unwrap_or("");
        let mut values = match kind.trim_end_matches('?') {
            "int" => vec![
                json!(0),
                json!(1),
                json!(-1),
                json!(9_007_199_254_740_993_i64),
            ],
            "float" => vec![json!(-0.0), json!(0.0), json!(1.5), json!(-1.5)],
            "str" => vec![json!(""), json!("a😀"), json!("e\u{301}"), json!("\0")],
            "bool" => vec![json!(true), json!(false)],
            t if element(t).is_some() => vec![json!([])],
            _ => vec![Value::Null],
        };
        if kind.ends_with('?') {
            values.push(Value::Null);
        }
        for v in values {
            let mut a = base.to_vec();
            a[i] = v;
            extra.push(a);
        }
    }
    extra
}

fn python() -> Result<Command> {
    let mut command = Command::new(crate::harness_py::python()?);
    command.args(["-I", "-S", "-B", "-Xutf8"]);
    Ok(command)
}

fn verify(path: &Path, m: &Manifest) -> Result<Vec<Value>> {
    let rows = fs::read_to_string(path)?
        .lines()
        .map(|line| {
            let row: Value = serde_json::from_str(line)?;
            observation(m, &row)?;
            Ok(row)
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!rows.is_empty(), "empty Python worker recording");
    Ok(rows)
}

pub(crate) fn record(
    dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    check(m)?;
    ensure!(!cases.is_empty(), "no Python worker cases");
    let source = m.root.join(&m.exports[0].file);
    let text = fs::read_to_string(&source)?;
    ensure!(
        crate::recording::strip_enable_blocks(text.clone()) == text,
        "disable the native Python bridge before recording the Python source worker"
    );
    let (mut functions, _) = crate::lang::python::exports(&m.exports[0].file, &text);
    prepare(&text, &mut functions)?;
    for f in &m.exports {
        ensure!(
            functions.iter().any(|current| current.name == f.name
                && current.params == f.params
                && current.native_return == f.native_return),
            "Python signature changed: bridge {} again",
            f.name
        );
    }
    let bound = cases
        .iter()
        .map(|row| {
            call(m, row)?;
            Ok(json!({"fn":row["fn"], "args":row["args"]}))
        })
        .collect::<Result<Vec<_>>>()?;
    // Never execute a driver from the candidate while collecting the oracle.
    let temp = Scratch(crate::app::temp_dir("python-source")?);
    let script = temp.path().join("record.py");
    fs::write(&script, driver(m))?;
    let work = dir.join(WORK_DIR);
    let pending = work.join("python-source-pending.jsonl");
    let interrupted = harness::record_cases(
        &bound,
        &work,
        &pending,
        "Python source",
        sandbox,
        |inputs, part| {
            let mut cmd = python()?;
            cmd.arg(&script)
                .arg("record")
                .arg(&source)
                .arg(inputs)
                .arg(part);
            crate::enable::original_only(&mut cmd, m);
            Ok(cmd)
        },
    )?;
    let records = verify(&pending, m)?;
    ensure!(
        interrupted.is_empty()
            && records.len() == bound.len()
            && records
                .iter()
                .zip(bound)
                .all(|(row, request)| row["fn"] == request["fn"] && row["args"] == request["args"]),
        "refusing an incomplete Python source recording"
    );
    let out = dir.join(CASES);
    fs::rename(&pending, &out)?;
    Ok(out)
}

pub(crate) fn diff(dir: &Path, m: &Manifest, cases: &Path) -> Result<DiffOutcome> {
    check(m)?;
    verify(cases, m)?;
    let stage = Scratch(super::stage(dir, m)?);
    let out = harness::fresh_result(dir, "diff")?;
    let mut cmd = python()?;
    cmd.arg(stage.path().join(DRIVER))
        .arg("diff")
        .arg(stage.path())
        .arg(cases)
        .arg(&out);
    harness::watched(&mut cmd, &dir.join(WORK_DIR), cases, "Python worker")?;
    harness::read_result(dir, &out, "Python worker")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_worker_validates_declarations_before_type_inference() {
        for source in [
            "def f(x):\n    return x + 1\n",
            "def f(x: int):\n    pass\n",
            "def f(x: list[str] | None) -> int:\n    return 0\n",
            "def f(x: int = 1) -> int:\n    return x\n",
            "def f(*, item: int) -> int:\n    return item\n",
            "def f(x: Sequence[int]) -> int:\n    return len(x)\n",
        ] {
            let (mut functions, _) = crate::lang::python::exports("a.py", source);
            assert!(!functions.is_empty());
            assert!(prepare(source, &mut functions).is_err(), "{source}");
        }
    }

    #[test]
    fn python_worker_probes_have_exact_types_and_required_arity() {
        let source = "def f(flag: bool, n: int, value: float, text: str | None, nums: list[int]) -> None:\n    pass\n";
        let (mut functions, _) = crate::lang::python::exports("a.py", source);
        prepare(source, &mut functions).unwrap();
        let p = &functions[0].params;
        let good = json!([true, 1, -0.0, null, [2]]);
        assert!(inputs(p, good.as_array().unwrap()));
        for args in [
            json!([1, 1, -0.0, null, [2]]),
            json!([true, true, -0.0, null, [2]]),
            json!([true, 1, 0, null, [2]]),
            json!([true, 1, -0.0, null, [true]]),
            json!([true, 1, -0.0, null]),
            json!([true, 1, -0.0, null, [2], 0]),
        ] {
            assert!(!inputs(p, args.as_array().unwrap()), "{args}");
        }
        for row in generate(p, 25, 7) {
            let args = row.as_array().unwrap();
            assert!(inputs(p, args));
            assert!(edges(p, args).iter().all(|v| inputs(p, v)));
        }
    }
}
