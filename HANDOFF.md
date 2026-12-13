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
| M3. Value table and `pyjs` core | Next |
| M4. `analyze` for a Python target | Not started |
| M5. Switch over and watch | Not started |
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

Tests: `cargo test --test py_worker` (3 tests: the M1 round trip; a port with a syntax error
fails `build`; `gate` passes a real port and fails one that runs `node` through subprocess, one
that answers from a table of recorded values and one that reads `cases.jsonl`), unit tests in
`src/py_worker.rs`, `src/gate/python.rs` and `doctor::tests::python_tools_*`.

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
- The feature list in `README.md` still describes Rust ports until M6, and the agent skill
  (`skills/`) still names LATER commands (`go`, `profile`, `bench`, `new`, `spec`, `app
  front-door`/`wire`); `tests/skill.rs` accepts a hidden command that still runs. Rewrite in M6.

## Not covered yet (refused at `bridge` with a reason)

Classes, async functions, generators, rest parameters, functions that change their arguments or
print (M3). Values: `$bigint`, `$map`, `$set`, `$date`, `$regexp`, `$bytes`, `$buffer` are refused
by the worker with a `TypeError` (M3, M5). Non-TS sources (M7). `refresh`, `enable`, `shadow` for
`py-worker` have not been touched.

## Next steps (M3)

1. Values per PLAN.md D4 except `Date` and `RegExp`: `$bigint`, `$map`, `$set`, `$bytes`,
   `args_after` (argument mutation) and `stdout` (printing), and classes through handles, in
   `worker.py`, `index.cjs` and `pyjs`.
2. `pyjs` strings (UTF-16 helpers, a `JS_SPACE` class), number printing (from `js_number.rs`) and
   sort (from `js_sort.rs`).
3. Done when `clamp`, `initials` and a small class from `tests/fixtures/classes` pass `diff` and
   `gate` including held-out, and `selftest` catches every planted bug in Python ports.

## Open problems and findings

- Python's `\s` also matches U+001C to U+001F, which JS's `\s` does not: a port of
  `split(/\s+/)` with `re.split(r"\s+")` fails on recorded cases. Add to the Python risk list
  (M4) and to `pyjs` (a `JS_SPACE` class) in M3.
- A crash is reported as `Rust panic: Python worker: ...` because the driver keys on
  `RUST_PANIC`; rename the code and the prefix when the driver is touched in M3.
- `coverage` on a port that sits inside the original's folder counts the port's own
  `.python-anything/record.mjs`; upstream behavior, seen on the M2 test fixture.
- `index.cjs` needs `mkfifo` (Linux, macOS). Windows is out of scope for v1.
- The `pyjs` version is in `<pkg>/_pyjs/VERSION`, not yet in the manifest; `gate` does not yet
  check the copy is unedited (M3).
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
  `cargo test --test py_worker` and `cargo test --lib py_worker gate::python doctor`.
- A full `cargo test` with debug info fills 50+ GB of `target/`; here it ran with
  `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`.
- Needs Node 22+, Python 3.10+ (`PYTHON_ANYTHING_PYTHON` picks the interpreter), `mkfifo`, and
  for `gate` on Python ports ruff, pytest and mypy.
- Lint: `cargo fmt --check`, `cargo clippy --all-targets`.
