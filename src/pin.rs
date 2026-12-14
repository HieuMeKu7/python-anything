//! Pinned clock and random numbers (`record --pin-clock`), so units that read them can be
//! recorded and diffed.
//!
//! The setting lives in `pinned.json` next to the recording. While it is there, `record`, `diff`,
//! `fuzz` and `gate` start the original and the port with `PYTHON_ANYTHING_NOW_MS`,
//! `PYTHON_ANYTHING_SEED` and `TZ=UTC`. The JS and Python drivers replace the clock (`Date.now()`,
//! `new Date()`; `time.time`, `datetime.now`) with that instant and the random numbers
//! (`Math.random`; the `random` module) with mulberry32 from that seed. Before each case they
//! restart the generator and set `PYTHON_ANYTHING_CASE`, so a case's numbers do not depend on the
//! cases before it. The port reproduces both with the helper in [`HELPER`].

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::bridge::{Kind, Manifest};
use crate::lang::Lang;

pub const FILE: &str = "pinned.json";
pub const NOW_MS: &str = "PYTHON_ANYTHING_NOW_MS";
pub const SEED: &str = "PYTHON_ANYTHING_SEED";
pub const CASE: &str = "PYTHON_ANYTHING_CASE";
/// Where `record --pin-clock` writes the port's helper (`mod pinned;` in `port.rs`).
pub const HELPER: &str = "src/port/pinned.rs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// Milliseconds since the Unix epoch that every clock read returns.
    pub now_ms: i64,
    /// The mulberry32 seed every case starts from.
    pub seed: u32,
}

impl Default for Pin {
    fn default() -> Self {
        Self {
            now_ms: 1_700_000_000_000,
            seed: 1,
        }
    }
}

/// Whether pinning reaches this crate's original and port: the Node and Python drivers, with a
/// native port that can read environment variables.
pub fn supported(m: &Manifest) -> bool {
    match m.language {
        Lang::Python => m.kind == Kind::Pyo3,
        Lang::Ts => matches!(m.kind, Kind::Napi | Kind::PyWorker),
        _ => false,
    }
}

/// The crate's pinned values, if it records with a pinned clock.
///
/// Only a crate without `pinned.json` is not pinned: a file that is there and cannot be read is
/// an error. Read as absent, `record`, `diff` and `fuzz` started the original and the port
/// unpinned without saying so (every clock and random read in the recording went to the real
/// ones), and [`set`] wrote the default over the `now_ms` and `seed` it could not read.
pub fn load(crate_dir: &Path) -> Result<Option<Pin>> {
    let path = crate_dir.join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => bail!(
            "{} is not UTF-8 (UTF-16 from PowerShell?): save it as UTF-8",
            path.display()
        ),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    serde_json::from_str(&text)
        .map(Some)
        .with_context(|| format!("reading {} (`now_ms`, `seed`)", path.display()))
}

/// Turns pinning on (keeping values already chosen) or off. Turning it on writes the port's
/// helper when the crate has none yet, and returns its path then.
pub fn set(crate_dir: &Path, on: bool) -> Result<Option<PathBuf>> {
    set_as(crate_dir, on, "--pin-clock")
}

/// `set`, naming the option as the caller spells it: `--pin-clock` on the command line,
/// `pin_clock` for the MCP tool.
pub fn set_as(crate_dir: &Path, on: bool, flag: &str) -> Result<Option<PathBuf>> {
    let path = crate_dir.join(FILE);
    if !on {
        if path.exists() {
            std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
        }
        return Ok(None);
    }
    let manifest = Manifest::load(crate_dir)?;
    if !supported(&manifest) {
        let label = manifest.kind.label();
        let bridge = match manifest.kind {
            Kind::CAbi | Kind::Ffi | Kind::PyWorker => label.to_owned(),
            Kind::Napi | Kind::Wasm | Kind::Pyo3 => format!("the {label}"),
        };
        bail!(
            "`{flag}` covers TS/JS units with the napi or py-worker bridge and Python units; this crate is {} with {} bridge",
            manifest.language.name(),
            bridge
        );
    }
    let pin = load(crate_dir)?.unwrap_or_default();
    write_whole(&path, &(serde_json::to_string_pretty(&pin)? + "\n"))
        .with_context(|| format!("writing {}", path.display()))?;
    let (helper, source) = if manifest.kind == Kind::PyWorker {
        (
            crate_dir
                .join(crate::py_worker::package(&manifest))
                .join("pinned.py"),
            include_str!("py_worker/pinned.py"),
        )
    } else {
        (crate_dir.join(HELPER), HELPER_RS)
    };
    if helper.exists() {
        return Ok(None);
    }
    std::fs::create_dir_all(helper.parent().unwrap_or(crate_dir))?;
    write_whole(&helper, source).with_context(|| format!("writing {}", helper.display()))?;
    Ok(Some(helper))
}

/// `path` holding all of `text` or still holding what it had.
///
/// Writing in place empties the file first: a run stopped between that and the write (Ctrl-C, a
/// CI timeout, a full disk) leaves an empty `pinned.json`, and every command that reads the
/// crate then fails on it — `record --pin-clock` included, since it reads the setting before it
/// writes one. The copy is renamed over `path` instead, as `record` writes the recording.
fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.{seq}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
}

/// Sets the pinned environment on a driver command, or clears it when the crate is not pinned,
/// so a variable left in the caller's shell cannot change a recording.
pub fn apply(cmd: &mut Command, crate_dir: &Path) -> Result<()> {
    match load(crate_dir)? {
        Some(pin) => {
            cmd.env(NOW_MS, pin.now_ms.to_string())
                .env(SEED, pin.seed.to_string())
                .env("TZ", "UTC")
                .env_remove(CASE);
        }
        None => {
            cmd.env_remove(NOW_MS).env_remove(SEED).env_remove(CASE);
        }
    }
    Ok(())
}

/// Installed in the Node record and diff scripts after the codec: a fixed `Date` and a seeded
/// `Math.random` when `PYTHON_ANYTHING_NOW_MS` is set, and `pinCase(index)` to call before each case.
pub const PIN_JS: &str = r#"
const pinCase = (() => {
  const now = process.env.PYTHON_ANYTHING_NOW_MS
  if (now === undefined) return () => {}
  const nowMs = Number(now)
  const seed = Number(process.env.PYTHON_ANYTHING_SEED ?? 0) >>> 0
  let state = seed
  const RealDate = Date
  class PinnedDate extends RealDate {
    constructor(...args) { super(...(args.length === 0 ? [nowMs] : args)) }
    static now() { return nowMs }
    static [Symbol.hasInstance](v) { return v instanceof RealDate }
  }
  globalThis.Date = new Proxy(PinnedDate, { apply: () => new RealDate(nowMs).toString() })
  Math.random = () => {
    state = (state + 0x6D2B79F5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  return (index) => {
    state = seed
    process.env.PYTHON_ANYTHING_CASE = String(index)
  }
})()
"#;

/// The port's side: `src/port/pinned.rs`, declared with `mod pinned;` in `port.rs`.
pub const HELPER_RS: &str = r#"//! The clock and random numbers the original saw while python-anything recorded it.
//!
//! Written by `python-anything record --pin-clock`. Declare it with `mod pinned;` in `port.rs`,
//! then call `pinned::now_ms()` where the original reads the clock and `pinned::random()` where
//! it draws a random number. While `record`, `diff`, `fuzz` and `gate` run, the clock is fixed at
//! `PYTHON_ANYTHING_NOW_MS` (time zone UTC) and the numbers come from mulberry32 seeded with
//! `PYTHON_ANYTHING_SEED`, restarted at every case (the drivers change `PYTHON_ANYTHING_CASE` between
//! cases). Without those variables (in production) the real clock and a clock seed are used.
//!
//! The generator, as the drivers run it, on wrapping `u32` arithmetic:
//!
//! ```text
//! state = state + 0x6D2B79F5
//! t = (state ^ (state >> 15)) * (state | 1)
//! t = t ^ (t + (t ^ (t >> 7)) * (t | 61))
//! next_u32 = t ^ (t >> 14)
//! ```
//!
//! JS `Math.random()` and Python `random.random()` are `next_u32() / 2^32`. Python's
//! `getrandbits(k)` is `next_u32() >> (32 - k)` up to 32 bits and fills wider values 32 bits at a
//! time from the low end; `randint`, `choice`, `shuffle` and the other `random` functions are
//! CPython's own on top of those two, drawing indexes with `randbelow`. `random.seed()` does
//! nothing while pinned. `Date.now()`, `new Date()` and `Date()` read `now_ms()`; `time.time()`,
//! `datetime.now()`, `datetime.utcnow()` and `date.today()` read `now_secs()`.

#![allow(dead_code)]

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

thread_local! {
    static STATE: Cell<(Option<u64>, u32, bool)> = const { Cell::new((None, 0, false)) };
}

fn var<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

fn real_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Milliseconds since the Unix epoch, like JS `Date.now()`.
pub fn now_ms() -> f64 {
    var::<i64>("PYTHON_ANYTHING_NOW_MS").map_or_else(|| real_ms().floor(), |ms| ms as f64)
}

/// Seconds since the Unix epoch, like Python `time.time()`.
pub fn now_secs() -> f64 {
    var::<i64>("PYTHON_ANYTHING_NOW_MS").map_or_else(|| real_ms() / 1000.0, |ms| ms as f64 / 1000.0)
}

/// The next 32 random bits.
pub fn next_u32() -> u32 {
    let seed = var::<u32>("PYTHON_ANYTHING_SEED");
    let case = var::<u64>("PYTHON_ANYTHING_CASE");
    STATE.with(|cell| {
        let (last_case, mut state, started) = cell.get();
        if !started || (seed.is_some() && case != last_case) {
            state = seed.unwrap_or_else(|| real_ms().to_bits() as u32);
        }
        state = state.wrapping_add(0x6D2B_79F5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(state | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        cell.set((case, state, true));
        t ^ (t >> 14)
    })
}

/// A float in `[0, 1)`, like JS `Math.random()` and Python `random.random()`.
pub fn random() -> f64 {
    f64::from(next_u32()) / 4_294_967_296.0
}

/// Python's `random.getrandbits(k)`, for `k` up to 64.
pub fn getrandbits(k: u32) -> u64 {
    assert!(k <= 64, "getrandbits takes at most 64 bits here");
    match k {
        0 => 0,
        1..=32 => u64::from(next_u32() >> (32 - k)),
        _ => {
            let low = u64::from(next_u32());
            low | (u64::from(next_u32() >> (64 - k)) << 32)
        }
    }
}

/// CPython's `Random._randbelow(n)`: an integer in `[0, n)`, as `randint`, `randrange`,
/// `choice` and `shuffle` draw them.
pub fn randbelow(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let k = 64 - n.leading_zeros();
    loop {
        let r = getrandbits(k);
        if r < n {
            return r;
        }
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn mulberry32(seed: u32, n: usize) -> Vec<u32> {
        let mut state = seed;
        (0..n)
            .map(|_| {
                state = state.wrapping_add(0x6D2B_79F5);
                let mut t = (state ^ (state >> 15)).wrapping_mul(state | 1);
                t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
                t ^ (t >> 14)
            })
            .collect()
    }

    #[test]
    fn the_js_generator_is_mulberry32_and_restarts_per_case() {
        if std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        let script = format!(
            "{PIN_JS}\npinCase(0)\nconst a = [Math.random(), Math.random(), Math.random()]\n\
             pinCase(1)\nconst b = Math.random()\n\
             console.log(JSON.stringify({{ a: a.map(x => x * 4294967296), b: b * 4294967296, \
             now: Date.now(), date: new Date().getTime(), iso: new Date(0).toISOString(), \
             s: typeof Date(), inst: new Date() instanceof Date, \
             case: process.env.PYTHON_ANYTHING_CASE }}))"
        );
        let out = std::process::Command::new("node")
            .args(["--input-type=module", "-e", &script])
            .env(NOW_MS, "1700000000000")
            .env(SEED, "7")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let want = mulberry32(7, 3);
        let got: Vec<u64> = v["a"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap() as u64)
            .collect();
        assert_eq!(got, want.iter().map(|&x| u64::from(x)).collect::<Vec<_>>());
        assert_eq!(v["b"].as_f64().unwrap() as u32, want[0]);
        assert_eq!(v["now"], 1_700_000_000_000_i64);
        assert_eq!(v["date"], 1_700_000_000_000_i64);
        assert_eq!(v["iso"], "1970-01-01T00:00:00.000Z");
        assert_eq!(v["s"], "string");
        assert_eq!(v["inst"], true);
        assert_eq!(v["case"], "1");
    }

    /// A crate folder with a manifest that pinning supports and no setting yet.
    fn crate_dir(tag: &str) -> PathBuf {
        let dir = crate::app::temp_dir(tag).unwrap();
        std::fs::write(
            dir.join(crate::bridge::MANIFEST),
            r#"{"schema":"python-anything/bridge@1","root":".","unit":"slow.py",
                "language":"python","kind":"pyo3","crate_name":"slow_rs","exports":[]}"#,
        )
        .unwrap();
        dir
    }

    /// A `pinned.json` that is there but cannot be read is not a crate without one: read as
    /// absent, `record` pinned nothing (the cases came from the real clock) and
    /// `record --pin-clock` wrote the default over the values it could not read.
    #[test]
    fn a_pinned_file_that_cannot_be_read_is_an_error_not_a_crate_without_one() {
        let dir = crate_dir("pin-unreadable");
        let path = dir.join(FILE);
        // A Windows editor's default: the same JSON, UTF-16 with its BOM, which is not text to
        // `read_to_string` (without the BOM the NULs are valid UTF-8 and the parse below refuses).
        let mut utf16: Vec<u8> = vec![0xFF, 0xFE];
        utf16.extend(
            "{\"now_ms\": 1111111111111, \"seed\": 4242}\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        std::fs::write(&path, &utf16).unwrap();
        assert!(
            matches!(
                std::fs::read_to_string(&path),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData
            ),
            "the file this test writes must be one `read_to_string` refuses"
        );

        let read = load(&dir);
        let reset = set(&dir, true);
        let after = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        let error = read
            .expect_err("a `pinned.json` it could not read was read as no `pinned.json`")
            .to_string();
        assert_eq!(
            error,
            format!(
                "{} is not UTF-8 (UTF-16 from PowerShell?): save it as UTF-8",
                path.display()
            )
        );
        assert!(
            reset.is_err(),
            "`--pin-clock` rewrote the setting it could not read"
        );
        assert_eq!(after, utf16, "the values it could not read were kept");
    }

    /// The same for a file this process may not read.
    #[cfg(unix)]
    #[test]
    fn a_pinned_file_the_process_cannot_read_is_an_error() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = crate_dir("pin-unreadable-mode");
        let path = dir.join(FILE);
        std::fs::write(&path, "{\"now_ms\": 1, \"seed\": 2}\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read_to_string(&path).is_ok() {
            // root reads it anyway: there is no unreadable file to test with here.
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let read = load(&dir);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            read.is_err(),
            "a `pinned.json` the process cannot read was read as no `pinned.json`"
        );
    }

    /// A run stopped between emptying `pinned.json` and writing it (Ctrl-C, a CI timeout, a full
    /// disk) must not leave a setting every command then fails on. `ulimit -f 0` stops the write
    /// the way a killed run does: the file is created, then nothing can be written to it.
    #[cfg(unix)]
    #[test]
    fn a_run_stopped_mid_write_keeps_the_setting_it_had() {
        // The other half: this test, run by the shell below with the folder to write.
        if let Some(dir) = std::env::var_os("RA_PIN_WRITE_INTO") {
            let _ = set(Path::new(&dir), true);
            return;
        }
        let dir = crate_dir("pin-stopped");
        set(&dir, true).unwrap();
        let before = std::fs::read_to_string(dir.join(FILE)).unwrap();
        let stopped = Command::new("sh")
            .args([
                "-c",
                "ulimit -f 0; exec \"$0\" --exact pin::tests::a_run_stopped_mid_write_keeps_the_setting_it_had",
            ])
            .arg(std::env::current_exe().unwrap())
            .env("RA_PIN_WRITE_INTO", &dir)
            .output()
            .unwrap();
        assert!(
            !stopped.status.success(),
            "the shell did not stop the run (ulimit -f 0): {stopped:?}"
        );
        let after = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
        let still = load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            after, before,
            "the setting was left half written (stopped run: {stopped:?})"
        );
        assert_eq!(
            still.unwrap(),
            Some(Pin::default()),
            "the setting still reads"
        );
    }
}
