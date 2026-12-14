//! The C side of record, build, diff and bench: the original is compiled into a shared
//! library, and Python's ctypes calls it and the Rust library with the same signatures.

use crate::walk::Canonical;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::bridge::{Kind, Manifest};
use crate::harness::{BenchRow, CASES, DiffOutcome};
use crate::lang::c::{defines_main, scalar};

const WORK_DIR: &str = ".python-anything";

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let _scratch = crate::harness::scratch_cwd(cmd)?;
    let output = cmd
        .output()
        .map_err(|e| crate::process::spawn_error(cmd, what, e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(25).collect();
        bail!(
            "{what} failed ({}):\n{}",
            output.status,
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        );
    }
    Ok(())
}

pub(crate) fn compiler() -> &'static str {
    if Command::new("cc").arg("--version").output().is_ok() {
        "cc"
    } else {
        "gcc"
    }
}

// The Windows worker uses MinGW-w64, not MSVC or the native C ABI route.
pub(crate) fn worker_compiler() -> &'static str {
    if cfg!(windows) { "gcc" } else { compiler() }
}

const WORKER_ORIGINAL: &str = if cfg!(windows) {
    "original.dll"
} else {
    "original.so"
};

fn shared_library(worker: bool) -> Command {
    let mut cmd = Command::new(if worker {
        worker_compiler()
    } else {
        compiler()
    });
    cmd.arg("-shared");
    if worker && cfg!(windows) {
        // Export the declared functions and the adapter's one-shot binder.
        // The original and the generated wrapper remain separate, unedited C.
        cmd.args(["-static-libgcc", "-Wl,--export-all-symbols"]);
    } else {
        cmd.arg("-fPIC");
    }
    cmd
}

/// ctypes signatures: `{ name: { "args": [...], "ret": ... } }`. Pointer parameters are tagged:
/// `bytes`, `buffer`, `len:<index>:<ctype>` (the length of the buffer at that index, which cases
/// leave out), `out:<ctype>`, `outptr:<index>` (a `char **` into the parameter at that index);
/// a returned pointer into parameter `i` is `ptr:<i>`. A struct by value, as an argument or the
/// return, is `struct:<field>=<ctype>,...`.
fn signatures(manifest: &Manifest) -> Value {
    use crate::codegen_c::{CKind, c_struct, kind, pointee, returns_into};
    let ctype = |c: &str| scalar(c).map_or("c_int", |(_, _, _, ct)| ct).to_string();
    let structure = |ts: &str| {
        c_struct(ts).map(|s| {
            let fields: Vec<String> = s
                .fields
                .iter()
                .map(|(ty, name)| format!("{name}={}", ctype(ty)))
                .collect();
            format!("struct:{}", fields.join(","))
        })
    };
    let map: serde_json::Map<String, Value> = manifest
        .exports
        .iter()
        .map(|f| {
            let args: Vec<String> = f
                .params
                .iter()
                .map(|p| {
                    let native = p.native_type.as_deref().unwrap_or("int");
                    match kind(p) {
                        CKind::Str => "c_char_p".into(),
                        CKind::Bytes => "bytes".into(),
                        CKind::Buffer => "buffer".into(),
                        CKind::Len(i) => format!("len:{i}:{}", ctype(native)),
                        CKind::Out => format!("out:{}", ctype(&pointee(native))),
                        CKind::OutPtr(i) => format!("outptr:{i}"),
                        CKind::Struct => structure(&p.ts_type).unwrap_or_else(|| "c_int".into()),
                        CKind::Scalar => ctype(native),
                    }
                })
                .collect();
            let ret = match returns_into(f) {
                Some(i) => format!("ptr:{i}"),
                None if structure(&f.returns).is_some() => {
                    structure(&f.returns).unwrap_or_default()
                }
                None if f.native_return.as_deref().unwrap_or("void") == "void" => "None".into(),
                None => ctype(f.native_return.as_deref().unwrap_or("int")),
            };
            (
                f.name.clone(),
                json!({
                    "args": args,
                    "ret": ret,
                    "names": f.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
                    "writes": crate::codegen_c::writes(f),
                }),
            )
        })
        .collect();
    Value::Object(map)
}

/// Compiles the project's C sources (without `main` and tests) into one shared library.
fn build_original(crate_dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    let (sources, include_dirs) = original_sources(manifest)?;
    let worker = manifest.kind == Kind::PyWorker;
    let out = crate_dir.join(WORK_DIR).join(if worker {
        WORKER_ORIGINAL
    } else {
        "original.so"
    });
    std::fs::create_dir_all(crate_dir.join(WORK_DIR))?;
    let mut cmd = shared_library(worker);
    cmd.args(["-O1", "-w", "-o"]).arg(&out);
    cmd.args(include_args(&include_dirs));
    if worker {
        cmd.arg("-std=c11");
    }
    cmd.args(&sources).arg("-lm");
    run(&mut cmd, "cc (original sources)")?;
    Ok(out)
}

/// Include flags: each header folder with `-I`, except a folder holding a header named like a
/// C standard one (ffmpeg's `libavutil/time.h`), which gets `-iquote` so `<time.h>` stays the
/// system's. Then the flags in `CFLAGS` (`-DHAVE_CONFIG_H`, `-include config.h`).
fn include_args(dirs: &std::collections::BTreeSet<PathBuf>) -> Vec<String> {
    let mut out = Vec::new();
    for dir in dirs {
        let shadows = crate::lang::c::STANDARD_HEADERS.iter().any(|h| {
            dir.join(h.trim_start_matches('<').trim_end_matches('>'))
                .is_file()
        });
        if shadows {
            out.push("-iquote".into());
            out.push(dir.display().to_string());
        } else {
            out.push(format!("-I{}", dir.display()));
        }
    }
    out.extend(
        std::env::var("CFLAGS")
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_string),
    );
    out
}

fn driver(crate_dir: &Path, manifest: &Manifest) -> Result<(PathBuf, PathBuf)> {
    let work = crate_dir.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let path = work.join("driver_c.py");
    std::fs::write(&path, DRIVER_C_PY)?;
    let sigs = work.join("signatures.json");
    std::fs::write(&sigs, serde_json::to_string(&signatures(manifest))?)?;
    Ok((path, sigs))
}

fn python() -> Result<Command> {
    let mut cmd = Command::new(crate::harness_py::python()?);
    cmd.env("PYTHONDONTWRITEBYTECODE", "1");
    Ok(cmd)
}

/// The driver runs each case in a forked child, so a case that crashes the original does not end
/// the run. Windows has no `fork`: say so before compiling anything, instead of failing in the
/// driver with `os.fork` missing.
fn forking(windows: bool) -> Result<()> {
    if windows {
        bail!(
            "recording and diffing a C unit needs Linux or macOS (WSL on Windows): the C driver \
             runs each case in a forked process, and Windows has no fork"
        );
    }
    Ok(())
}

/// The fixed-width worker accepts neither coerced inputs nor in-band
/// error sentinels. A delivered zero is as real a result as any other.
pub(crate) fn worker_value(value: &Value, ty: Option<&str>) -> bool {
    match ty {
        Some("uint32_t") => value.as_u64().is_some_and(|n| u32::try_from(n).is_ok()),
        Some("int32_t") => value.as_i64().is_some_and(|n| i32::try_from(n).is_ok()),
        _ => false,
    }
}

pub(crate) fn worker_inputs(params: &[crate::ts::exports::Param], args: &[Value]) -> bool {
    params.len() == args.len()
        && params
            .iter()
            .zip(args)
            .all(|(p, v)| worker_value(v, p.native_type.as_deref()))
}

pub(crate) fn worker_args(
    params: &[crate::ts::exports::Param],
    count: usize,
    salt: u64,
) -> Vec<Value> {
    let mut rng = crate::harness::Rng::new(0x435F_4933_325F_5533 ^ salt.rotate_left(1));
    (0..count)
        .map(|_| {
            Value::Array(
                params
                    .iter()
                    .map(|p| {
                        let bytes = std::array::from_fn(|_| rng.below(256) as u8);
                        if p.native_type.as_deref() == Some("uint32_t") {
                            Value::from(u32::from_le_bytes(bytes))
                        } else {
                            Value::from(i32::from_le_bytes(bytes))
                        }
                    })
                    .collect(),
            )
        })
        .collect()
}

pub(crate) fn worker_edges(
    params: &[crate::ts::exports::Param],
    base: &[Value],
) -> Vec<Vec<Value>> {
    if base.len() != params.len() {
        return Vec::new();
    }
    let mut extra = Vec::new();
    for (i, p) in params.iter().enumerate() {
        let values: &[i64] = if p.native_type.as_deref() == Some("uint32_t") {
            &[0, 1, (1 << 31) - 1, 1 << 31, (1 << 32) - 2, (1 << 32) - 1]
        } else {
            &[i32::MIN as i64, -1, 0, 1, i32::MAX as i64]
        };
        for &n in values {
            let mut args = base.to_vec();
            args[i] = Value::from(n);
            extra.push(args);
        }
    }
    extra
}

fn verify_worker_evidence(path: &Path, m: &Manifest) -> Result<()> {
    let text = std::fs::read_to_string(path)?;
    anyhow::ensure!(!text.trim().is_empty(), "C worker needs a fresh recording");
    for line in text.lines() {
        let row: Value = serde_json::from_str(line)?;
        if let Some(problem) = crate::recording::field_problem(&row, Some(m)) {
            bail!("{problem}");
        }
    }
    Ok(())
}

/// Unlike native replay, the opt-in worker must reject malformed scalar
/// inputs before ctypes conversion, and never count a crash as a match.
fn worker_driver(dir: &Path, m: &Manifest) -> Result<(PathBuf, PathBuf)> {
    if let Some(reason) = crate::codegen_c::py_manifest_reason(m) {
        bail!("unsupported C worker: {reason}");
    }
    let work = dir.canonical()?.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let script = work.join("c_scalar_driver.py");
    let signatures_path = work.join("c_scalar_signatures.json");
    std::fs::write(&script, include_str!("py_worker/c_driver.py"))?;
    std::fs::write(&signatures_path, serde_json::to_vec(&signatures(m))?)?;
    Ok((script, signatures_path))
}

fn worker_record(
    dir: &Path,
    m: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    let _lock = driver_lock(dir)?;
    let (driver, sigs) = worker_driver(dir, m)?;
    if cases.is_empty() {
        bail!("no cases for the C scalar worker");
    }
    let original = build_original(dir, m)?.canonical()?;
    let work = dir.join(WORK_DIR);
    let pending = work.join("c_scalar_pending.jsonl");
    let timed_out = crate::harness::record_cases(
        cases,
        &work,
        &pending,
        "C scalar source",
        sandbox,
        |inputs, part| {
            let mut cmd = python()?;
            cmd.args(["-I", "-S"])
                .arg(&driver)
                .arg("record")
                .arg(&original)
                .arg(&sigs)
                .arg(inputs)
                .arg(part);
            Ok(cmd)
        },
    )?;
    if !timed_out.is_empty() || std::fs::read_to_string(&pending)?.lines().count() != cases.len() {
        bail!("not every C case returned a value; refusing incomplete worker evidence");
    }
    verify_worker_evidence(&pending, m)?;
    let out = dir.join(CASES);
    std::fs::rename(pending, &out)?;
    Ok(out)
}

/// Compile only the staged adapter. No original files, Rust artifacts,
/// project include paths, or project CFLAGS belong on this command.
fn worker_replay(stage: &Path, script: &Path, sigs: &Path, cases: &Path, out: &Path) -> Result<()> {
    let stage = stage.canonical()?;
    run(
        shared_library(true)
            .args(["-std=c11", "-O1", "-x", "c"])
            .arg(stage.join(crate::codegen_c::PY_WRAPPER))
            .arg("-o")
            .arg(stage.join(if cfg!(windows) {
                "c/wrapper.dll"
            } else {
                "c/wrapper.so"
            })),
        "cc (staged C worker adapter)",
    )?;
    run(
        python()?
            .args(["-I", "-S"])
            .arg(script)
            .arg("diff")
            .arg(stage)
            .arg(sigs)
            .arg(cases)
            .arg(out),
        "C scalar worker (diff)",
    )
}

pub fn record(
    crate_dir: &Path,
    manifest: &Manifest,
    cases: &[Value],
    sandbox: Option<&Path>,
) -> Result<PathBuf> {
    if manifest.kind == Kind::PyWorker {
        return worker_record(&crate_dir.canonical()?, manifest, cases, sandbox);
    }
    forking(cfg!(windows))?;
    let original = build_original(crate_dir, manifest)?;
    let (driver, sigs) = driver(crate_dir, manifest)?;
    let out = crate_dir.join(CASES);
    crate::harness::record_cases(
        cases,
        &crate_dir.join(WORK_DIR),
        &out,
        "python (ctypes)",
        sandbox,
        |inputs, part| {
            let mut cmd = python()?;
            cmd.arg(&driver)
                .arg("record")
                .arg(&original)
                .arg(&sigs)
                .arg(inputs)
                .arg(part);
            Ok(cmd)
        },
    )?;
    Ok(out)
}

/// The Rust library: `lib<name>.so`, `.dylib` or `.dll`.
pub fn build(crate_dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    if manifest.language == crate::lang::Lang::C && manifest.kind == Kind::PyWorker {
        bail!("the C scalar worker must be built through the Python worker path");
    }
    let target = crate::cache::target_for(crate_dir)?;
    let started = std::time::SystemTime::now();
    run(
        Command::new("cargo")
            .args(["build", "--release", "--manifest-path"])
            .arg(crate_dir.join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &target.dir),
        "cargo build",
    )?;
    let lib = manifest.lib_name();
    let release = crate::cache::publish(
        &target,
        crate_dir,
        &lib,
        &target.dir.join("release"),
        started,
    )?;
    [
        format!("lib{lib}.so"),
        format!("lib{lib}.dylib"),
        format!("{lib}.dll"),
    ]
    .iter()
    .map(|n| release.join(n))
    .find(|p| p.exists())
    .with_context(|| format!("no shared library for `{lib}` in {}", release.display()))
}

/// The built Rust library of a crate.
pub fn built_library(crate_dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    let lib = manifest.lib_name();
    let release = crate_dir.join("target/release");
    [
        format!("lib{lib}.so"),
        format!("lib{lib}.dylib"),
        format!("{lib}.dll"),
    ]
    .iter()
    .map(|n| release.join(n))
    .find(|p| p.exists())
    .with_context(|| {
        format!(
            "no built library in {} (run `python-anything build {}` first)",
            release.display(),
            crate::app::cli_path(crate_dir)
        )
    })
}

pub fn diff(crate_dir: &Path, manifest: &Manifest) -> Result<DiffOutcome> {
    crate::harness::with_recording(crate_dir, |input| diff_from(crate_dir, manifest, input))
        .map(|(result, _)| result)
}

pub(crate) fn diff_from(
    crate_dir: &Path,
    manifest: &Manifest,
    cases: std::path::PathBuf,
) -> Result<DiffOutcome> {
    if !cases.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    if manifest.kind == Kind::PyWorker {
        let _lock = driver_lock(crate_dir)?;
        verify_worker_evidence(&cases, manifest)?;
        let (script, sigs) = worker_driver(crate_dir, manifest)?;
        crate::py_worker::ensure_built(crate_dir, manifest)?;
        let out = crate::harness::fresh_result(crate_dir, "diff")?;
        let stage = crate::py_worker::stage(crate_dir, manifest)?;
        let replay = worker_replay(&stage, &script, &sigs, &cases, &out);
        let _ = std::fs::remove_dir_all(stage);
        replay?;
        return crate::harness::read_result(crate_dir, &out, "C scalar worker (diff)");
    }
    let rust = built_library(crate_dir, manifest)?;
    forking(cfg!(windows))?;
    let (driver, sigs) = driver(crate_dir, manifest)?;
    let out = crate::harness::fresh_result(crate_dir, "diff")?;
    run(
        python()?
            .arg(&driver)
            .arg("diff")
            .arg(&rust)
            .arg(&sigs)
            .arg(&cases)
            .arg(&out),
        "python (ctypes)",
    )?;
    crate::harness::read_result(crate_dir, &out, "python (ctypes)")
}

pub fn bench(crate_dir: &Path, manifest: &Manifest, min_ms: u64) -> Result<Vec<BenchRow>> {
    if manifest.kind == Kind::PyWorker {
        bail!("the C worker does not support bench");
    }
    let cases_path = crate_dir.join(CASES);
    if !cases_path.exists() {
        bail!(
            "no {CASES} in {} (run `python-anything record` first)",
            crate_dir.display()
        );
    }
    let rust = built_library(crate_dir, manifest)?.canonical()?;
    let work = crate_dir.canonical()?.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let cases: Vec<Value> = std::fs::read_to_string(&cases_path)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let source = work.join("bench.c");
    std::fs::write(&source, bench_c(manifest, &cases, min_ms))?;
    // The original, its functions renamed `<name>__original`, and the Rust library, whose
    // `python_anything_<name>` aliases are the port: both called directly from one C program.
    let (sources, include_dirs) = original_sources(manifest)?;
    let bin = work.join("bench");
    let mut cmd = Command::new(compiler());
    cmd.args(["-O2", "-w", "-o"]).arg(&bin).arg(&source);
    for f in crate::codegen_c::shadow_flags(manifest).split_whitespace() {
        cmd.arg(f);
    }
    cmd.args(include_args(&include_dirs));
    cmd.args(&sources)
        .arg(&rust)
        .arg(format!(
            "-Wl,-rpath,{}",
            rust.parent()
                .map_or_else(String::new, |p| p.display().to_string())
        ))
        .arg("-lm");
    run(&mut cmd, "cc (bench)")?;
    let out = work.join("bench.json");
    // A run that ends early must not leave the previous timings to be read as its own.
    clear_timings(&out)?;
    run(Command::new(&bin).arg(&out), "bench")?;
    let timings: serde_json::Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(&out)?)?;
    Ok(manifest
        .exports
        .iter()
        .filter_map(|f| {
            let t = timings.get(&f.name)?;
            let (o, n) = (t["original_ns"].as_f64()?, t["rust_ns"].as_f64()?);
            Some(BenchRow {
                failing: false,
                name: f.name.clone(),
                cases: usize::try_from(t["cases"].as_u64().unwrap_or(0)).unwrap_or(0),
                original_ns: o,
                rust_ns: n,
                speedup: o / n,
                ..Default::default()
            })
        })
        .collect())
}

pub(crate) fn driver_lock(crate_dir: &Path) -> Result<std::fs::File> {
    let work = crate_dir.join(WORK_DIR);
    std::fs::create_dir_all(&work)?;
    let path = work.join("driver.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

pub(crate) fn timings(
    out: &Path,
    run: impl FnOnce() -> Result<()>,
) -> Result<serde_json::Map<String, Value>> {
    clear_timings(out)?;
    run()?;
    let text = std::fs::read_to_string(out)
        .with_context(|| format!("the bench driver wrote no timings to {}", out.display()))?;
    serde_json::from_str(&text).with_context(|| format!("reading {}", out.display()))
}

/// Removes the timings a previous run left at `out`, or stops the bench: a file that is still
/// there after the driver exits (locked, owned by another user on a sticky folder, on a
/// read-only mount) is a run that wrote nothing, and its numbers are not this run's. The drivers
/// that ignore a failed write — Go's `os.WriteFile`, PHP's `file_put_contents`, PowerShell's
/// `WriteAllText` — exit 0 and leave the file as they found it, so the deletion is the only
/// place this is caught.
fn clear_timings(out: &Path) -> Result<()> {
    match std::fs::remove_file(out) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => bail!(
            "cannot remove the timings of an earlier run at {}: {e}",
            out.display()
        ),
    }
}

/// The project's C sources without `main`, and the folders with headers.
fn original_sources(
    manifest: &Manifest,
) -> Result<(Vec<PathBuf>, std::collections::BTreeSet<PathBuf>)> {
    let ws = crate::lang::c::discover(&manifest.root)?;
    let mut sources = Vec::new();
    let mut include_dirs = std::collections::BTreeSet::new();
    include_dirs.insert(manifest.root.clone());
    for file in ws
        .files
        .iter()
        .filter(|f| f.kind == crate::ts::discover::FileKind::Source)
    {
        let path = manifest.root.join(&file.path);
        if let Some(dir) = path.parent() {
            include_dirs.insert(dir.to_path_buf());
        }
        if file.path.ends_with(".c")
            && !defines_main(&std::fs::read_to_string(&path).unwrap_or_default())
        {
            sources.push(path);
        }
    }
    for entry in crate::walk::builder(&manifest.root)
        .require_git(false)
        .build()
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "h")
            && let Some(dir) = entry.path().parent()
        {
            include_dirs.insert(dir.to_path_buf());
        }
    }
    Ok((sources, include_dirs))
}

/// A C string literal for `s`, byte by byte.
fn c_literal(s: &str) -> String {
    let mut out = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e if b != b'?' => out.push(b as char),
            _ => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out.push('"');
    out
}

/// A C expression for a recorded argument of C type `c_type`; `None` when it has no C value.
fn c_arg(v: &Value, c_type: &str, is_string: bool) -> Option<String> {
    if is_string {
        return match v {
            Value::String(s) => Some(c_literal(s)),
            Value::Null => Some("NULL".into()),
            _ => None,
        };
    }
    let float = matches!(
        c_type.trim_start_matches("const ").trim(),
        "double" | "float" | "long double"
    );
    match v {
        Value::Number(n) if float => n
            .as_f64()
            .map(|x| format!("({c_type})python_anything_f({}ULL)", x.to_bits())),
        Value::Object(o) if float => {
            let x = match o.get("$num")?.as_str()? {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                _ => -0.0,
            };
            Some(format!("({c_type})python_anything_f({}ULL)", x.to_bits()))
        }
        Value::Number(n) => n
            .as_i64()
            .map(|i| format!("({c_type}){i}LL"))
            .or_else(|| n.as_u64().map(|u| format!("({c_type}){u}ULL"))),
        Value::Bool(b) => Some(format!("({c_type}){}", i32::from(*b))),
        _ => None,
    }
}

/// A C string literal for `bytes`.
fn c_bytes_literal(bytes: &[u8]) -> String {
    let mut out = String::from("\"");
    for &b in bytes {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("\\{b:03o}"));
    }
    out.push('"');
    out
}

/// A buffer argument as recorded: hex text, or a size for that many zero bytes.
fn buffer_arg(v: &Value) -> Option<Option<Vec<u8>>> {
    match v {
        Value::Null => Some(None),
        Value::Number(n) => Some(Some(vec![0; usize::try_from(n.as_u64()?).ok()?])),
        Value::String(s) => {
            if s.len() % 2 != 0 {
                return None;
            }
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
                .collect::<Option<Vec<u8>>>()
                .map(Some)
        }
        _ => None,
    }
}

/// The statements that set up one recorded call, and its argument list; `None` when an
/// argument has no C value.
fn c_call(
    f: &crate::ts::exports::ExportedFn,
    args: &[Value],
    tag: &str,
) -> Option<(String, String, String)> {
    use crate::codegen_c::{CKind, kind, pointee};
    use std::fmt::Write as _;
    let mut given = args.iter();
    let values: Vec<Value> = f
        .params
        .iter()
        .map(|p| match kind(p) {
            CKind::Len(_) => Value::Null,
            _ => given.next().cloned().unwrap_or(Value::Null),
        })
        .collect();
    let (mut globals, mut setup) = (String::new(), String::new());
    let mut lens = std::collections::HashMap::new();
    let mut exprs = Vec::new();
    for (i, (p, v)) in f.params.iter().zip(&values).enumerate() {
        let native = p.native_type.as_deref().unwrap_or("int");
        let expr = match kind(p) {
            CKind::Str => c_arg(v, native, true)?,
            CKind::Bytes => match buffer_arg(v)? {
                None => "NULL".into(),
                Some(bytes) => {
                    lens.insert(i, bytes.len());
                    format!("({native}){}", c_bytes_literal(&bytes))
                }
            },
            CKind::Buffer => match buffer_arg(v)? {
                None => "NULL".into(),
                Some(bytes) => {
                    let n = bytes.len();
                    lens.insert(i, n);
                    let _ = writeln!(
                        globals,
                        "static const unsigned char init_{tag}_{i}[{}] = {};\nstatic unsigned char buf_{tag}_{i}[{}];",
                        n.max(1),
                        c_bytes_literal(&bytes),
                        n.max(1)
                    );
                    let _ = write!(setup, "memcpy(buf_{tag}_{i}, init_{tag}_{i}, {n}); ");
                    format!("({native})buf_{tag}_{i}")
                }
            },
            CKind::Out => {
                if v.is_null() {
                    "NULL".into()
                } else {
                    let ty = pointee(native);
                    let _ = writeln!(globals, "static {ty} out_{tag}_{i};");
                    let _ = write!(setup, "out_{tag}_{i} = {}; ", c_arg(v, &ty, false)?);
                    format!("&out_{tag}_{i}")
                }
            }
            CKind::Struct => {
                let s = crate::codegen_c::c_struct(&p.ts_type)?;
                let Value::Object(o) = v else {
                    return None;
                };
                let fields = s
                    .fields
                    .iter()
                    .map(|(ty, name)| {
                        let v = o.get(name).cloned().unwrap_or(Value::from(0));
                        Some(format!(".{name} = {}", c_arg(&v, ty, false)?))
                    })
                    .collect::<Option<Vec<_>>>()?;
                format!("({}){{{}}}", s.c_name, fields.join(", "))
            }
            CKind::OutPtr(_) => match v {
                Value::Null => "NULL".into(),
                _ => {
                    let _ = writeln!(
                        globals,
                        "static {};",
                        crate::codegen_c::c_decl(
                            native.trim_end().strip_suffix('*').unwrap_or(native),
                            &format!("slot_{tag}_{i}")
                        )
                    );
                    format!("&slot_{tag}_{i}")
                }
            },
            CKind::Len(_) => String::new(),
            CKind::Scalar => c_arg(v, native, false)?,
        };
        exprs.push(expr);
    }
    for (i, (p, v)) in f.params.iter().zip(&values).enumerate() {
        if let CKind::OutPtr(target) = kind(p)
            && !v.is_null()
        {
            let at = match v.as_u64() {
                Some(k) if !v.is_boolean() => format!("({}) + {k}", exprs[target]),
                _ => "NULL".into(),
            };
            let _ = write!(setup, "slot_{tag}_{i} = {at}; ");
        }
    }
    for (i, p) in f.params.iter().enumerate() {
        if let CKind::Len(target) = kind(p) {
            exprs[i] = format!(
                "({}){}",
                p.native_type.as_deref().unwrap_or("int"),
                lens.get(&target).copied().unwrap_or(0)
            );
        }
    }
    Some((globals, setup, exprs.join(", ")))
}

/// A C program that times each function's recorded calls on the original and on the port.
fn bench_c(m: &Manifest, cases: &[Value], min_ms: u64) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(
        "#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n\
         #include <sys/types.h>\n#include <time.h>\n\n\
         static double python_anything_f(uint64_t bits) { double d; memcpy(&d, &bits, sizeof d); return d; }\n\
         static double now_ns(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }\n\
         static volatile uint64_t sink;\n\n",
    );
    out.push_str(&crate::codegen_c::c_struct_defs(m));
    let mut rows = Vec::new();
    for f in &m.exports {
        let _ = writeln!(
            out,
            "{};\n{};",
            crate::codegen_c::c_prototype(f, &format!("{}__original", f.name)),
            crate::codegen_c::c_prototype(f, &format!("python_anything_{}", f.name))
        );
        let mut calls = Vec::new();
        for (k, c) in cases
            .iter()
            .filter(|c| c["fn"] == f.name.as_str() && c.get("error").is_none())
            .enumerate()
        {
            let args = c["args"].as_array().cloned().unwrap_or_default();
            if let Some((globals, setup, exprs)) = c_call(f, &args, &format!("{}_{k}", f.name)) {
                out.push_str(&globals);
                calls.push((setup, exprs));
            }
        }
        if calls.is_empty() {
            continue;
        }
        let void = f.native_return.as_deref() == Some("void");
        let first_field = crate::codegen_c::c_struct(&f.returns)
            .and_then(|s| s.fields.first().map(|(_, n)| n.clone()));
        let body = |target: &str| -> String {
            calls
                .iter()
                .map(|(setup, a)| {
                    if void {
                        format!("    {setup}{target}({a});\n")
                    } else if let Some(field) = &first_field {
                        format!("    {setup}sink += (uint64_t){target}({a}).{field};\n")
                    } else {
                        format!("    {setup}sink += (uint64_t)(uintptr_t){target}({a});\n")
                    }
                })
                .collect()
        };
        let _ = writeln!(
            out,
            "static void pass_{n}_original(void) {{\n{}}}\nstatic void pass_{n}_rust(void) {{\n{}}}\n",
            body(&format!("{}__original", f.name)),
            body(&format!("python_anything_{}", f.name)),
            n = f.name
        );
        rows.push((f.name.clone(), calls.len()));
    }
    let _ = writeln!(
        out,
        "static double timed(void (*pass)(void), int calls) {{\n    pass();\n    double start = now_ns(), elapsed;\n    long passes = 0;\n\
         \x20   do {{ pass(); passes++; elapsed = now_ns() - start; }} while (elapsed < {min_ms} * 1e6);\n    return elapsed / ((double)passes * calls);\n}}\n\n\
         int main(int argc, char **argv) {{\n    FILE *out = fopen(argv[1], \"w\");\n    fputs(\"{{\", out);"
    );
    for (i, (name, n)) in rows.iter().enumerate() {
        let _ = writeln!(
            out,
            "    fprintf(out, \"{}\\\"{name}\\\": {{\\\"cases\\\": {n}, \\\"original_ns\\\": %f, \\\"rust_ns\\\": %f}}\", \
             timed(pass_{name}_original, {n}), timed(pass_{name}_rust, {n}));",
            if i == 0 { "" } else { "," }
        );
    }
    out.push_str("    fputs(\"}\", out);\n    fclose(out);\n    return 0;\n}\n");
    out
}

const DRIVER_C_PY: &str = r#"
import ctypes
import json
import locale
import math
import os
import signal
import sys
import time

# Python switches C's locale to the user's at startup; a C program stays in "C" unless it calls
# setlocale, so the library must see "C" here (isspace, toupper, strtod depend on it).
locale.setlocale(locale.LC_ALL, "C")


def enc(v):
    if isinstance(v, float):
        if math.isnan(v):
            return {"$num": "NaN"}
        if math.isinf(v):
            return {"$num": "Infinity" if v > 0 else "-Infinity"}
        if v == 0 and math.copysign(1, v) < 0:
            return {"$num": "-0"}
    if isinstance(v, bytes):
        return {"$bytes": list(v)}
    return v


def dec(v):
    if isinstance(v, dict) and len(v) == 1:
        (key, inner), = v.items()
        if key == "$undefined":
            return None
        if key == "$num":
            return {"NaN": math.nan, "Infinity": math.inf, "-Infinity": -math.inf, "-0": -0.0}[inner]
    return v


STRUCTS = {}


def structure(kind):
    """The ctypes Structure for `struct:<field>=<ctype>,...`."""
    if kind not in STRUCTS:
        fields = [f.split("=", 1) for f in kind[len("struct:"):].split(",")]
        STRUCTS[kind] = type("Struct", (ctypes.Structure,), {"_fields_": [(n, getattr(ctypes, t)) for n, t in fields]})
    return STRUCTS[kind]


def scalar(ctype, value):
    if ctype in (ctypes.c_float, ctypes.c_double):
        return float(value) if isinstance(value, (int, float)) else 0.0
    if ctype is ctypes.c_bool:
        return bool(value)
    return int(value) if isinstance(value, (int, float)) and math.isfinite(value) else 0


def to_struct(kind, value):
    """A struct argument from an object of its fields; missing fields are zero."""
    if not isinstance(value, dict):
        raise TypeError("expects an object with fields %s" % ", ".join(n for n, _ in structure(kind)._fields_))
    cls = structure(kind)
    return cls(**{n: scalar(t, dec(value.get(n, 0))) for n, t in cls._fields_})


def from_struct(value):
    return {n: enc(getattr(value, n)) for n, _ in type(value)._fields_}


def argtype(kind):
    if kind.startswith("struct:"):
        return structure(kind)
    if kind in ("bytes", "buffer") or kind.startswith("out:") or kind.startswith("outptr:"):
        return ctypes.c_void_p
    if kind.startswith("len:"):
        return getattr(ctypes, kind.split(":")[2])
    return getattr(ctypes, kind)


def bind(path, signatures):
    lib = ctypes.CDLL(path)
    functions = {}
    for name, sig in signatures.items():
        try:
            fn = getattr(lib, name)
        except AttributeError:
            continue
        fn.argtypes = [argtype(t) for t in sig["args"]]
        ret = sig["ret"]
        if ret == "None":
            fn.restype = None
        elif ret.startswith("ptr:"):
            fn.restype = ctypes.c_void_p
        elif ret.startswith("struct:"):
            fn.restype = structure(ret)
        else:
            fn.restype = getattr(ctypes, ret)
        functions[name] = (fn, sig)
    return functions


def as_bytes(value):
    """A buffer argument: hex text, or a size for that many zero bytes; None is NULL."""
    if value is None:
        return None
    if isinstance(value, bool):
        return bytes(int(value))
    if isinstance(value, (int, float)):
        return bytes(max(int(value), 0))
    return bytes.fromhex(str(value))


def call(functions, c):
    fn, sig = functions[c["fn"]]
    kinds = sig["args"]
    given = iter([dec(a) for a in c["args"]])
    values = [None if k.startswith("len:") else next(given, None) for k in kinds]
    args = [None] * len(kinds)
    memory = {}
    outs = {}
    for i, (value, kind) in enumerate(zip(values, kinds)):
        if kind == "c_char_p":
            if value is not None:
                data = str(value).encode("utf-8")
                buf = ctypes.create_string_buffer(data)
                memory[i] = (buf, len(data) + 1)
                args[i] = ctypes.cast(buf, ctypes.c_char_p)
        elif kind in ("bytes", "buffer"):
            data = as_bytes(value)
            if data is not None:
                buf = ctypes.create_string_buffer(data, max(len(data), 1))
                memory[i] = (buf, len(data))
                args[i] = ctypes.cast(buf, ctypes.c_void_p)
        elif kind.startswith("out:"):
            if value is not None:
                ctype = getattr(ctypes, kind[4:])
                cell = ctype(value if ctype in (ctypes.c_float, ctypes.c_double) else int(value))
                outs[i] = cell
                args[i] = ctypes.cast(ctypes.pointer(cell), ctypes.c_void_p)
        elif kind.startswith("struct:"):
            args[i] = to_struct(kind, value)
        elif kind.startswith("outptr:"):
            pass
        elif kind in ("c_float", "c_double"):
            args[i] = float(value) if isinstance(value, (int, float)) else 0.0
        elif kind == "c_bool":
            args[i] = bool(value)
        elif not kind.startswith("len:"):
            args[i] = int(value) if isinstance(value, (int, float)) and math.isfinite(value) else 0
    for i, kind in enumerate(kinds):
        if kind.startswith("len:"):
            target = int(kind.split(":")[1])
            args[i] = memory[target][1] if target in memory else 0
    slots = {}
    for i, (value, kind) in enumerate(zip(values, kinds)):
        if kind.startswith("outptr:") and value is not None:
            # The starting pointer: an offset into its target argument, or NULL for `true`.
            target = int(kind.split(":")[1])
            start = None
            if isinstance(value, int) and not isinstance(value, bool):
                if target not in memory or not 0 <= value <= memory[target][1]:
                    return {"error": "starts a pointer outside its arguments"}
                start = ctypes.addressof(memory[target][0]) + value
            slots[i] = ctypes.c_void_p(start)
            args[i] = ctypes.addressof(slots[i])
    result = fn(*args)
    if sig["ret"].startswith("ptr:"):
        target = int(sig["ret"][4:])
        if result is not None:
            if target not in memory:
                return {"error": "returns a pointer outside its arguments"}
            offset = result - ctypes.addressof(memory[target][0])
            if not 0 <= offset <= memory[target][1]:
                return {"error": "returns a pointer outside its arguments"}
            result = offset
    elif sig["ret"].startswith("struct:"):
        result = from_struct(result)
    else:
        result = enc(result)
    if not sig.get("writes"):
        return {"ok": result}
    ok = {} if sig["ret"] == "None" else {"return": result}
    for i, kind in enumerate(kinds):
        name = sig["names"][i]
        if kind == "buffer":
            ok[name] = memory[i][0].raw[: memory[i][1]].hex() if i in memory else None
        elif kind.startswith("out:"):
            ok[name] = enc(outs[i].value) if i in outs else None
        elif kind.startswith("outptr:"):
            target = int(kind.split(":")[1])
            pointer = slots[i].value if i in slots else None
            if pointer is None:
                ok[name] = None
            else:
                offset = pointer - ctypes.addressof(memory[target][0]) if target in memory else -1
                if target not in memory or not 0 <= offset <= memory[target][1]:
                    return {"error": "writes a pointer outside its arguments"}
                ok[name] = offset
    return {"ok": ok}


def isolated(functions, c):
    """Runs one case in a forked child: undefined behavior in C can crash the process."""
    read_end, write_end = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(read_end)
        try:
            result = call(functions, c)
        except Exception as e:  # ctypes conversion errors
            result = {"error": "%s: %s" % (type(e).__name__, e)}
        os.write(write_end, json.dumps(result).encode())
        os._exit(0)
    os.close(write_end)
    data = b""
    while True:
        chunk = os.read(read_end, 65536)
        if not chunk:
            break
        data += chunk
    os.close(read_end)
    _, status = os.waitpid(pid, 0)
    if os.WIFSIGNALED(status):
        return {"error": "crash: " + signal.Signals(os.WTERMSIG(status)).name}
    return json.loads(data) if data else {"error": "crash: no result"}


def cases_of(path):
    return [json.loads(line) for line in open(path, encoding="utf-8") if line.strip()]


def record(lib, sigs, inputs, out_path):
    functions = bind(lib, json.load(open(sigs)))
    progress = os.environ.get("PYTHON_ANYTHING_PROGRESS")
    with open(out_path, "w", encoding="utf-8") as out:
        for index, c in enumerate(json.load(open(inputs, encoding="utf-8"))):
            if progress:
                with open(progress, "a", encoding="utf-8") as p:
                    p.write("%d\n" % index)
            line = {"fn": c["fn"], "args": c["args"]}
            line.update(isolated(functions, c))
            out.write(json.dumps(line, ensure_ascii=False) + "\n")
            out.flush()


def diff(lib, sigs, cases_path, out_path):
    functions = bind(lib, json.load(open(sigs)))
    summary = {"total": 0, "passed": 0, "failed": 0, "missing": [], "mismatches": [], "not_rerun": 0}
    for c in cases_of(cases_path):
        summary["total"] += 1
        if c["fn"] not in functions:
            if c["fn"] not in summary["missing"]:
                summary["missing"].append(c["fn"])
            summary["failed"] += 1
            continue
        error = str(c.get("error", ""))
        if error.startswith("crash:") or error in (
            "returns a pointer outside its arguments",
            "writes a pointer outside its arguments",
        ):
            # The original's behavior is undefined there: any answer of the port passes. They are
            # counted apart, so the verdict says how many cases were not run against the port.
            summary["passed"] += 1
            summary["not_rerun"] += 1
            continue
        got = isolated(functions, c)
        expected = {"error": c["error"]} if "error" in c else {"ok": c.get("ok")}
        if json.dumps(got) == json.dumps(expected):
            summary["passed"] += 1
        else:
            summary["failed"] += 1
            summary["mismatches"].append({"fn": c["fn"], "args": c["args"], "expected": expected, "actual": got})
    json.dump(summary, open(out_path, "w", encoding="utf-8"), ensure_ascii=False)


def bench(original, rust, sigs, cases_path, out_path, min_ms):
    signatures = json.load(open(sigs))
    old, new = bind(original, signatures), bind(rust, signatures)
    groups = {}
    for c in cases_of(cases_path):
        if "error" not in c:
            groups.setdefault(c["fn"], []).append(c)
    rows = []
    for name, cases in groups.items():
        if name not in old or name not in new:
            continue

        def timed(functions):
            def once():
                for c in cases:
                    call(functions, c)
            once()
            passes, start = 0, time.perf_counter()
            while True:
                once()
                passes += 1
                elapsed = time.perf_counter() - start
                if elapsed * 1000 >= min_ms:
                    return elapsed * 1e9 / (passes * len(cases))
        original_ns, rust_ns = timed(old), timed(new)
        rows.append({"fn": name, "cases": len(cases), "original_ns": original_ns, "rust_ns": rust_ns, "speedup": original_ns / rust_ns})
    json.dump(rows, open(out_path, "w"))


if __name__ == "__main__":
    mode, *rest = sys.argv[1:]
    if mode == "record":
        record(*rest)
    elif mode == "diff":
        diff(*rest)
    elif mode == "bench":
        bench(rest[0], rest[1], rest[2], rest[3], rest[4], int(rest[5]))
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_units_record_only_where_the_driver_can_fork() {
        let refused = forking(true).unwrap_err().to_string();
        assert!(refused.contains("Windows has no fork"), "{refused}");
        assert!(refused.contains("WSL"), "{refused}");
        assert!(forking(false).is_ok());
    }

    #[test]
    fn c_literal_escapes_quotes_question_marks_and_non_ascii_bytes() {
        assert_eq!(c_literal("abc"), r#""abc""#);
        assert_eq!(c_literal(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(c_literal(r"a\b"), r#""a\\b""#);
        assert_eq!(c_literal("??="), r#""\077\077=""#);
        assert_eq!(c_literal("a\nb"), r#""a\012b""#);
        assert_eq!(c_literal("é"), r#""\303\251""#);
        assert_eq!(c_literal("\t\u{7f}"), r#""\011\177""#);
        assert_eq!(c_literal(""), r#""""#);
    }

    #[test]
    fn a_second_driver_run_in_the_crate_waits_for_the_first() {
        let dir = crate::app::temp_dir("driver-lock").unwrap();
        let held = driver_lock(&dir).unwrap();
        let other = std::fs::OpenOptions::new()
            .write(true)
            .open(dir.join(WORK_DIR).join("driver.lock"))
            .unwrap();
        assert!(other.try_lock().is_err());
        drop(held);
        assert!(other.try_lock().is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timings_from_an_earlier_run_are_not_read_as_this_ones() {
        let dir = crate::app::temp_dir("bench-stale").unwrap();
        let out = dir.join("bench-rust.json");
        std::fs::write(&out, r#"{"f": {"cases": 1, "ns": 5.0}}"#).unwrap();
        assert!(timings(&out, || Ok(())).is_err());
        let fresh = timings(&out, || {
            std::fs::write(&out, r#"{"g": {"cases": 2, "ns": 7.0}}"#)?;
            Ok(())
        })
        .unwrap();
        assert!(fresh.contains_key("g"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A timings file the bench cannot delete is a run whose numbers may be the previous run's:
    /// the drivers that ignore a failed write (Go's `os.WriteFile`, PHP's `file_put_contents`,
    /// PowerShell's `WriteAllText`) exit 0 leaving it as they found it. Deleting it has to be
    /// checked, not hoped for.
    #[cfg(unix)]
    #[test]
    fn a_timing_that_cannot_be_deleted_is_not_read_as_this_runs() {
        use std::os::unix::fs::PermissionsExt;
        let root = crate::app::temp_dir("bench-locked").unwrap();
        let dir = root.join("work");
        std::fs::create_dir(&dir).unwrap();
        let out = dir.join("bench-rust.json");
        std::fs::write(&out, r#"{"f": {"cases": 1, "ns": 5.0}}"#).unwrap();
        // The folder refuses the deletion, the file stays readable, and the run that leaves it
        // there writes nothing: exactly what an earlier run's timings surviving this one means.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let deletable = std::fs::remove_file(&out).is_ok();
        if deletable {
            // A privileged user ignores the mode, so this setup proves nothing here.
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        let read = timings(&out, || Ok(()));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(
            read.is_err(),
            "the timings of an earlier run were read as this one's: {read:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mixed_signed_and_unsigned_c_worker_samples_respect_each_slot() {
        let functions = crate::lang::c::exports(
            "mix.c",
            "#include <stdint.h>\nuint32_t mix(uint32_t head, int32_t tail) {return head+(uint32_t)tail;}\n",
        );
        let params = &functions[0].params;
        let rows = worker_args(params, 64, 7);
        assert_ne!(rows, worker_args(params, 64, 6));
        assert!(
            rows.iter()
                .all(|row| worker_inputs(params, row.as_array().unwrap()))
        );
        let edges = worker_edges(params, rows[0].as_array().unwrap());
        assert!(edges.iter().all(|args| worker_inputs(params, args)));
        for x in [0, 1 << 31, u32::MAX] {
            assert!(edges.iter().any(|a| a[0] == x));
        }
        for x in [0, -1, i32::MIN, i32::MAX] {
            assert!(edges.iter().any(|a| a[1] == x));
        }
        assert!(!worker_inputs(params, &[json!(-1), json!(0)]));
        assert!(!worker_inputs(params, &[json!(0), json!(1_u64 << 31)]));
        assert!(!worker_inputs(params, &[json!(0)]));
    }

    #[test]
    fn scalar_worker_excludes_pointers_lengths_and_unproven_abi_widths() {
        let source = "#include <stdint.h>\nuint32_t bump(uint32_t x){return x+1u;}\nint32_t echo(int32_t x){return x;}\nint bad(int x){return x;}\nuint32_t sum(const uint8_t *buf, uint32_t n){return n;}\nuint32_t var(uint32_t n,...){return n;}\n";
        let fns = crate::lang::c::exports("x.c", source);
        assert_eq!(fns.len(), 5);
        assert!(
            fns[..2]
                .iter()
                .all(|f| crate::codegen_c::py_reason(f).is_none())
        );
        assert!(
            fns[2..]
                .iter()
                .all(|f| crate::codegen_c::py_reason(f).is_some())
        );
    }

    #[test]
    fn scalar_worker_compares_before_narrowing_never_through_the_original() {
        let compilers = if cfg!(windows) {
            &["gcc"][..]
        } else {
            &["cc", "gcc"][..]
        };
        for tools in [compilers, &["python3", "python"][..]] {
            if !tools.iter().any(|t| crate::setup::on_path(t)) {
                let required = std::env::var("PYTHON_ANYTHING_REQUIRE").unwrap_or_default();
                assert!(
                    !required.split(',').any(|name| tools.contains(&name.trim())),
                    "missing required runtime: {tools:?}"
                );
                eprintln!("skipped: {tools:?} unavailable");
                return;
            }
        }
        let root = crate::app::temp_dir("c-worker-source").unwrap();
        let dir = crate::app::temp_dir("c-worker-port").unwrap();
        let source = "#include <stdint.h>\nuint32_t bump(uint32_t x) { return x + UINT32_C(1); }\nint32_t echo(int32_t x) { return x; }\n";
        std::fs::write(root.join("arithmetic.c"), source).unwrap();
        let m = Manifest {
            schema: String::new(),
            root: root.clone(),
            root_written: None,
            unit: "arithmetic.c".into(),
            language: crate::lang::Lang::C,
            kind: Kind::PyWorker,
            crate_name: "scalar-py".into(),
            exports: crate::lang::c::exports("arithmetic.c", source),
            classes: vec![],
            js_only: vec![],
            batches: vec![],
            allocator: Default::default(),
            float_tolerance: None,
            ignore_key_order: false,
            messages: false,
            no_messages: false,
            end_state: None,
            domain: Default::default(),
            py_runtime: None,
        };
        let calls = [
            json!({"fn":"bump","args":[0]}),
            json!({"fn":"bump","args":[i32::MAX]}),
            json!({"fn":"bump","args":[u32::MAX]}),
            json!({"fn":"echo","args":[i32::MIN]}),
        ];
        let cases = record(&dir, &m, &calls, None).unwrap();
        let before = std::fs::read(&cases).unwrap();
        let (script, sigs) = worker_driver(&dir, &m).unwrap();
        std::fs::rename(
            dir.join(WORK_DIR).join(WORKER_ORIGINAL),
            dir.join("unused-original"),
        )
        .unwrap();
        let stage = crate::app::temp_dir("c-worker-stage").unwrap();
        for folder in ["bridge", "c", "scalar_py/_pyjs"] {
            std::fs::create_dir_all(stage.join(folder)).unwrap();
        }
        std::fs::write(
            stage.join(crate::codegen_c::PY_WRAPPER),
            crate::codegen_c::py_wrapper(&m),
        )
        .unwrap();
        std::fs::write(
            stage.join(crate::py_worker::WORKER),
            crate::codegen_c::py_worker(&m),
        )
        .unwrap();
        std::fs::write(
            stage.join("scalar_py/_pyjs/__init__.py"),
            crate::py_worker::PYJS_INIT,
        )
        .unwrap();
        let verdict = dir.join("verdict.json");
        let check = |bump: &str| {
            std::fs::write(
                stage.join("scalar_py/port.py"),
                format!("def bump(x): return {bump}\ndef echo(x): return x\n"),
            )
            .unwrap();
            worker_replay(&stage, &script, &sigs, &cases, &verdict).unwrap();
            crate::harness::read_result(&dir, &verdict, "C scalar worker").unwrap()
        };
        let good = check("(x + 1) & 0xffffffff");
        assert_eq!(
            (good.total, good.passed, good.not_rerun),
            (4, 4, 0),
            "{good:?}"
        );
        let overflow = check("x + 1");
        assert_eq!((overflow.passed, overflow.failed), (3, 1));
        assert_eq!(overflow.mismatches[0]["expected"]["ok"], 0);
        assert_eq!(overflow.mismatches[0]["actual"]["failure"], "bridge");
        let saturation = check("min(x + 1, 0xffffffff)");
        assert_eq!(saturation.mismatches[0]["actual"]["ok"], u32::MAX);
        assert_eq!(std::fs::read(&cases).unwrap(), before);
        let _ = std::fs::remove_dir_all(stage);
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(root);
    }
}
