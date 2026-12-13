# python-anything: handoff

Read this first if you pick the work up. It is kept current after every milestone.

- Repository: https://github.com/HieuMeKu7/python-anything (fork of `erkamyaman/rust-anything`
  at `bce03024`, version 5.3.1, MIT).
- Plan: [docs/python-anything/PLAN.md](docs/python-anything/PLAN.md) (design D1-D8, milestones
  M1-M7). Choices made while building: `DECISIONS.md`, section "python-anything" (PY1-PY5).
- Decisions from the owner (Hiu, 2026-12-13): no upstream tracking, full rename including internal
  names (M2); ports under `python/`; a pinned `pyjs` copy in each port; `mypy --strict` warns in
  `gate` until M6, fails from M6 on. Hiu asked that each milestone's PR be merged by whoever builds
  it once its tests pass (their fork only).

## Status

| Milestone | State |
| --- | --- |
| M1. One TS function end to end (`py-worker` kind) | Done, merged (PR #1) |
| M2. Full rename and the minimum gate | Done, merged (PR #2) |
| M3. Value table and `pyjs` core | Done, merged with the review fixes below (PR #4) |
| Plan and rename leftovers (M3.5 added, TS defaults to `py-worker`, D7) | Done, branch `plan-m35` |
| M3.5. Verifier correctness, worker isolation, deadlines, gate hardening | Done, branch `m35-hardening` (on top of `plan-m35`) |
| M4. `analyze` for a Python target | Built on branch `m4-analyze`, parked until M3.5 merges |
| M4.5. Dates, regular expressions, pinned inputs | Not started |
| M5. Shadow, then switch over | Not started |
| M6. Agent loop and docs | Not started |
| M7. More source languages | Not started |

## What works

`bridge --kind py-worker` on a TS/JS unit of plain functions writes a Python port:

```
python/text-py/
  python-anything.json      manifest, kind "py-worker"
  pyproject.toml            requires-python >= 3.10, no dependencies, ruff settings
  text_py/__init__.py
  text_py/port.py           typed stubs (raise NotImplementedError) to fill in
  text_py/_pyjs/            pinned pyjs copy + VERSION
  bridge/worker.py          generated worker (JSON lines over named pipes)
  index.cjs                 generated: the original API in JS, each call sent to the worker
  tests/test_port.py
```

`record` is unchanged, `build` checks the worker starts, imports the port and answers a ping,
and `diff` runs the unchanged Node driver against `index.cjs`. A thrown JS error crosses with its
class (`raise pyjs.RangeError("...")`), any other Python exception is a crash that never matches.

`gate` on a `py-worker` port (M2) runs, in place of the Rust checks:
`format` (`ruff format --check`), `lint` (`ruff check`), `types` (`mypy --strict`, reported but
never failing until M6), `tests` (pytest), `ported` (no `NotImplementedError`), `escape hatches`
(ctypes, cffi, eval, exec, `__import__`, importlib need `# ESCAPE: <why>`), `spawns` (subprocess,
os.system/exec/spawn/fork, pty, multiprocessing; `# SPAWNS: <why>` only when the original spawns
too), `runtime` (network modules, file reads, environment, and naming a recording file, an
original file, `index.cjs` or `node` in code or a one-line string), `literals` (recorded strings
and long numbers hard-coded, via Python's `tokenize`, 3 or more fail), `size` (3x the original
plus 50 lines) and `budgets`. Then the shared ones: `build`, `recording`, `coverage`, `api`,
`behavior`, `held-out` (now on for py-worker), known diffs and known failures.
`generated` (M3) fails when `bridge/worker.py`, `index.cjs` or `<pkg>/_pyjs/` differ from what
`bridge` writes, since the other checks skip those files. `literals` also fails on 3 or more
recorded values excused with `# recorded-literal:` (a marker is for a constant, not a table).
`doctor` checks Python 3.10+, ruff, pytest and mypy. LATER commands (`bench`, `profile`, `go`,
`clean`, `package`, `new`, `spec`, `app front-door`/`wire`/`lift`) are hidden and still compile.

Try it:

```sh
cargo build
mkdir /tmp/demo && cd /tmp/demo && mkdir src && echo '{"name":"t"}' > package.json
printf 'export function shout(t: string): string { return t.toUpperCase() + "!"; }\n' > src/text.ts
python-anything bridge . src/text.ts --kind py-worker
cd python/text-py
python-anything record . && python-anything build . && python-anything diff .   # stubs: 0 match
# fill in text_py/port.py, then: python-anything gate .
```

Values and classes (M3): the worker and `index.cjs` carry `$num` (NaN, Infinity, -0), `$utf16`
(lone surrogates), `$undefined`, `$bigint` (`pyjs.BigInt`, an `int`), `$map` (`pyjs.JSMap`, a
`dict`), `$set` (`pyjs.JSSet`, insertion-ordered; a plain Python `set` is refused), `$bytes`
(`bytearray`) and `$buffer` (`pyjs.Buffer`). Functions that change their arguments work (the
worker sends the changed arguments back and `index.cjs` copies them into the caller's objects),
`print` reaches the caller's stdout, a `void` function's `None` is `undefined`. Exported classes
become Python classes with the JS names and snake_case methods, held by handle on the worker
side. `pyjs` 0.2.0 has the JS error classes, UTF-16 helpers (`length`, `char_code_at`, `slice`,
`index_of`, `units`, `from_units`), `JS_SPACE` (JS `\s`, use as `re.split(pyjs.JS_SPACE + "+")`),
`number_to_string` (ported from `js_number.rs`), `math_round`, `math_max`/`math_min` (NaN and
signed zero as JS), `to_string`, `truthy` and `sort` (JS default string sort and comparators).
`refresh` regenerates the worker, `index.cjs` and `_pyjs/` for a py-worker port.

`selftest --lang ts` now also plants 17 wrong Python ports of the TS original ("TS to Python"
rows): all are caught, the correct port passes. Unlike Rust ports, a Python port that prints is
caught by `diff`, since its output goes through the caller's stdout.

Tests: `cargo test --test py_worker` (4 tests: the M1 round trip; a port with a syntax error
fails `build`; `gate` passes a real port and fails one that runs `node` through subprocess, one
that answers from a table of recorded values, one that reads `cases.jsonl` and ones that hide a
table in `_pyjs/`; the M3 test: `tests/fixtures/py-worker/src/vals.ts` (clamp, initials,
mutation, print, bigint, Map, Set, bytes, sort, number printing) and the `TextStats`/`LruCache`
classes of `tests/fixtures/classes` pass `diff` and `gate` with held-out, and planted bugs in
each fail `diff`), unit tests in `src/py_worker.rs`, `src/gate/python.rs`, `src/selftest.rs` and
`doctor::tests::python_tools_*`. The ports used are in `tests/fixtures/py-worker/ports/`.

Code: `src/py_worker.rs` (bridge, stubs, build), `src/py_worker/worker.py` and
`src/py_worker/index.cjs` (templates), `pyjs/pyjs/__init__.py`, `src/gate/python.rs` (the Python
gate checks; `gate::run` branches on `Kind::PyWorker`), `python_tools` in `src/doctor.rs`.

## The rename (M2)

Commit `3cd0fad8` renamed every rust-anything spelling (binary, crate, manifest
`python-anything.json`, `.python-anything/`, env vars `PYTHON_ANYTHING_*`, docs, website, npm and
plugin names) with a script, keeping links to the upstream repository and `rustanything.ai`.
Left on purpose:
- Internal identifiers that name the Rust side (`port_rs`, `rust_checks`, `RustScanner`, ...) stay
  while their code still generates or checks Rust ports; each is renamed in the commit that
  retargets it (M3 onwards), so a name never claims Python for code that writes Rust.
- The default folder for Rust-kind bridges is still `rust/`; py-worker ports go to `python/`.
- `CHANGELOG.md`, `Cargo.lock` and the plan were not rewritten. Translated website pages still
  say Python 3.9+ (English pages and `docs/install.md` say 3.10+); docs are M6.
- `README.md` opens with a Python quickstart; the feature list below it still describes Rust
  ports until M6, and the agent skill (`skills/`) still names LATER commands (`go`, `profile`, `bench`, `new`, `spec`, `app
  front-door`/`wire`); `tests/skill.rs` accepts a hidden command that still runs. Rewrite in M6.

## Not covered yet (refused at `bridge` with a reason)

Async functions, generators, rest parameters, a class with a rest constructor or one that extends
a class of the unit (the latter goes to `js_only`). Values: `$date` and `$regexp` are refused by
the worker as a crash (M5). Non-TS sources (M7). `enable` and `shadow` for `py-worker`
have not been touched (M5).

## Review of 2026-12-13 (findings P0-01 to P2-18)

An outside review of the fork listed findings by number. Each one fixed in PR #4 has a negative
test in `tests/py_worker_review.rs` that was run against the code before the fix and failed there.

| Finding | State |
| --- | --- |
| P0-01 bridge errors read as the port's `TypeError` | Fixed. An argument that does not decode, a result that does not encode and any Python exception that is not a `pyjs` error are crashes now. Partly not reproduced: a port raising Python's own `TypeError` was already a crash. |
| P0-02 class steps not compared on stdout and arguments | Fixed. Each step records `stdout` and `args_after` (`post` on the scenario); the worker sends back every container argument the call changed, also ones the source scan missed. |
| P0-03 purity gate and worker isolation | Fixed in M3.5. The worker runs from a copy of the package with `python -I -S` (a module next to the package or on `PYTHONPATH` no longer imports), and `gate`'s `isolated` check fails on a native extension, a compiled module or a module next to the package. Negative test run on the old code: both modules imported. |
| P0-04 object identity | Fixed (M3 and M3.5). A result that is one of the original's arguments is recorded (`returns_arg`) and a copy fails `diff` by name. Checked for `py-worker` ports only; `napi` and `wasm` ports are compared as upstream did. M3.5 adds the rest: a result that holds an argument or one object twice is recorded (`shares`) and copies fail `diff`; the wrapper refuses two arguments that are one object and a value that holds itself. |
| P1-05 Map/Set keys | Fixed. `pyjs` 0.3.0 keys `JSMap`/`JSSet` by SameValueZero (`true`, `1`, `1n` stay three keys; NaN is one; `-0` is `0`; objects by identity). |
| P1-06 sparse arrays | Fixed. Holes are recorded as `$hole` and the wrapper refuses an array with holes by name. |
| P1-07 typed arrays | Fixed as a refusal: typed arrays other than `Uint8Array` are refused by the wrapper, and a port cannot return one (diff fails). Exact round trip is not built. |
| P1-08 copy-back key order | Fixed for key order. Nested identity is part of P0-04. |
| P1-09 instances never released | Fixed. `Symbol.dispose` and garbage collection release the instance in the worker; handles never repeat; a handle from a worker that exited is refused. |
| P1-10 deadlines, reply id | Fixed in M3.5. Start and call deadlines, a reply bound, the worker killed and its pipes closed, `build` under the command timeout, and protocol 2 with a named failure kind on every crash. The `Rust panic:` prefix stays beside the kinds (see below). Negative test on the old code: hung for 62 s. |
| P1-11 to P1-13 regex lexer, `reads_files`, literal threshold | Fixed in M3.5: `src/gate/analyze.py` (Python `ast` and `tokenize`), capabilities one by one, recorded values counted as one set, an unreadable file fails. All four planted ports passed `spawns`, `escape hatches`, `runtime` and `literals` on the old code. |
| P1-14 error profiles | Rejected as a default, by decision (PLAN.md M3.5): `strict` failed correct ports on V8's own messages (`bytes is not iterable` against `null is not iterable`, `-1e-7` against `-1e-07`). Class-only stays the default, `record --messages` is strict, and `gate` says how many errors were checked by class only. |
| P1-15 kept drivers are frozen | Fixed in PLAN.md D1: the drivers are a contract with a regression suite; every driver change comes with a negative test. |
| P1-16 deployment before hardening | Fixed in PLAN.md: M3.5 added; M5 is shadow first, then `enable`, and needs M3.5. `enable` refuses `py-worker` ports until then. |
| P1-17 D4 out of date | Fixed in PLAN.md D4 (`pyjs.BigInt`, `JSMap`, `Buffer`, holes, typed arrays, identity). |
| P2-18 versions in the manifest | Fixed in M3.5: `py_runtime` in `python-anything.json` (protocol, `pyjs`, digests). Limit: for a port written by another version, `gate` trusts the digests in the manifest, which whoever edits the port can also edit. |
| Section 6 rename leftovers | Fixed: `bridge` picks `py-worker` for TS/JS by default (`--kind napi` or `wasm` for a Rust port), the skill, README quickstart, CLI help and crate description describe Python ports, and D7 holds: `bridge` writes into `python/` only when it holds ports (`.python-anything-ports`) or nothing, else asks for `--out`. Open (P2): `rust/` paths of `audit`, `rules` and the decision journal, `action.yml`, the plugin, marketplace and npm descriptions, and the upstream consulting contact in README. |

## Next steps

1. Merge the M3.5 PR once CI is green.
2. Rebase `m4-analyze` (commit `9dfa0fb1`), fix its PLAN and HANDOFF text to this order, and
   open its PR.

## Open problems and findings

- Python's `\s` also matches U+001C to U+001F, which JS's `\s` does not: a port of
  `split(/\s+/)` with `re.split(r"\s+")` fails on recorded cases. `pyjs.JS_SPACE` covers it;
  add it to the Python risk list (M4).
- A crash is still reported as `Rust panic: Python worker: ...` beside its failure kind
  (`err.failure`, protocol 2). The prefix is the wire protocol: about 30 places in the drivers
  of every source language (`harness.rs`, `mismatch.rs`, `shadow.rs`, `batch_check.rs`,
  `codegen_*.rs`) key on it, and it can only fail a port. Rename it in one commit when the
  drivers are retargeted (M6 or M7).
- Worker limits: `PYTHON_ANYTHING_START_MS` (15000), `PYTHON_ANYTHING_CALL_MS` (120000, 0 for
  none) and `PYTHON_ANYTHING_MAX_REPLY_BYTES` (128 MiB).
- Fixed in M3: `coverage` counted the driver's own `.python-anything/record.mjs` for a py-worker
  port inside the original's folder (it looked for `Cargo.toml` to tell a port from the
  original; now also `python-anything.json`).
- Fixed with the review: the worker read a stale `.pyc` when `port.py` changed twice in one second
  with the same length (Python checks the cache by whole-second mtime and size). The worker now
  neither reads nor writes bytecode caches.
- `index.cjs` needs `mkfifo` (Linux, macOS). Windows is out of scope for v1.
- A port bridged before M3.5 has no `py_runtime` in its manifest: `gate` compares its generated
  files with this version's and says that `refresh` adds the versions.
- `refresh` lists only function names in its message, so for a class-only port it names none.
- In this container `tests/app.rs` has 2 Java failures (`java_cli_records_and_replays`,
  `java_cli_lifts_to_pure_rust`): the JVM prints "Picked up JAVA_TOOL_OPTIONS" from the
  machine's proxy settings into stderr. Environmental, not from this work.
- Two clippy warnings (`needless_range_loop` in `src/analyze/scope.rs` and `src/explore.rs`)
  come from upstream with the newer toolchain, not from this work.

## Fork CI

GitHub Actions on the fork runs upstream's workflows (`ci.yml`, `website.yml`, `upstream.yml`,
`release.yml`, `ports-npm.yml`). `contributor-cards.yml` was removed: it builds cards for
upstream's contributors on a branch only upstream has, so it failed on every push to main. The
website deploy job is skipped without a `CLOUDFLARE_API_TOKEN` secret, and the release and npm
workflows run only on tags, which this fork does not push. The website's accessibility test
failed after the rename because the logo still said "Rust Anything" in split spans; fixed in #3.
Each PR is merged once its CI is green (Hiu's request: merge PRs without waiting for them).

## How to run things

- Build: `cargo build` (Rust 1.97 here). Tests: `cargo test`; just this work:
  `cargo test --test py_worker --test py_worker_review` and `cargo test --lib py_worker gate::python doctor`.
- A full `cargo test` with debug info fills 50+ GB of `target/`; here it ran with
  `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`.
- Needs Node 22+, Python 3.10+ (`PYTHON_ANYTHING_PYTHON` picks the interpreter), `mkfifo`, and
  for `gate` on Python ports ruff, pytest and mypy.
- Lint: `cargo fmt --check`, `cargo clippy --all-targets`.
