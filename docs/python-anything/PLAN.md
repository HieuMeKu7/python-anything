# python-anything: plan for the fork

Status: M1, M2 and M3 done (see HANDOFF.md at the repository root for progress).
Read against: `erkamyaman/rust-anything` at `bce03024` (2026-12-13), version 5.3.1.

## 1. Goal

python-anything is rust-anything with one thing swapped: every port is written in pure Python
instead of Rust. The loop stays the same: record what the original does, port one unit, diff the
port against the recording, gate it, switch callers over. The tool itself stays in Rust.

Why people port to Python is different from why they port to Rust. They want to drop a runtime
(Node, Ruby, PHP, PowerShell, the JVM), get code that more people can read and maintain, or merge
a service into an existing Python codebase. Speed is not the reason. So every feature that exists
to make the port faster (profiling hot paths, batching, binary wires, allocators) is postponed. An optional
slowdown budget checks regressions without using speed to rank what to port.

Out of scope for v1: packaging to PyPI and Android. Windows CI covers the TS/JS and
opt-in Python workers, the supported Ruby, PHP, PowerShell, Go, Java, Kotlin, C#, C and Swift
signatures, and the Python whole-app CLI and HTTP paths through lift. This does not extend
native Rust backends or enable automatic switching for M7 ports.

## 2. How to read the labels

| Label | Meaning |
| --- | --- |
| KEEP | Works for a Python target as it is. No change beyond what a global rename touches. |
| RENAME | Only names change: the binary, folder and file names, env vars, help text, and internal identifiers that say Rust. Logic stays. |
| RETARGET | The logic is about the Rust side and has to be rewritten for Python. Section 6 says what the Python version does. A file marked RETARGET is often mostly kept: the note says which part changes. |
| LATER | Not needed for the first releases. Leave it compiling but unreachable from the CLI (hide the command, keep the code), and decide later whether to retarget or delete it. |

Rename rule (D7 below): the fork does not track upstream, so the rename is full. User-facing
names and internal ones both change wherever they say Rust (`port_rs()` becomes `port_py()`,
`rust_checks()` becomes `python_checks()`, `RustScanner` goes with the code it scans). Names that
are not about the target (`Manifest`, `harness.rs`, `mismatch.rs`) stay.

## 3. Key design decisions

These came out of reading `harness.rs`, `codegen.rs`, `codegen_ffi.rs` and `harness_py.rs`. Each
one changes how the rest of the plan reads, so they come first.

**D1. Verify in the source language, through a wrapper, as today.** In rust-anything, `diff` for a
TS unit runs the existing Node driver (`CODEC_JS`, `ERROR_JS`, `POST_JS`, `DIFF_JS` in
`harness.rs`) against `index.cjs`, the generated wrapper that loads the Rust module. The comparator,
the value codec, error-class matching, post-call state (`args_after`, `stdout`) and mismatch
grouping all live in those drivers. python-anything keeps those drivers and swaps what
`index.cjs` calls: a Python worker instead of a `.node` file. This is the single biggest
reuse in the plan. The alternative (a Python driver that reads JS recordings and compares them in
Python) would need a second JS-semantics comparator and is rejected.

Kept is not frozen. The review of 2026-12-13 found that the inherited drivers dropped what tells
some wrong ports apart (class steps' effects, array holes, a result that is one of its arguments),
and a gap in the shared driver becomes a gap in every Python port. So the drivers are a contract
with its own regression suite: every bridge feature and every driver change comes with a
negative test, a planted wrong port that `diff` or `gate` has to refuse
(`tests/py_worker_review.rs` holds the first ones). M3.5 versions the contract.

**D2. The bridge is a JSON-lines pipe to a long-lived Python worker.** This grew out of the legacy protocol
`codegen_ffi.rs` used for Go, Ruby and Java (`{"ok": v}`, `{"error": "Class: message"}`,
`{"panic": msg}`), moved from a C ABI call into a pipe. Values cross in the recording codec's
markers (`$undefined`, `$num`, `$utf16`, `$bigint`, `$map`, `$set`, `$date`, `$regexp`, `$bytes`,
`$buffer`, `$typed`, `$object`), so the wrapper can embed `CODEC_JS` as it is. Requests:
`{"id", "fn", "args"}`; classes: `{"id", "new", "class", "args"}` returning a handle and
`{"id", "call", "handle", "method", "args"}`. Replies add `args_after` and `stdout` when the
function changed an argument or printed, as `bind_effects` does for napi today. New bridge kind:
`Kind::PyWorker` (serde name `"py-worker"`, label "a Python worker"). Protocol 4 keeps
worker failures (`error` with `failure`) distinct from intentional application exceptions
(`error` only). A typed failure never passes as a matching exception. Old untagged
crash markers remain readable; callers do not infer a crash from a tagged application error.

**D3. Calls stay synchronous for JS callers.** Callers of a sync TS function expect a sync result.
On Windows, Linux and macOS, the protocol 5 TS/JS loader delegates Python standard I/O to
a Node worker thread. Calls stay serial and share one Python process so class handles survive.
Async exports still return Promises. The worker keeps the typed failures from protocol 4.
The older TS/JS loaders (protocols 2–4) require Unix FIFOs until `refresh`. Rebuild, diff
and gate after refreshing. The other M7 adapters retain protocol 4.

**D4. The value mapping (TS/JS source to Python port).** One table, used by stub generation, the
worker's decoder and the docs. It replaces `docs/types.md`'s Rust column for the Python target.

| JS value | Python in the port | Notes |
| --- | --- | --- |
| `string` | `str` | Python counts code points, JS counts UTF-16 units: `"😀".length` is 2. Lone surrogates (`$utf16`) decode to a `str` holding surrogate code points. The port uses `pyjs` helpers (`length`, `slice`, `index_of`, `char_code_at`) where offsets matter. |
| `number` | `int` or `float` | JSON integers decode to `int`, others to `float`; `$num` gives `nan`, `inf`, `-0.0`. On the way back both become a JS number, which is what JS would see. Risks: `str(1.0)` is `"1.0"`, JS prints `"1"`; Python ints do not overflow at 2^53; `%` and `//` floor while JS truncates. |
| `boolean` | `bool` | |
| `null` | `None` | |
| `undefined` | `pyjs.UNDEFINED` | A sentinel, so `null` and `undefined` stay apart. |
| `bigint` | `pyjs.BigInt` | A subclass of `int`, so `1n` and `1` stay apart on the way back. |
| array | `list` | An array with holes is refused by the wrapper by name (`$hole` in recordings), not read as `null`. |
| plain object | `dict` | Python keeps insertion order. JS puts integer-like keys first: the worker's encoder reorders them, so the port need not care. |
| `Map` | `pyjs.JSMap` | Keys compare by SameValueZero, as in JS: `true`, `1` and `1n` are three keys, `NaN` is one, an object key is matched by identity. A plain `dict` cannot hold that. |
| `Set` | `pyjs.JSSet` (ordered) | Same keys as `JSMap`. Python's `set` has no order and is refused on the way back. |
| `Date` | `pyjs.JSDate` | Clipped Unix milliseconds or NaN. `get_time()`, `set_time(ms)`, `to_iso_string()` (raises `pyjs.RangeError` if invalid). Calendar getters such as `get_month()` use the worker's local timezone; pass `utc=True` for UTC. Only canonical ISO wire dates are parsed. |
| `RegExp` | `pyjs.RegExp` | `test(text)`, `exec(text)` (list of captures including the full match, or `None`), `source`, `flags`, numeric `last_index` in UTF-16 units. State crosses back even on a failed sticky/global match. See the subset below. |
| `Uint8Array` / `Buffer` | `bytearray` / `pyjs.Buffer` | Distinct from other views. |
| other typed arrays | `pyjs.TypedArray(kind, values)` | Fixed length, numeric indexing, `kind` such as `"Int16Array"`; use `pyjs.BigInt` for signed/unsigned 64-bit bigints. View bytes survive the worker including NaN payloads. Float16 needs Node support. `DataView` and shared backing-store identity are not carried. |
| top-level `Promise<T>` | `async def` returning the mapped `T` | The worker awaits a coroutine and JS gets a Promise (including rejections). Calls still use a synchronous, serial pipe, not concurrent or nonblocking I/O. |
| object identity | not kept | Every value crosses as a copy. A result that is one of the original's arguments, holds one, or holds one object twice is recorded (`returns_arg`, `shares`) and a port's copies fail `diff`. The wrapper refuses two arguments that are one object, and a value that holds itself. |
| `Error` thrown | `raise pyjs.TypeError(...)` etc. | The worker sends `"TypeError: message"`; the wrapper throws that JS class, as the napi glue does for `Err("TypeError: ...")`. |

**D5. Python floor and dependencies.** Python 3.10 or newer, stdlib only by default. A third-party
package is allowed only through the package table (section 6, `crates.rs`) or a decision entry,
the same way a crate is today. The `dependencies` check inspects all editable Python modules,
including lazy imports. It allows relative imports, the port's own package and the running
interpreter's standard library. A fixed dynamic import still needs the usual escape-hatch
explanation; a computed module name that cannot be checked is rejected.

For external imports, declare each distribution in `[project].dependencies` in `pyproject.toml`.
Only bare names and exact numeric `==` pins are currently supported. A distribution needs an
explicit `pypi` entry in the TS package table or a rationale such as
`[tool.python-anything.dependency-decisions]` with `example = "why the standard library is insufficient"`.
A declaration is not an install step: `gate` verifies distribution metadata, the import name's
unique provider and actual importability under the same `python -I -S` as the worker. A package
available only in normal site-packages (including a typical venv), an unused declaration,
a version mismatch or a missing dependency fails closed. No site directory or `PYTHONPATH`
is added, and no packages are downloaded. This checks direct imports, not a transitive lockfile
or a security sandbox.

**D6. The JS-semantics helpers ship as a small Python package, `pyjs`, copied into each port.**
`bridge` copies a pinned version into the port's package (`text_py/_pyjs/`) and records the
version, the protocol and a digest of each generated file in the manifest (`py_runtime`), so
a port has no dependencies and no install step. A newer `pyjs` reaches a port only through `refresh`, which says what changed; `gate` fails if the copy was edited by
hand. M6 verifies both file contents and manifest digests against source-controlled templates for
the exact protocol and pyjs release. Unknown versions fail closed, and unversioned ports are
compared only against current outputs. It is the Python
counterpart of `crates/js-compat` (strings as UTF-16, `String(n)`, `Math.round`, `Array.prototype.sort`
with a comparator, `Date`, the error kinds, the JSON markers). `src/js_number.rs` and
`src/js_sort.rs` are the reference implementations to port it from and test it against.

**D7. Names.** Binary `python-anything`; manifest `python-anything.json`; work folder
`.python-anything/`; env vars `PYTHON_ANYTHING_*` (for example `PYTHON_ANYTHING_PYTHON` picks the
interpreter, as `RUST_ANYTHING_PYTHON` does now); ports under `<repo>/python/<unit>-py/`; the
repository folder for rules, decisions and the audit log is `<repo>/python/` instead of `rust/`,
mirroring how rust-anything uses `rust/`. Known risk: a repository that already has its own
`python/` folder; `bridge` refuses to write into a `python/` folder it did not create and asks for
`--out`. The rename is full, internal names included (section 2).

**D8. Port layout for one unit.**

```
python/text-py/
  python-anything.json      manifest (kind: py-worker)
  pyproject.toml            name, requires-python >= 3.10, no dependencies
  text_py/__init__.py       re-exports the port
  text_py/port.py           typed stubs the agent fills in (raise NotImplementedError)
  text_py/_pyjs/            pinned copy of pyjs (D6), never hand-edited
  text_py/pinned.py         only with record --pin-clock
  bridge/worker.py          generated: decode, call, encode (never hand-edited)
  index.cjs                 generated: the original API in JS, each call sent to the worker
  tests/test_port.py        the agent's own tests
  cases.jsonl, recorded-from.json, known-diffs.jsonl, known-failures.txt, gate-settings.json
```

## 4. Commands

Every subcommand in `src/main.rs` (and `explain.rs`'s `brief` and `explain`).

| Command | Label | What happens to it |
| --- | --- | --- |
| `analyze` | RETARGET | Same units, graph and order; risks and scores re-weighted for Python; package fit instead of crate fit; bridge is always `py-worker`. |
| `analyze --whole-app` | LATER | Whole-app planning waits for the whole-app commands. |
| `bridge` | RETARGET | Writes `port.py` stubs, `worker.py`, `index.cjs` and `pyproject.toml` instead of a crate. `--kind`, `--batch`, `--allocator`, `--as-json` go (or LATER). `--keep`, `--force`, `--end-state` stay. |
| `refresh` | RETARGET | Regenerates `worker.py` and `index.cjs` from the signatures in `port.py` (read with tree-sitter-python, already a dependency) instead of `port.rs`. |
| `record` | KEEP | Records the original exactly as now. Only `--pin-clock` changes (it writes `pinned.py`, see `pin.rs`). |
| `cases` | KEEP | |
| `explore` | KEEP | |
| `build` | RETARGET | No compiler or per-port venv: the staged package has no third-party dependencies. Run the selected interpreter with `-I -S` as at replay, import the port and check the worker answers a ping. Avoid bytecode caches so fast edits cannot replay stale code. Revisit isolation if D5 adds dependencies. |
| `diff` | RETARGET | The Node driver is unchanged; it loads the new `index.cjs`. Only the "is it built" step and the native-file checks change. |
| `fuzz` | KEEP | Runs through the same driver once `diff` works. |
| `bench` | RETARGET | Compare TS/JS to its Python worker including the bridge. Check per-export limits in `gate-settings.json` and an optional one-run `--max-slowdown`. |
| `profile` | RETARGET | Rank TS/JS units by observed Node function calls in the original workload, not by time. Native timing stays behind `--timing`. |
| `profile --hotpath` | LATER | Rust-only tool (hotpath.rs). Likely deleted. |
| `go` | RETARGET | Without a workload, use `analyze.start_here`, record a Python unit and write TASK.md; only switch after diff and gate. An explicit workload selects the legacy native loop. |
| `enable` / `disable` | RETARGET | The marked block in the original files rebinds the unit's exports to `index.cjs` (the Python worker) instead of the `.node` module. |
| `shadow` | RETARGET | The drop-in module runs the original and the Python port side by side through the same wrapper. |
| `gate` | RETARGET | Rust checks replaced by Python ones (section 6, `gate.rs`); behavior, recording, held-out, known diffs and failures, budgets stay. |
| `selftest` | RETARGET | Plants wrong Python ports instead of wrong Rust ports. |
| `report` | RETARGET | No speedup line; card shows cases matched, fallback rate, on or off. |
| `clean` | RETARGET | Remove only validated entries from the tool-owned shared venv cache. `--dry-run` previews, `--json` reports. No path argument, `--force` or Cargo target cleanup. |
| `package` | RETARGET | Run gate and build one local pure-Python wheel from the port's `pyproject.toml`. No per-platform builds, downloads or publication. |
| `app record` / `app replay` / `app drift` / `app shadow` | KEEP | Black-box CLI and HTTP recording; already language-neutral. |
| `app front-door` / `app wire` / `app lift` | RETARGET | Python entry point for recorded CLIs and servers. Wire py-worker packages; gate and replay a standalone copy before lift. Native libraries stay Rust. |
| `mcp` | RENAME | Tool names and descriptions. |
| `setup` | RENAME | Registers `python-anything mcp` and the skill. |
| `map` | RENAME | `python/PORT_MAP.md`. |
| `brief` / `explain` | RENAME | Doc text changes with the docs. |
| `log` | RENAME | `python/audit.jsonl`. |
| `obligations` (+ `waive`, `attest`, `fallbacks`) | KEEP | Reads what the original offers; only the `rust/` paths become `python/`. |
| `result` | KEEP | |
| `doctor` | RETARGET | Checks Python 3.10+, ruff, pytest and mypy for Python ports instead of cargo, rustup and linkers. |
| `new` / `spec approve` / `spec check` | RETARGET | Start a Python 3.10+ CLI in an empty folder. The user approves examples; check runs `src/main.py` against those examples. Legacy Rust specs keep their Cargo checks. |
| `rules` | RENAME | `python/RULES.md`. |

## 5. Modules in `src/`

Line counts and shares are from the original `wc -l` inventory (236k lines of Rust under
`src/`), not a recount after M7. The M7 labels below reflect the merged worker adapters.

| Label | Lines | Share |
| --- | --- | --- |
| KEEP | ~107,600 | 46% |
| RENAME | ~26,800 | 11% |
| RETARGET | ~44,600 | 19% |
| LATER | ~57,200 | 24% |

So about 57% is reusable as it is or with renames. The RETARGET share overstates the rewrite:
`harness.rs` and `gate.rs` (16k lines together) are mostly kept, and only their Rust halves change.

### Top level

| Module | Lines | Label | Note |
| --- | --- | --- | --- |
| `main.rs` | 4394 | RENAME | Clap help, binary name; hide LATER commands. |
| `lib.rs` | 105 | RENAME | Crate doc. |
| `analyze.rs` | 2629 | RETARGET | Scoring and bridge choice (section 6). |
| `analyze/next.rs` | 233 | RENAME | "Why these picks" text. |
| `analyze/scope.rs` | 634 | KEEP | Which files a plan covers. |
| `analyze/seam.rs` | 131 | RETARGET | Public API that can cross the bridge: JSON-wire rules instead of napi rules. |
| `android.rs` | 636 | LATER | Drop. |
| `android_device.rs` | 478 | LATER | Drop. |
| `anneal.rs` | 680 | LATER | Proves Rust `unsafe`; drop. |
| `app.rs` | 7804 | KEEP | Black-box CLI record and replay. |
| `app_shadow.rs` | 650 | KEEP | |
| `audit.rs` | 839 | RENAME | Path `python/audit.jsonl`. |
| `batch_check.rs` | 4655 | LATER | Batch classes are a speed feature. |
| `bench.rs` | 1194 | RETARGET | Python slowdown budgets; keep native and baseline reports. |
| `bridge.rs` | 5708 | RETARGET | Section 6. |
| `cache.rs` | 817 | LATER | Native Cargo target sharing remains independent of the Python venv cache. |
| `card.rs` | 1114 | RETARGET | Drop speedup and machine cores; keep cases matched and fallback rate. |
| `card_crab.svg` | | RENAME | New art. |
| `cases.rs` | 1442 | KEEP | |
| `codegen.rs` | 3604 | RETARGET | Section 6. |
| `codegen_batch.rs` | 1269 | LATER | |
| `codegen_batch_native.rs` | 1843 | LATER | |
| `codegen_c.rs` | 1232 | RETARGET | Wrapper for `int32_t` and `uint32_t` functions. |
| `codegen_csharp.rs` | 1525 | RETARGET | Public static methods with `int` or `int?` arguments and results. |
| `codegen_ffi.rs` | 554 | RETARGET | Its JSON dispatcher is the model for `worker.py` (D2). |
| `codegen_go.rs` | 3305 | RETARGET | `int64` inputs and results with an optional trailing `error`. |
| `codegen_java.rs` | 3092 | RETARGET | Public static methods taking one non-null `String` and returning primitive `int`. |
| `codegen_kotlin.rs` | 11 | RETARGET | One `@JvmStatic` object method with signature `(Int?) -> Int?`. |
| `codegen_php.rs` | 1239 | RETARGET | Typed top-level functions with scalars, lists or string-keyed maps. |
| `codegen_powershell.rs` | 705 | RETARGET | Scalar `.ps1` functions with ordered success-stream output. |
| `codegen_py.rs` | 3445 | KEEP | Native PyO3 stays the default. The explicit Python source worker uses `py_worker/python.rs`. |
| `codegen_ruby.rs` | 1903 | RETARGET | Module functions with positional and keyword arguments. |
| `codegen_swift.rs` | 1098 | RETARGET | One `(_: Int?, max: Int = 100) throws -> Int` function with `ScoreError`. |
| `codegen_tswire.rs` | 1117 | LATER | Binary wire, a speed feature. |
| `crates.rs` + `crates.toml` | 477 + 1395 | RETARGET | Section 6. |
| `delivery.rs` | 1272 | KEEP | |
| `doctor.rs` | 3203 | RETARGET | Section 6. |
| `drift.rs` | 631 | KEEP | |
| `effects.rs` | 1926 | KEEP | App-level side effects (HTTP, mail, files). |
| `enable.rs` | 1286 | RETARGET | Section 6. |
| `error_paths.rs` | 1459 | RETARGET | Section 6. |
| `explain.rs` | 662 | RENAME | Embeds docs; text follows the docs. |
| `explore.rs` | 3093 | KEEP | |
| `from_tests.rs` | 1914 | KEEP | |
| `front_door.rs` | 2101 | RETARGET | Python dispatch in `front_door/python.rs`. |
| `front_door_http.rs` | 998 | RETARGET | Share route checks; stdlib HTTP for the Python target. |
| `front_door_journal.rs.in` | 209 | KEEP | Keep the journal format across both targets. |
| `fuzz.rs` | 2423 | KEEP | Held-out and fuzz are limited to napi and PyO3 today; add `py-worker` to that list. |
| `gate.rs` | 8012 | RETARGET | Section 6. |
| `gate_settings.rs` | 471 | KEEP | Drop the `anneal` key. |
| `go.rs` | 2140 | LATER | |
| `harness.rs` | 7826 | RETARGET | Section 6. |
| `harness_c.rs` | 1097 | RETARGET | Check each scalar result before narrowing; a crash is not a result. |
| `harness_csharp.rs` | 435 | RETARGET | Use separate assemblies for the original and worker; check overflow. |
| `harness_go.rs` | 333 | RETARGET | Check all result slots, including partial results and sentinel identity. |
| `harness_java.rs` | 381 | RETARGET | Replay UTF-16 code units and distinguish declared errors from worker failures. |
| `harness_kotlin.rs` | 412 | RETARGET | Replay the boxed signature without the original jar; distinguish null from zero. |
| `harness_php.rs` | 367 | RETARGET | Replay through the staged wrapper; check scalar types, key order and exceptions. |
| `harness_powershell.rs` | 441 | RETARGET | Compare `ps_stream` as well as the scalar result. |
| `harness_py.rs` | 1553 | RETARGET | Section 6: its `DRIVER_PY` codec is the base of `worker.py`. |
| `harness_ruby.rs` | 470 | RETARGET | Replay through the Ruby wrapper and distinguish `ArgumentError` from worker failures. |
| `harness_swift.rs` | 1161 | RETARGET | Require both arguments; compare the `ScoreError` case and its payload. |
| `http.rs` | 4535 | KEEP | |
| `http_flow.rs` | 259 | KEEP | |
| `js_number.rs` | 121 | KEEP | Test-only; the reference for `pyjs` number printing. |
| `js_sort.rs` | 499 | KEEP | Test-only; the reference for `pyjs` sort. |
| `known_failures.rs` | 824 | KEEP | |
| `library.rs` | 533 | LATER | |
| `lift.rs` | 3615 | RETARGET | Python stage and replay in `lift/python.rs`. |
| `lift_fresh_cases.rs.in`, `lift_fresh_cases_v1.rs.in` | 387 | LATER | |
| `mcp.rs` | 4958 | RENAME | |
| `mcp_prompts.rs` | 250 | RETARGET | The playbooks tell an agent how to write Rust; rewrite for Python. |
| `mime.rs` | 943 | KEEP | |
| `mismatch.rs` | 1962 | KEEP | Add "Python int vs float" and "code points vs UTF-16" to the likely-cause groups later. |
| `nested.rs` | 604 | KEEP | |
| `node_engines.rs` | 302 | KEEP | |
| `package.rs`, `package/cli.rs` | 1426 + 905 | RETARGET | `package/wheel.rs` and `package/wheel.py` handle py-worker; keep the native layouts. |
| `path_params.rs` | 60 | KEEP | |
| `pin.rs` | 475 | RETARGET | Section 6. |
| `port_map.rs` | 1916 | RENAME | |
| `process.rs`, `process/drain_io.rs` | 1412 + 267 | KEEP | |
| `profile.rs` | 4564 | RETARGET | `profile/usage.rs` reads V8 call counts. The native loop keeps its timing API. |
| `profile_hotpath.rs` | 1324 | LATER | Drop. |
| `recording.rs` | 4548 | RENAME | Fingerprints and known diffs are neutral; messages mention Rust. |
| `report.rs` | 814 | RENAME | |
| `risks.rs` | 982 | RETARGET | Section 6. |
| `rules.rs` | 371 | RENAME | |
| `selftest.rs` | 1394 | RETARGET | Section 6. |
| `setup.rs` | 1781 | RENAME | |
| `shadow.rs` | 1928 | RETARGET | Section 6. |
| `sourcemap.rs` | 585 | LATER | Only `profile` uses it. |
| `spec.rs` | 1319 | RETARGET | Python CLI scaffold and approved-case replay; Python preflight in `spec/python.rs`. |
| `state.rs` | 369 | KEEP | |
| `stdlib_copies.rs` | 635 | RETARGET | Section 6. |
| `tolerance.rs` | 419 | KEEP | |
| `walk.rs` | 508 | KEEP | |
| `whole_app.rs` | 944 | KEEP | Retain native library discovery. |
| `wire.rs` | 1372 | LATER | Binary wire for Go and Java, a speed feature. |

### `src/ts/` (TypeScript/JavaScript source plugin)

| Module | Label | Note |
| --- | --- | --- |
| `ts/mod.rs`, `ts/discover.rs`, `ts/exports.rs`, `ts/jsdoc.rs`, `ts/shape.rs`, `ts/tsconfig.rs`, `ts/engines.rs` | KEEP | Reading the original is unchanged. |
| `ts/deps.rs` | RETARGET | npm package to PyPI package or stdlib module (section 6, with `crates.rs`). |
| `ts/scan.rs` | RETARGET | Only its risk detection: which constructs are risky for a Python port (section 6, `risks.rs`). Imports and platform use stay. |

### `src/lang/` (the other source plugins)

| Module | Label | Note |
| --- | --- | --- |
| `lang/mod.rs`, `lang/syntax.rs`, `lang/effects.rs` | KEEP | |
| `lang/c.rs`, `csharp.rs`, `go.rs`, `java.rs`, `kotlin.rs`, `php.rs`, `powershell.rs`, `ruby.rs`, `swift.rs`, `python.rs` | KEEP | Their exports and types land in the same TS-like type dialect, which is what the Python stub generator reads. Each plugin's package-to-crate table moves with `crates.toml`. For the supported signatures, use `--kind py-worker` (see the [worker guide](worker.md)). |

### `src/obligations/` (43.6k lines)

| Module | Label | Note |
| --- | --- | --- |
| `obligations/mod.rs`, `closure.rs`, `facts.rs`, `gaps.rs`, `source.rs`, `surface.rs`, `py_file.rs`, `ts_file.rs`, `python.rs`, `ts.rs` | KEEP | What the original offers is target-independent. |
| `obligations/python/*` (argparse, argv, ast, click, config, env, expand, hand, leak, libs, manifest, mounts, packages, routes, scope, tests, typer) | KEEP | |
| `obligations/ts/*` (bindings, cli, constants, env, imports, leak_tests, leaks, manual, mounts, packages, parsed, routes, strings, syntax, tests) | KEEP | |
| `obligations/evidence/*` (bindings, cli, lens, mod, routes, sources, unit) | KEEP | |
| `obligations/standing/*` (act, adr, decisions, mod, wildcard, fallbacks/*) | RENAME | `rust/DECISIONS.md` and `rust/obligations-*.toml` move to `python/`. |

## 6. What each RETARGET does in Python

**`bridge.rs`.** For a TS/JS unit it writes the layout in D8: `port.py` with one typed stub per
export and class (`raise NotImplementedError`), `worker.py`, `index.cjs` and `pyproject.toml`, and a
manifest with `kind: "py-worker"`. The rules for which exports can cross (now "napi can take this
type") become "the JSON wire and the D4 table can carry this type"; callbacks, generators and
`Proxy` stay in the original with a reason, as today. UTF-16 helpers at the end of the file
(`units`, `slice`, `index_of`, ...) move into `pyjs`.

**`codegen.rs`.** `port_rs()` becomes `port_py()`: the TS-like type dialect maps to Python hints
(`string` to `str`, `number` to `float`, `int` to `int`, `T[]` to `list[T]`, records to
`TypedDict` or `dataclass`, `T | undefined` to `T | pyjs.Undefined`). `lib_rs()` and the napi glue
become `worker_py()` (dispatch table from the port's functions and classes) and `index_cjs()`
(the original's exports, each one `call(name, args)` over the pipe, with `CODEC_JS` embedded and
errors re-thrown as their JS class). `parse_port()` reads `port.py` signatures instead of Rust ones.
Cargo.toml writing and dependency handling go away.

**`codegen_ffi.rs`.** The Rust dispatcher it generates becomes the reference for `worker.py`'s
protocol (D2). The M7 `codegen_*.rs` modules generate wrappers and Python workers for the
supported signatures. The matching `harness_*.rs` modules record the original and replay
against the worker. Native bridges remain the default. Distinguish `ok`, intentional `error`
and typed `failure`; old `panic` replies are historical failures, not application errors.

**`harness.rs`.** Case generation, `record_cases`, recording safety, secrets checks and the JS
drivers stay. `build`, `ensure_built`, `stale_build` and the wasm and linker helpers become
"stage the package and check the isolated worker answers". `run_diff_driver` keeps its Node path and drops
the `ensure_built` native checks for `py-worker`. Keep TS/JS measurements and replay together under the recording lock.

**`harness_py.rs`.** As a source-language harness it is LATER. Its `DRIVER_PY` (the `enc` / `dec`
codec with `$int`, `$float`, `$tuple` and friends) is the starting point for `worker.py`'s codec.
For a JS source the worker speaks JS markers (`CODEC_JS`'s set), not the Python ones, so the M1
worker carries a JS-marker codec, and the Python-marker one comes back only if Python becomes a
source language.

**`gate.rs`.** The checks that look at the recording stay as they are: `behavior`, `held-out`,
`recording`, `accepted diffs`, `known diffs`, `known failures`, `tests baseline`, `api`, `coverage`,
`error cases`, budgets. The Rust checks map to Python:

| Rust check | Python check |
| --- | --- |
| `fmt` | `ruff format --check` |
| `clippy` | `ruff check`, plus `mypy --strict`: a warning until M6, a failure from M6 on |
| `cargo test` | `pytest` on the port's `tests/` |
| `unsafe` | "escape hatches": `ctypes`, `cffi`, `importlib` of a path outside the package, `eval`, `exec`, `__import__`; each needs a `# ESCAPE: <why>` comment |
| `panics` (`unwrap`, `expect`, `panic!` where the original returns an error) | `assert`, bare `raise Exception`, `sys.exit` where the original throws a typed error |
| `ported` (no `todo!()` left) | no `NotImplementedError` left in `port.py` |
| `spawns` | `subprocess`, `os.system`, `os.exec*`, `os.spawn*`, `pty`, `multiprocessing` |
| `runtime` | no reading of the original's files, `cases.jsonl` or `recorded-from.json`; no `node`; no network |
| `literals` | the same rule over Python string and number tokens (tree-sitter-python) |
| `size` | `.py` lines against the original's, same 3x plus 50 rule and `[[size]]` decisions |
| `tests` | counts `def test_`, `assert` and `pytest.mark.skip` instead of `#[test]` |
| `lockfile`, `advisories` | dropped while ports have no dependencies; later `pip-audit` |
| `build` | the worker starts and answers |
| `anneal` | dropped |

**`enable.rs`.** The marked block it inserts in each original TS/JS file rebinds the exports to
the unit's `index.cjs`, which starts the Python worker. `disable` still removes exactly those
lines. `original_only` (which keeps the original's side unpatched during `record` and `diff`) is
unchanged. The explicit PowerShell and Python workers verify replacements without switching callers.

**`shadow.rs`.** The generated drop-in imports the original and `index.cjs`, returns the
original's result, and logs mismatches; `--sample`, `--until`, `--side-effects` and the journal
stay. The `RUST_ANYTHING_MODE` switch becomes `PYTHON_ANYTHING_MODE=old|shadow|new`.

**`analyze.rs` and `analyze/seam.rs`.** Units, graph, waves and the report shape stay. Readiness
uses the retargeted risk list. "Dependency to crate fit" becomes "dependency to Python fit": a
package with a stdlib or PyPI counterpart costs nothing, one without costs as "no crate" does
today. The bridge column always says `py-worker`, and UI code still says keep. Density no longer
raises priority (loops do not matter when speed is not the goal); tests and size still do.

**`risks.rs` and `ts/scan.rs`.** Same catalog structure, new severities for a Python target.
Higher for Python than for Rust: string length and offsets (JS UTF-16 vs Python code points),
number printing (`str(1.0)`), integer division and modulo sign, JS integer-like key order, JS
regex features (`lastIndex`, the `y` flag, `\d` and `\w` on non-ASCII), `Date` parsing.
Lower: pointers and memory, integer overflow (no wraps to reproduce unless the source wraps),
insertion-ordered maps (dicts keep order), concurrency (keep it out of v1 anyway). New: truthiness
(empty arrays and objects are truthy and NaN is falsy in JS), `==` vs `===`, `undefined` vs `None`.
The separate `\s` risk points to `pyjs.JS_SPACE`: Python includes U+001C to U+001F and U+0085
but excludes U+FEFF. This warning is part of M4, not the M4.5 regex runtime.
`tests/risks_doc.rs` keeps the table in the docs honest, as now.

**`crates.rs` + `crates.toml` and `ts/deps.rs`.** The table maps each source package to the
Python standard library module or PyPI package a port should reach for first (`lodash` to plain
Python, `date-fns` to `datetime` plus `pyjs`, `uuid` to `uuid`, `axios` to `urllib.request` or
`httpx` by decision). Keep the `crates` display key for compatibility and list explicit PyPI
counterparts separately under `pypi` for D5. Unknown packages are reported, never guessed.

**`error_paths.rs`.** The original side (where the original throws, and whether a case reaches
it) stays. The port side scans `port.py` for an error that is not the original's class, an
`assert`, or a generic `Exception`, instead of `panic!`; the `// INFALLIBLE:` marker becomes
`# INFALLIBLE: <why>`.

**`pin.rs`.** The driver side (`PIN_JS`, `TZ=UTC`, the pinned clock env vars) stays. Instead of
`src/port/pinned.rs` it writes `text_py/pinned.py` with `now_ms()`, `now_secs()`, `random()` and
`randbelow()`, reading the same `*_NOW_MS` and seed variables in the worker.

**`stdlib_copies.rs`.** Same idea over `port.py`: where the original calls `path.extname`,
`trim`, `encodeURIComponent` or `parseInt` with a radix and the port splits or loops by hand,
name the line. The Python fix is usually a `pyjs` helper, since Python's own `os.path.splitext`
also differs from `path.extname` on edge cases (`..png`, `.bashrc`).

**`doctor.rs`.** Checks Python 3.10 or newer (and the one `PYTHON_ANYTHING_PYTHON` names), ruff,
pytest, mypy for Python ports, Node for TS sources, and the agent setup and MCP server as now. Cargo,
rustup, linker and wasm checks go.

**`selftest.rs`.** Same scratch-folder method with a tiny TS original and planted Python ports:
an off-by-one slice, `str(x)` for a JS number, a port that answers from a table of recorded
values, one that runs `node` through `subprocess`, one that edits `cases.jsonl`. Each must be
refused by `diff` or `gate`, and a correct port must pass.

**`card.rs`.** Same card without the speedup and core count.

**`mcp_prompts.rs` (and the skill).** The playbooks become "write `port.py`": use `pyjs` where
offsets, numbers or sort order matter, never edit `worker.py` or `index.cjs`, add tests under
`tests/`, keep the original's error classes. `skills/rust-anything/` moves to
`skills/python-anything/` with the same structure.

**`crates/js-compat` (outside `src/`).** Becomes the `pyjs` package (D6), shipped with the tool
and copied pinned into each port (D6). Start with the markers and strings (M1-M2), then
numbers and sort (M3), then `Date` and the regex subset (M4.5).

Other folders: `docs/` and `README*` RENAME, then rewrite page by page as features land; `npm/`
and `plugin/` RENAME; `tests/` follows the module it tests (keep, retarget or skip with LATER);
`demo/`, `evals/`, `website/` LATER.

## 7. Milestones

Smallest first. Each one ends with something that runs.

**M1. One TS function, end to end.** Before the rename, so the idea is proven while the code is
still easy to compare with rust-anything: add the `py-worker` kind next to the existing ones.
- Fixture: `tests/fixtures/lib/ts/src/text.ts`, function `shout(text: string): string`.
- `bridge --kind py-worker` writes `port.py` with a stub, `worker.py` (strings, numbers, booleans,
  `null`, `undefined`, arrays and plain objects only) and `index.cjs` with `CODEC_JS` and the sync
  pipe from D3.
- `record` runs unchanged.
- Fill `port.py` by hand with a correct `shout`, then `diff` passes; break it (drop the last
  character), and `diff` fails with the usual mismatch location.
- Done when: one integration test in `tests/` does bridge, record, write port, diff pass, plant a
  bug, diff fail; and the D3 spike says which sync method stays.

**M2. Full rename and the minimum gate.** Every name per D7 and section 2, internal identifiers
included, in one commit with no logic change, so it is easy to review. Hide LATER commands. `gate` runs `behavior`, `recording`, `held-out`, `known diffs`, `known failures`,
`ported`, `spawns`, `runtime`, `literals` and `size` on Python files, plus `ruff format`,
`ruff check` and `pytest`, with `mypy --strict` as a warning. `doctor` checks Python. Done when: `gate` passes the M1 port, and fails
a port that runs `node` through `subprocess` and one that returns values from a table.

**M3. The value table and `pyjs` core.** (Done, with the review's fixes for bridge errors, class
effects, Map/Set keys, holes, typed arrays and instance release.) All of D4 except `Date` and `RegExp`: `$num`, `$utf16`,
`$bigint`, `$map`, `$set`, `$bytes`, errors with their JS class, `args_after` and `stdout`, and
classes through handles. `pyjs` strings, number printing (from `js_number.rs`) and sort (from
`js_sort.rs`). Done when: `clamp`, `initials` and a small class from `tests/fixtures/classes` pass
`diff` and `gate`, including held-out, and `selftest` catches every planted bug.

**M3.5. Verifier correctness, worker isolation and lifecycle, gate hardening.** (Done, except
the error profile, see P1-14.) Added after the review of 2026-12-13, and required before anything
switches a real caller to a Python port (M5). The review's numbers are in brackets; `HANDOFF.md`
keeps each one's state, and `tests/py_worker_review.rs` holds a planted wrong port for each item.
- Isolation [P0-03]: `index.cjs` and `build` copy the package and `bridge/worker.py` to a new
  temporary folder and run `python -I -S` there, so the worker imports the package and the
  standard library only. `gate`'s `isolated` check fails on a native extension or compiled module
  in the package and on a module next to it. Third-party dependencies wait for D5 (M4.5).
- Identity [P0-04, P1-08]: a result that holds an argument, or one object at two places, is
  recorded (`shares`) and a port's copies fail `diff`; the wrapper refuses two arguments that are
  one object, and a value that holds itself, by name.
- Deadlines and protocol [P1-10]: start (`PYTHON_ANYTHING_START_MS`, 15 s) and call
  (`PYTHON_ANYTHING_CALL_MS`, 120 s) deadlines and a reply bound
  (`PYTHON_ANYTHING_MAX_REPLY_BYTES`, 128 MiB) in `index.cjs`; on any failure the worker is killed
  and its pipes closed, and the next call starts a new one. `build` runs under the command
  timeout. Protocol 2: the worker writes a ready line, and every crash names its kind (`port`,
  `bridge`, `import`, `start`, `timeout`, `reply-size`, `exited`, `protocol`, `handle`) in
  `err.failure`. Protocols 2 and 3 also wrote the `Rust panic:` prefix. Protocol 4 writes the
  failure kind separately; old untagged panic markers remain readable as failures.
- Gate analysis [P1-11, P1-12, P1-13]: `src/gate/analyze.py` reads each file with Python's `ast`
  and `tokenize`: import aliases and reassignments resolved, constant expressions folded, a mark
  counted only as a comment that starts with it and gives a reason. Files, network, environment
  and command line are allowed one by one where the original's code (its comments blanked) uses
  them. Recorded values count as one set, marked or not, and a file `gate` cannot read fails the
  checks that read it.
- Error profiles [P1-14]: kept as they are, by decision. Class-only matching stays the default
  and `record --messages` compares the text too; `gate` says how many errors were checked by
  class only (`comparison` in `--json`). A `strict` default would fail correct ports: V8's own
  messages name the original's variables and print numbers its own way (`bytes is not iterable`,
  `-1e-7`), which a Python port cannot reproduce without copying V8.
- Versions [P1-15, P2-18]: `python-anything.json` records `py_runtime` (protocol, `pyjs` version,
  a SHA-256 of each generated file). `gate` checks a port written with other versions against
  those digests, and from M6 also against the exact known templates described in D6.
  After `refresh`, rebuild, diff and gate before switching.

**M4. `analyze` for a Python target.** Retargeted risks, package table, readiness and priority
without speed terms. Ready units rank before caution fallbacks. Within each group, prefer units
without workspace prerequisites, then public exports; readiness, tests and size set priority.
Done when: `analyze` on `tests/fixtures/mini` and one real repository gives a start-here list a
person agrees with, and `tests/analyze.rs` and `tests/risks_doc.rs` pass against the new table.

**M4.5. Dates, regular expressions and pinned inputs.** `pyjs` `Date` and the regex subset,
`pin.rs` (`pinned.py`) for the clock and randomness, and the dependency policy (D5) enforced by
`gate`.

- For py-worker, `record --pin-clock` writes `<pkg>/pinned.py`. Use `from . import pinned`,
  then `pinned.now_ms()` and `pinned.random()`. The driver sets UTC and restarts mulberry32 for
  each case, not each method in a class trace. `--no-pin-clock` restores real time and randomness;
  an existing helper is never overwritten. Worker deadlines always use a monotonic clock.
  Pinning does not change export selection: a zero-argument function reading only the clock
  or randomness still stays in JS because its single recorded input cannot test variability.
- Static regex literals and constant constructors in bridged source files are checked at
  `bridge`; a dynamic pattern crossing the wire is checked at call time. Supported: common
  groups, lookahead, ASCII `\d`, `\w`, `\b`, JS whitespace, JS line endings and anchors, flags
  `gimsuy`, and `\p{L}` with `u` using Python's Unicode database. Lookbehind, named groups,
  Unicode case folding, other Unicode properties, `d` and `v` are refused. This is not a JS
  regexp engine: use differential cases for capture/backreference and Unicode edge cases.
- Still refused: generators (no replay protocol for lazy `next`, `throw` or `return`), rest
  parameters including class constructors (the fixed argument/mutation schema does not bind
  a variadic tail), async methods (class traces do not model suspension), and derived classes
  (no representation of prototype identity, inherited state or `super`). Keep these exports in JS.

**M5. Shadow, then switch over.** `shadow` first, then `enable` / `disable` for TS units, with
rollback. Needs M3.5. Done when: `shadow` logs a planted mismatch, a fixture app calls the Python
port through `enable`, and `disable` restores it byte for byte.

**M6. Agent loop and docs.** `mcp` tools and prompts, the skill, `explain`, `report` and the card,
`map`, `log`, `rules`. Rebuild `go` on `analyze`'s order (no profile). Done when: an agent ports
one unit with only `python-anything` tools and the skill. From here `mypy --strict` fails `gate`
instead of warning.

**M7. More source languages**, one at a time, each with its wrapper over the worker, its harness's
diff half and a `selftest` entry. Suggested order by likely demand for a Python target: Ruby,
PHP, PowerShell, Go, Java and Kotlin, C#, C, Swift.

**Shared virtual environment cache.** `python-anything clean` targets only
`python-anything/venvs` in the user cache. It does not create a cache or change how
`build` isolates a port. A future cache producer must keep a regular `.python-anything-venvs`
marker containing exactly `python-anything/venvs@1` followed by one LF. Hold a shared lock
on that file throughout use and an exclusive lock for updates. Each key is a real directory
named with 64 lowercase hex digits, containing a regular `pyvenv.cfg` and at least one of
`bin/`, `Scripts/`, `lib/` or `Lib/`. On Unix, keep all managed directories on the user cache
filesystem. The current user must own those directories and the marker; neither group nor
others may write them. See [cache limits](../how-it-works.md#one-build-cache).

**Spec-first Python CLIs.** `new` creates a stdlib-only Python project, not a port or a wheel.
Only the user runs `spec approve`. A full `spec check` requires approved, unchanged, passing
examples, no unresolved questions, and Python syntax and placeholder checks. See the
[CLI guide](../../skills/python-anything/new-app.md) for the format and limits.

**Local wheels.** For a py-worker project, `package` checks a nonempty exact replay and
stable package inputs, then writes one `py3-none-any` wheel. The integration test installs
it offline and imports the port from an isolated environment.

**Whole apps.** [Python 3.10+ CLI and loopback HTTP entry points](whole-apps.md)
reuse `rust/app-cases` without rewriting the recording. Wire commands or routes to py-worker
ports behind kill switches. Lift requires settled obligations, fresh unit gates and complete
zero-fallback replays of both the mixed app and its standalone Python copy.

**Python as a source: implementation plan.** Use this opt-in path to replace a trusted
Python unit with an independent, pure Python implementation. Keep PyO3 as the default.

1. Add explicit `bridge --kind py-worker` for annotated, synchronous, module-level functions
   in one Python file. Start with positional calls and a bounded set of scalar and container
   types. Refuse unsupported signatures and observations rather than guessing conversions.
2. Record the original in a separate interpreter. Replay the same calls in a pinned,
   isolated worker that imports the new package, never the original. Compare types as well as
   values, and exception classes separately from their messages. Treat protocol errors as
   infrastructure failures, not as matching exceptions.
3. Verify through the CLI: unchanged evidence, fresh held-out calls, gate and selftest,
   deliberate wrong implementations and native regressions. Document the supported subset;
   do not imply arbitrary Python, side effects or application switching are covered.

See the [Python-source example and exact limits](worker.md#python-source-verify-an-independent-replacement).

**By decision, usage-based `profile`:** rank units in a trusted original Node workload by
observed calls. This optional step does not reorder `go` or write recordings.

## 8. Decisions taken (2026-12-13)

1. **Upstream:** not tracked. Full rename, internal names included (section 2, D7, M2).
2. **Port folder:** `python/`, mirroring `rust/` in rust-anything (D7), with the clash noted as a
   known risk.
3. **`pyjs` delivery:** a pinned copy inside each port, updated through `refresh` (D6, D8).
4. **Type checking:** `mypy --strict` warns in `gate` until M6 and fails it from M6 on (section 6,
   M2, M6).
