//! JS bindings for `projects/rust-adapter/src/maskito.ts`: generated from the signatures in `port.rs` by python-anything.
//! Regenerate with `python-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

/// Batches allocate on all cores at once; mimalloc keeps that from serializing.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `transform`.
#[napi(js_name = "transform")]
pub fn transform(spec: String, value: String) -> napi::Result<napi::bindgen_prelude::Uint16Array> {
    run(move || {
        let spec = crate::js::from_json(&spec)?;
        let out = port::transform(spec, value)?;
        Ok(napi::bindgen_prelude::Uint16Array::new(out))
    })
}

/// `transformState`.
#[napi(js_name = "transformState")]
pub fn transform_state(spec: String, value: String, from: f64, to: f64) -> napi::Result<String> {
    run(move || {
        let spec = crate::js::from_json(&spec)?;
        let out = port::transform_state(spec, value, from, to)?;
        crate::js::to_json(&out)
    })
}

/// `transformEach`.
#[napi(js_name = "transformEach")]
pub fn transform_each(spec: String, values: Vec<String>) -> napi::Result<String> {
    run(move || {
        let spec = crate::js::from_json(&spec)?;
        let out = port::transform_each(spec, values)?;
        crate::js::to_json(&out)
    })
}

/// `parseNumber`.
#[napi(js_name = "parseNumber")]
pub fn parse_number(value: String, params: String) -> napi::Result<f64> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::parse_number(value, params)?;
        Ok(out)
    })
}

/// `parseNumberBigint`.
#[napi(js_name = "parseNumberBigint")]
pub fn parse_number_bigint(value: String, params: String) -> napi::Result<String> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::parse_number_bigint(value, params)?;
        crate::js::to_json(&out)
    })
}

/// `stringifyNumber`.
#[napi(js_name = "stringifyNumber")]
pub fn stringify_number(
    value: String,
    params: String,
) -> napi::Result<napi::bindgen_prelude::Uint16Array> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let params = crate::js::from_json(&params)?;
        let out = port::stringify_number(value, params)?;
        Ok(napi::bindgen_prelude::Uint16Array::new(out))
    })
}

/// `parseDate`.
#[napi(js_name = "parseDate")]
pub fn parse_date(value: String, params: String) -> napi::Result<String> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::parse_date(value, params)?;
        crate::js::to_json(&out)
    })
}

/// `stringifyDate`.
#[napi(js_name = "stringifyDate")]
pub fn stringify_date(
    date: String,
    params: String,
) -> napi::Result<napi::bindgen_prelude::Uint16Array> {
    run(move || {
        let date = crate::js::from_json(&date)?;
        let params = crate::js::from_json(&params)?;
        let out = port::stringify_date(date, params)?;
        Ok(napi::bindgen_prelude::Uint16Array::new(out))
    })
}

/// `parseTime`.
#[napi(js_name = "parseTime")]
pub fn parse_time(value: String, params: String) -> napi::Result<f64> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::parse_time(value, params)?;
        Ok(out)
    })
}

/// `stringifyTime`.
#[napi(js_name = "stringifyTime")]
pub fn stringify_time(
    milliseconds: f64,
    params: String,
) -> napi::Result<napi::bindgen_prelude::Uint16Array> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::stringify_time(milliseconds, params)?;
        Ok(napi::bindgen_prelude::Uint16Array::new(out))
    })
}

/// `parseDateTime`.
#[napi(js_name = "parseDateTime")]
pub fn parse_date_time(value: String, params: String) -> napi::Result<String> {
    run(move || {
        let params = crate::js::from_json(&params)?;
        let out = port::parse_date_time(value, params)?;
        crate::js::to_json(&out)
    })
}

/// `stringifyDateTime`.
#[napi(js_name = "stringifyDateTime")]
pub fn stringify_date_time(
    date: String,
    params: String,
) -> napi::Result<napi::bindgen_prelude::Uint16Array> {
    run(move || {
        let date = crate::js::from_json(&date)?;
        let params = crate::js::from_json(&params)?;
        let out = port::stringify_date_time(date, params)?;
        Ok(napi::bindgen_prelude::Uint16Array::new(out))
    })
}

/// Code-unit strings joined into one JS string (lone surrogates kept), with the end offset of each.
#[napi(object)]
pub struct JoinedUnits {
    pub text: napi::bindgen_prelude::Utf16String,
    pub ends: napi::bindgen_prelude::Uint32Array,
}

fn joined_units(out: Vec<Vec<u16>>) -> JoinedUnits {
    let mut text = Vec::with_capacity(out.iter().map(Vec::len).sum());
    let mut ends = Vec::with_capacity(out.len());
    for s in &out {
        text.extend_from_slice(s);
        ends.push(u32::try_from(text.len()).unwrap_or(u32::MAX));
    }
    JoinedUnits {
        text: napi::bindgen_prelude::Utf16String::from(text),
        ends: napi::bindgen_prelude::Uint32Array::new(ends),
    }
}

/// Splits `text` at UTF-16 end offsets. A lone surrogate arrived as U+FFFD, one unit as before.
fn split_joined(text: &str, ends: &[u32]) -> Vec<String> {
    let ascii = text.is_ascii()
        && ends.last().is_none_or(|&e| e as usize == text.len())
        && ends.windows(2).all(|w| w[0] <= w[1]);
    let mut out = Vec::with_capacity(ends.len());
    if ascii {
        let mut from = 0;
        for &e in ends {
            out.push(text[from..e as usize].to_string());
            from = e as usize;
        }
        return out;
    }
    let mut chars = text.chars();
    let mut unit = 0usize;
    for &e in ends {
        let mut s = String::new();
        while unit < e as usize {
            let Some(c) = chars.next() else { break };
            unit += c.len_utf16();
            s.push(c);
        }
        out.push(s);
    }
    out
}

/// `transform` over many `value` values kept in Rust: `run` maps them all in one call, on all cores.
#[napi(js_name = "TransformBatch")]
pub struct TransformBatch {
    inner: port::TransformIndex,
}

#[napi]
impl TransformBatch {
    #[napi(constructor)]
    pub fn new(items: Vec<String>) -> Self {
        Self {
            inner: port::TransformIndex::new(items),
        }
    }

    /// `new` for items sent as one joined string and their UTF-16 end offsets.
    #[napi(factory, js_name = "fromJoined")]
    pub fn from_joined(text: String, ends: napi::bindgen_prelude::Uint32Array) -> Self {
        Self {
            inner: port::TransformIndex::new(split_joined(&text, &ends)),
        }
    }

    /// The result for every item, in order.
    #[napi]
    pub fn run(&self, spec: String) -> napi::Result<Vec<napi::bindgen_prelude::Utf16String>> {
        let out = run(|| {
            let spec: serde_json::Value = crate::js::from_json(&spec)?;
            self.inner.run(spec)
        })?;
        Ok(out
            .into_iter()
            .map(napi::bindgen_prelude::Utf16String::from)
            .collect())
    }

    /// `run` with the results joined into one string of code units and their end offsets.
    #[napi(js_name = "runJoined")]
    pub fn run_joined(&self, spec: String) -> napi::Result<JoinedUnits> {
        let out = run(|| {
            let spec: serde_json::Value = crate::js::from_json(&spec)?;
            self.inner.run(spec)
        })?;
        Ok(joined_units(out))
    }
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "pythonAnythingWireInit")]
pub fn python_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "pythonAnythingWireFlush")]
pub fn python_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `pythonAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "python-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;

/// `transform` over the binary wire.
#[napi(js_name = "transformWire")]
pub fn transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let spec: serde_json::Value = wire::read_value(r, &S_TRANSFORM_0)?;
        let value: String = r.string16()?;
        let out = &port::transform(spec, value)?;
        w.units(out);
        Ok(())
    })
}

static S_TRANSFORM_STATE_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_STATE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("value", wire::Schema::Str16),
    ("selection", wire::Schema::Dyn),
]);

/// `transformState` over the binary wire.
#[napi(js_name = "transformStateWire")]
pub fn transform_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let spec: serde_json::Value = wire::read_value(r, &S_TRANSFORM_STATE_0)?;
        let value: String = r.string16()?;
        let from: f64 = r.f64()?;
        let to: f64 = r.f64()?;
        let out = &port::transform_state(spec, value, from, to)?;
        wire::write_value(w, out, &S_TRANSFORM_STATE_OUT)?;
        Ok(())
    })
}

static S_TRANSFORM_EACH_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_EACH_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Str16);

/// `transformEach` over the binary wire.
#[napi(js_name = "transformEachWire")]
pub fn transform_each_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let spec: serde_json::Value = wire::read_value(r, &S_TRANSFORM_EACH_0)?;
        let values: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::transform_each(spec, values)?;
        wire::write_value(w, out, &S_TRANSFORM_EACH_OUT)?;
        Ok(())
    })
}

static S_PARSE_NUMBER_1: wire::Schema = wire::Schema::Dyn;

/// `parseNumber` over the binary wire.
#[napi(js_name = "parseNumberWire")]
pub fn parse_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let params: serde_json::Value = wire::read_value(r, &S_PARSE_NUMBER_1)?;
        let out = &port::parse_number(value, params)?;
        w.f64(*out);
        Ok(())
    })
}

static S_PARSE_NUMBER_BIGINT_1: wire::Schema = wire::Schema::Dyn;

/// `parseNumberBigint` over the binary wire.
#[napi(js_name = "parseNumberBigintWire")]
pub fn parse_number_bigint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let params: serde_json::Value = wire::read_value(r, &S_PARSE_NUMBER_BIGINT_1)?;
        let out = &port::parse_number_bigint(value, params)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_STRINGIFY_NUMBER_0: wire::Schema = wire::Schema::Dyn;
static S_STRINGIFY_NUMBER_1: wire::Schema = wire::Schema::Dyn;

/// `stringifyNumber` over the binary wire.
#[napi(js_name = "stringifyNumberWire")]
pub fn stringify_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_STRINGIFY_NUMBER_0)?;
        let params: serde_json::Value = wire::read_value(r, &S_STRINGIFY_NUMBER_1)?;
        let out = &port::stringify_number(value, params)?;
        w.units(out);
        Ok(())
    })
}

static S_PARSE_DATE_1: wire::Schema = wire::Schema::Dyn;

/// `parseDate` over the binary wire.
#[napi(js_name = "parseDateWire")]
pub fn parse_date_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let params: serde_json::Value = wire::read_value(r, &S_PARSE_DATE_1)?;
        let out = &port::parse_date(value, params)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_STRINGIFY_DATE_0: wire::Schema = wire::Schema::Dyn;
static S_STRINGIFY_DATE_1: wire::Schema = wire::Schema::Dyn;

/// `stringifyDate` over the binary wire.
#[napi(js_name = "stringifyDateWire")]
pub fn stringify_date_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let date: serde_json::Value = wire::read_value(r, &S_STRINGIFY_DATE_0)?;
        let params: serde_json::Value = wire::read_value(r, &S_STRINGIFY_DATE_1)?;
        let out = &port::stringify_date(date, params)?;
        w.units(out);
        Ok(())
    })
}

static S_PARSE_TIME_1: wire::Schema = wire::Schema::Dyn;

/// `parseTime` over the binary wire.
#[napi(js_name = "parseTimeWire")]
pub fn parse_time_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let params: serde_json::Value = wire::read_value(r, &S_PARSE_TIME_1)?;
        let out = &port::parse_time(value, params)?;
        w.f64(*out);
        Ok(())
    })
}

static S_STRINGIFY_TIME_1: wire::Schema = wire::Schema::Dyn;

/// `stringifyTime` over the binary wire.
#[napi(js_name = "stringifyTimeWire")]
pub fn stringify_time_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let milliseconds: f64 = r.f64()?;
        let params: serde_json::Value = wire::read_value(r, &S_STRINGIFY_TIME_1)?;
        let out = &port::stringify_time(milliseconds, params)?;
        w.units(out);
        Ok(())
    })
}

static S_PARSE_DATE_TIME_1: wire::Schema = wire::Schema::Dyn;

/// `parseDateTime` over the binary wire.
#[napi(js_name = "parseDateTimeWire")]
pub fn parse_date_time_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let params: serde_json::Value = wire::read_value(r, &S_PARSE_DATE_TIME_1)?;
        let out = &port::parse_date_time(value, params)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_STRINGIFY_DATE_TIME_0: wire::Schema = wire::Schema::Dyn;
static S_STRINGIFY_DATE_TIME_1: wire::Schema = wire::Schema::Dyn;

/// `stringifyDateTime` over the binary wire.
#[napi(js_name = "stringifyDateTimeWire")]
pub fn stringify_date_time_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let date: serde_json::Value = wire::read_value(r, &S_STRINGIFY_DATE_TIME_0)?;
        let params: serde_json::Value = wire::read_value(r, &S_STRINGIFY_DATE_TIME_1)?;
        let out = &port::stringify_date_time(date, params)?;
        w.units(out);
        Ok(())
    })
}
