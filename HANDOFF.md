# python-anything: handoff

Read this first if you pick the work up. It is kept current after every milestone.

- Repository: https://github.com/HieuMeKu7/python-anything (fork of `erkamyaman/rust-anything`
  at `bce03024`, version 5.3.1, MIT).
- Plan: [docs/python-anything/PLAN.md](docs/python-anything/PLAN.md) (design D1-D8, milestones
  M1-M7). Choices made while building: `DECISIONS.md`, section "python-anything" (PY1-PY5).
- Decisions from the owner (Hiu, 2026-12-13): no upstream tracking, full rename including internal
  names (M2); ports under `python/`; a pinned `pyjs` copy in each port; `mypy --strict` warns in
  `gate` until M6, fails from M6 on.

## Status

| Milestone | State |
| --- | --- |
| M1. One TS function end to end (`py-worker` kind) | Done (branch `m1-py-worker`) |
| M2. Full rename and the minimum gate | Next |
| M3. Value table and `pyjs` core | Not started |
| M4. `analyze` for a Python target | Not started |
| M5. Switch over and watch | Not started |
| M6. Agent loop and docs | Not started |
| M7. More source languages | Not started |

## What works (M1)

`bridge --kind py-worker` on a TS/JS unit of plain functions writes a Python port:

```
python/text-py/
  rust-anything.json        manifest, kind "py-worker"
  pyproject.toml            requires-python >= 3.10, no dependencies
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

Try it:

```sh
cargo build
cp -r tests/fixtures/lib/ts /tmp/demo && cd /tmp/demo
../path/to/target/debug/rust-anything bridge . src/text.ts --kind py-worker
cd python/text-py
rust-anything record . && rust-anything build . && rust-anything diff .   # stubs: 0 match
# fill in text_py/port.py, then build + diff again
```

Tests: `cargo test --test py_worker` (bridge, record, stub fails, correct port passes, a planted
off-by-one and a wrong error class fail, a port with a syntax error fails `build`), and unit tests
in `src/py_worker.rs` (type hints, names).

Code: `src/py_worker.rs` (bridge, stubs, build), `src/py_worker/worker.py` and
`src/py_worker/index.cjs` (templates), `pyjs/pyjs/__init__.py`. Hooks: `Kind::PyWorker` in
`src/bridge.rs`, `KindArg::PyWorker` in `src/main.rs`, `build_unit` and `ensure_built` in
`src/harness.rs`.

## Not covered yet (refused at `bridge` with a reason)

Classes, async functions, generators, rest parameters, functions that change their arguments or
print (M3). Values: `$bigint`, `$map`, `$set`, `$date`, `$regexp`, `$bytes`, `$buffer` are refused
by the worker with a `TypeError` (M3, M5). Non-TS sources (M7). `refresh`, `gate`, `enable`,
`shadow`, `fuzz` for `py-worker` have not been touched or tried.

## Next steps (M2)

1. One commit, no logic change: rename everything per PLAN.md D7 and section 2 (binary
   `python-anything`, manifest `python-anything.json`, work folder `.python-anything/`, env vars
   `PYTHON_ANYTHING_*`, `rust/` folder to `python/`, internal names that say Rust). Use a script and
   keep `cargo test` green; the crate and package names in `Cargo.toml`, `npm/`, `plugin/` too.
   Do not publish anything.
2. Hide the LATER commands in `main.rs` (keep the code compiling).
3. `gate` on a `py-worker` port: `behavior`, `recording`, `held-out`, `known diffs`, `known
   failures`, `ported` (no `NotImplementedError`), `spawns`, `runtime`, `literals`, `size` on
   Python files, plus `ruff format --check`, `ruff check`, `pytest`, `mypy --strict` as a warning.
4. `doctor` checks Python 3.10+, ruff, pytest, mypy.
5. Done when `gate` passes the M1 port and fails one that runs `node` through `subprocess` and one
   that answers from a table of recorded values.

## Open problems and findings

- Python's `\s` also matches U+001C to U+001F, which JS's `\s` does not: a port of
  `split(/\s+/)` with `re.split(r"\s+")` fails on recorded cases. Add to the Python risk list
  (M4) and to `pyjs` (a `JS_SPACE` class) in M3.
- A crash is reported as `Rust panic: Python worker: ...` because the driver keys on
  `RUST_PANIC`; rename the code and the prefix in M2.
- `index.cjs` needs `mkfifo` (Linux, macOS). Windows is out of scope for v1.
- The `pyjs` version is in `<pkg>/_pyjs/VERSION`, not yet in the manifest; `gate` does not yet
  check the copy is unedited (M2/M3).
- In this container `tests/app.rs` has 2 Java failures (`java_cli_records_and_replays`,
  `java_cli_lifts_to_pure_rust`): the JVM prints "Picked up JAVA_TOOL_OPTIONS" from the
  machine's proxy settings into stderr. Environmental, not from this work.
- Two clippy warnings (`needless_range_loop` in `src/analyze/scope.rs` and `src/explore.rs`)
  come from upstream with the newer toolchain, not from this work.

## How to run things

- Build: `cargo build` (Rust 1.97 here). Tests: `cargo test`; just this work:
  `cargo test --test py_worker` and `cargo test --lib py_worker`.
- Needs Node 22+, Python 3.10+ (`RUST_ANYTHING_PYTHON` picks the interpreter), `mkfifo`.
- Lint: `cargo fmt --check`, `cargo clippy --all-targets`.
