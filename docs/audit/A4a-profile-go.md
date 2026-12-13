# PROFILE and GO: what an agent ports, and whether it ships  (audit id A4a)

## Scope and coverage ledger

Read in full (every line):

| File | Lines | Read |
| --- | --- | --- |
| `src/profile.rs` | 3891 | 1-3891 (non-test code 1-2303, `mod tests` 2305-3891) |
| `src/go.rs` | 1067 | 1-1067 |
| `tests/profile.rs` | 325 | 1-325 |
| `tests/tools.rs` | 226 | 1-226 |
| `tests/plugin.rs` | 47 | 1-47 |

Read to trace what `go` relies on (partial, only the ranges that matter here):
`src/harness.rs` 900-1319 (`verdict`, `speed_phrase`, `bench`, `diff`), `src/harness_py.rs` 100-300 and 611-666 (Python bench),
`src/recording.rs` 20-135, 200-333 (fingerprint, stale, tampered, known diffs), `src/gate.rs` 210-245, 558-1261 (size, literals,
tests baseline, `run`, `rust_checks`, `ported_check`), `src/enable.rs` 40-206, `src/rules.rs` (all), `src/process.rs` (`wait`, `limit`,
`status_with_input`), `src/main.rs` (`Cmd::Go` arm), `src/mcp.rs` 575-625 and 1195-1245, `docs/STATUS.md` rows for `profile`/`go`,
`DECISIONS.md` (all), README lines about `go`.

NOT read: `src/from_tests.rs` (how `--from-tests` captures calls and edits the original), the Go, Ruby and Java bench drivers, the rest of
`gate.rs` and `error_paths.rs`, `src/mcp_prompts.rs`, `src/bridge.rs`. Findings that depend on them are marked PLAUSIBLE.

Experiments (all in `/tmp/claude-0/-home-user-python-anything/3155f14a-830f-5883-9a8b-e7611d724b3a/scratchpad/A4a/proj*`, using the
existing `target/debug/python-anything` 5.0.2 with `CARGO_TARGET_DIR` pointed at the scratch folder; no repo file touched, no cargo run in
the repo): Python 3.13, Node 22.23.5. The agent step was not run (no `claude` available); I hand-wrote `port.rs` where a port was needed,
which is the path `go` documents as "run it again after porting by hand".

## Summary

- **`go` enables a port that is wrong on most recorded cases** when `known-diffs.jsonl` entries are written in the crate. `go` prints
  `diff: 13/13 cases match`, `gate passed`, `switched on`. Nothing in `TASK.md` forbids the file, and the agent runs inside the crate dir with
  edits allowed. (go-01, CONFIRMED by running it.)
- **`go` accepts a very thin recording and never says so.** `--count 200` produced 13 cases for an untyped Python function (5 of them
  TypeErrors, 1 real call). A port with a real semantic difference (`split_whitespace` vs Python `str.split()`) passed 13/13, passed gate,
  was benchmarked 7.6x faster and was switched on; with the unit on, `run(["ab\x1ccd\x1cef"])` returns 400, the original 0. Coverage is only
  computed for TS/JS and, even there, only printed by gate (always `passed: true`). (go-02, go-03, CONFIRMED.)
- **`profile` ranks time spent waiting or on other threads as "port it".** Python `time.sleep` inside `load_all` (0 ms self) was 66% "port it"
  and `go` picked it over the CPU-bound function; a function that only submits work to a `ThreadPoolExecutor` was 66% and the real hot function
  never appeared. Only Node `execSync` and Python `subprocess`/`os.system` are recognised as waiting. (prof-01, prof-02, CONFIRMED.)
- **Shares are one noisy, profiler-inflated run with no confidence, sample count or minimum.** The same workload gave 25%, 30%, 36%, 39% and
  53% for the same function in five runs; "156 ms in all" was a 31 ms program under cProfile. `go` has no floor on percentage or run length.
  (prof-03, prof-04, CONFIRMED.)
- **`go` reuses a same-named crate for a different file** and writes a TASK.md that names the new function's file, while the crate records,
  diffs and later enables the old file. (go-04, CONFIRMED.)
- **`go` is untested end to end**: no test drives the agent loop, the stages `Slower`/`On`/`Mismatch`, or `check()`. (go-09.)

## Findings

### A4a-go-01 [H4] [HIGH] [CONFIRMED] `go` enables a port after known-diffs entries hide its mismatches, and says "13/13 cases match"
- Where: `src/go.rs:588-622` (`check`), `src/go.rs:610` (only `diff.failed`), `src/go.rs:508-512` (enable); `src/gate.rs:986-996, 735-754`
  (`behavior` passes when `d.failed == 0`, accepted diffs only appear in the detail text); `src/gate.rs:727-733` (`known_diffs_added` is 0 until a
  baseline exists, and is only text); `src/recording.rs:447-460` (`apply_known`); `src/enable.rs` (no checks at all).
- What happens: `harness::diff` counts a mismatch as passed when `known-diffs.jsonl` holds `{fn,args,actual,reason}` for it. `go` then prints
  `diff: {passed}/{total} cases match` (passed includes the accepted ones), gate passes, `bench` runs, `enable` writes the block. `Outcome`
  has no field for accepted diffs and the step lines do not mention them. `TASK.md` says the bindings, cases and `python-anything.json` are
  generated; it does not mention `known-diffs.jsonl`. The retry prompt (`differences`) prints each mismatch as JSON with `args`, `expected`, `actual`
  - the exact shape an entry needs - and the agent runs with `--permission-mode acceptEdits` in `crate_dir`.
- Failing scenario (run): crate `run-rs` whose port returns `t + 1` (wrong on 8 of 13 recorded cases). Write one known-diffs line per
  mismatch from `diff --json` with `"reason":"rounding"`. `python-anything go . -- python3 app.py` printed:
  `go: diff: 13/13 cases match`, `go: gate passed`, `go: bench: 7.9x faster...`, `go: switched on: run runs in Rust now`, exit 0.
- Evidence: `go.rs:610 if diff.failed > 0 || !diff.missing.is_empty() || diff.total == 0`; `gate.rs:735 behavior_detail` only formats text.
- Fix / verification improvement:
  1. In `go::check`, read `diff.accepted` and `known-diffs.jsonl`; if non-empty and the agent ran (or the file is newer than `recorded-from.json`),
     return a problem ("known-diffs.jsonl has N entries; `go` does not enable on accepted differences") unless the user passed an explicit flag.
  2. Print `{matched}/{total} match, {accepted} accepted by known-diffs` in the step line and add `accepted` to `Outcome`.
  3. Make gate's `behavior` fail (not just note) when `known_diffs_added > 0` has no baseline, i.e. count entries when there is no baseline.
  4. TASK.md: add "Do not create or edit `known-diffs.jsonl`, `Cargo.toml`, `build.rs`, `src/lib.rs`".
  5. Mutation self-test: break the port, write known-diffs for each mismatch, assert `go` returns `Stage::GateFailed` and the original file has no marker block.

### A4a-go-02 [H1/H3] [HIGH] [CONFIRMED] A thin recording passes and is switched on; the count, the generated/real split and coverage are never checked or shown
- Where: `src/go.rs:358-381` (record), `src/go.rs:451-453` (`problems.is_empty()` is the only bar; `diff.total == 0` is the only floor),
  `src/go.rs:361-366` (real calls captured for TS/Python only), `src/gate.rs:940-949` (coverage line is `passed: true`),
  `src/harness.rs:489` (coverage computed by `node_coverage` only).
- What happens: no minimum number of cases, of non-throwing cases, or of real-workload cases; no coverage threshold; for Python, Go, Java and Ruby no
  coverage number exists at all (`recorded-from.json` has no `coverage` key; I checked for Python). `--count 200` is documented as "generated
  cases per function" yet yielded 12 generated cases for `def run(items)`.
- Failing scenario (run): `demo/mod.py::run(items)` counts words with `str.split()` and `len(w) > 2`. `go` recorded 13 cases:
  8 with garbage argument types (5 raise TypeError/AttributeError), 4 trivial, 1 real call (90 strings). Port with Rust `split_whitespace()`
  (Rust does not treat `\x1c`-`\x1f` as whitespace, Python does): `diff: 13/13`, `gate passed`, `bench: 7.6x faster`, switched on. After enable
  `run(["ab\x1ccd\x1cef"])` -> 400 with the port, 0 with `PYTHON_ANYTHING_MODE=old`. The README says `go` "switches it on only when everything matches".
- Evidence: `recorded-from.json` after the run holds only `unit, files, fingerprint, cases, cases_hash`.
- Fix / verification improvement:
  1. `go` refuses to enable (stage `Thin`, exit 1) when: non-error cases < 20 per exported function, or the function's own lines reached by the
     recording < a threshold where coverage exists, or real captured calls == 0 while the profile shows the function was called.
  2. Report in the step line and in `Outcome`: generated vs captured vs erroring cases, per function, and coverage when known.
  3. Honour `--count` (or explain why fewer cases came out: untyped parameters give 12), and for untyped Python parameters seed generated lists/strings
     from the captured real arguments (mutate real calls).
  4. Mutation test in CI: for each fixture used by `go`, replace the port with a plausible-but-different one (Unicode whitespace, off-by-one on a
     boundary) and assert `go` does not reach `On`.
  5. Compute coverage for Python (`coverage`/`sys.settrace` in the driver), Go (`-coverprofile`), Java (JaCoCo or JFR) before claiming it in docs
     (`docs/how-it-works.md:42` says gate "reports coverage", true for TS/JS only).

### A4a-prof-01 [H3] [HIGH] [CONFIRMED] Waiting that is not a child process is ranked as hot and `go` picks it
- Where: `src/profile.rs:317` (`no_waits` for Go, Java, Ruby), `src/profile.rs:798-823` (`python_spawn` list), `src/profile.rs:566` (`NODE_SPAWNS`),
  `src/profile.rs:1776-1823` (advice by unit/export only), `src/go.rs:86-89` (eligibility has no self-time or CPU criterion).
- What happens: cProfile and the Ruby tracer measure wall time. `time.sleep`, socket/file reads, locks, `queue.get`, `requests.get`, Ruby `sleep`/`system`/
  backticks and anything else blocking count as the caller's inclusive time. Only Node blocking `child_process` calls and Python `subprocess`/`os.system`
  are classified as waiting. Pitfalls.md records the `execSync("sleep")` mistake and its fix for those APIs only.
- Failing scenario (run): `load_all(names)` does `time.sleep(0.05)` six times; `crunch(300000)` is real CPU. `profile` printed
  `load_all | 66% (303 ms) | Self 0 ms` and `crunch | 5% (22 ms)`, advice "Hot and exported by demo/: port it" for both; `go` printed
  `porting load_all (demo/io.py:3), 65% of the run, the outermost portable function` and went on to bridge and record it (the record step
  actually executed the sleeping original).
- Fix / verification improvement: (a) use `self_ms` plus callee time in repo code: refuse "port it" when `self_ms + time in repo callees` is < ~50% of
  `total_ms` and print "N% of this function's time is inside non-repository code (`time.sleep`, `socket.recv`...)" listing the top foreign
  callee (cProfile has the callee entries; Node has the frames). (b) Treat `time.sleep`, `select`, `socket`, `queue.get`, `lock.acquire`, `Thread.join`
  builtins as waits in `python_spawn`'s list; same for Ruby (`sleep`, `Kernel#system`, `IO#read`) and an explicit "wall-clock, includes waiting"
  note for Go/Java (their profilers are CPU-only, so there it is right; say so). (c) Test: a workload with `time.sleep` + CPU function; assert `go` picks the CPU one.

### A4a-prof-02 [H3] [HIGH] [CONFIRMED] Work on other threads is invisible, so the thread submitter looks hot and the real hot function is missing
- Where: `src/profile.rs:729-738` (cProfile via `-m cProfile`, main thread only), `src/profile.rs:1447-1448` (Ruby `next unless Thread.current == MAIN`).
- Failing scenario (run): `run_all(sizes)` maps `crunch` over 8 inputs with `ThreadPoolExecutor(4)`. `profile` listed `<module>` 69%, `run_all` 66% (self 0 ms)
  and no `crunch` row at all; "What to port" says port `run_all`. `go` would pick it.
- Fix: detect `threading`/`concurrent.futures`/`multiprocessing` use in the workload (`threading.setprofile` + `sys.setprofile`-style install
  in a `sitecustomize`, or run with `yappi`-like multi-thread support) or at least print "N threads ran; time on other threads is not profiled"
  when `threading.active_count()` peaked above 1 (a tiny `sitecustomize`/atexit hook in the workload can record this). For Ruby, same with `Thread.list`.

### A4a-prof-03 [H5/H2] [MEDIUM] [CONFIRMED] One noisy profiler-inflated run, no sample count, no confidence, no repeat; shares and "ms in all" are not what the program does
- Where: `src/profile.rs:91-112` (`Report` has no samples, interval, runs or overhead field), `src/profile.rs:2217-2224` (`markdown` prints `{:.0} ms in all`),
  `src/profile.rs:728-739` (Python total is wall time of the cProfile run), `src/go.rs:299-310` (prints `({:.0} ms)` and the share).
- Failing scenario (run): the same unchanged workload, five `go` runs, `run`'s share: 30%, 39%, 25%, 36%, 53%; total "156", "159", "263", "277 ms" for a program
  that takes 31 ms without the profiler (18 ms of that is interpreter start-up). cProfile slows call-heavy code 3-5x and the overhead is
  per call, so functions with many calls look hotter than loop-heavy ones (the Ruby note in `DECISIONS.md` "shares stay comparable" is not true for
  per-call overhead). Node `--cpu-prof` merges every process profile (`profile.rs:546-549`): with a wrapper (`npx`, `npm run`) or workers the
  durations of overlapping processes are summed, diluting shares. Java total is `samples * 10 ms` (CPU samples of all threads, not wall);
  Go total is CPU samples at 100 Hz.
- Fix: print samples/calls and the profiler (`cProfile, deterministic, ~3-5x overhead`); run the workload twice and report the range, or at least
  run once without the profiler and report the real wall time next to the profiled one; label Java/Go totals "CPU samples". Warn under N samples
  (Node `samples.len()`, Java `events.len()`, Go sample count) and under e.g. 200 ms of real run time.

### A4a-prof-04 [H3] [MEDIUM] [CONFIRMED] `go` has no floor on how hot or how long
- Where: `src/go.rs:85-151` (`pick` never reads `total_pct`, `repo_pct` or `total_ms`; only "empty list" is refused), `src/profile.rs:1748` (1% filter).
- Failing scenario (run): `proj2`: repo code was 5% of the run and `go` still bridged the first eligible function (the sleeping one, see prof-01). A 1.5%
  function is picked when it is the only portable export.
- Fix: in `pick`, bail (unless `--function` is given) when the pick's `total_pct` < ~10%, `repo_pct` < ~20% or `total_ms` < ~300 ms, saying the workload is too short or
  not in repository code; echo the share and sample count in the `why`.

### A4a-prof-05 [H3] [MEDIUM] [CONFIRMED] Node "called in a loop ... a call per item would cost more than the work" is inferred, not measured
- Where: `src/profile.rs:1765` (`small_per_call = ... || (a.calls.is_none() && top.is_some_and(|c| c.ms >= 0.5 * a.total_ms))`), `1789-1819`.
- What happens: `--cpu-prof` has no call counts, so any Node function whose top caller holds >= 50% of its time gets the batch/loop advice stated as fact.
- Failing scenario (run): `crunch(300000)` takes about 3.6 ms per call, 40 calls; `profile` says "Called in a loop by `pipeline`: a call per item would cost
  more than the work. Batch it...". With `go`, such a pick would be bridged with `--batch crunch:n`.
- Fix: use the hit count of the callee under the caller (`hitCount` and parent edges) or sample-based call estimate; otherwise say "call counts unknown:
  Node's sampler does not count calls" and do not assert per-call cost.

### A4a-go-03 [H1] [MEDIUM] [PLAUSIBLE] The speed gate: one run, original timed before the port, decision at 1.0 while the tool's own verdict says 0.9-1.1 is a tie; timed on recorded cases, not on callers' real arguments
- Where: `src/go.rs:480-506` (`min_ms: 200`, `if speedup < 1.0` -> `Slower`, else enable), `src/harness.rs:968-992` (`verdict`: faster >= 1.1, slower < 0.9, geometric mean
  over functions), `src/harness_py.rs:611-653` (each side timed once, original first, errors included, on `cases.jsonl`).
- What happens: a measured 1.01x enables, a measured 0.99x refuses; with a single 200 ms sample per side and a noisy machine the verdict flips between runs.
  The cases timed are the recording (generated edge cases plus captured calls), so "as its callers call it" holds only as far as the captured calls dominate.
  `README`/MCP text says "not slower as its callers call it". Cases that throw are timed too (Python exception cost vs Rust `Err` conversion).
- Fix: apply the same ties rule as `verdict` (enable only at >= 1.0 after two interleaved runs, or require >= 1.1 when `advice` says "keep"), alternate
  original/port passes, report the per-run spread, and time only the captured real calls when there are any.

### A4a-go-04 [H3/H1] [MEDIUM] [CONFIRMED] "kept the crate" matches by function name only: a different file's function reuses the old crate
- Where: `src/go.rs:312-331` (`m.exports.iter().any(|f| f.name == pick.function)`), `src/go.rs:358-381` (cases kept), `src/go.rs:383-386` (TASK.md names `pick.file`).
- Failing scenario (run): `pkg/a.py::score` and `pkg/b.py::score`. `go -- python3 app_a.py` creates `score-rs` for `pkg/a.py`; `go -- python3 app_b.py` prints
  `porting score (pkg/b.py:1) ... kept the crate ... kept the recorded cases` and writes TASK.md "`score` (`pkg/b.py:1`) took 75% ... Port it in src/port.rs";
  `python-anything.json` says `"unit": "pkg/a.py"`. An agent follows the prompt (b.py semantics) and fails diff against a.py's cases, or reads a.py and then `enable`s a.py
  while `Outcome.pick` reports b.py. The kept recording also comes from the other workload.
- Fix: compare `m.unit` (and the export's file/line) with `pick.file`; on mismatch bail ("`rust/score-rs` ports pkg/a.py; pass a different name or move it"); name crates
  by file as well when a name is ambiguous (`pkg-b-score-rs`). `--function` also matches by name only (`go.rs:101-107`): add `file:name`.

### A4a-go-05 [H3] [MEDIUM] [CONFIRMED] After `go` switches a unit on, the project fails its own gate, and running `go` again gives a misleading error
- Where: `src/recording.rs:23-58` (fingerprint = whole unit file contents), `src/enable.rs:153-195` (block written into the unit file), `src/gate.rs:923-930` (stale check).
- Failing scenario (run): `go` -> On. `python-anything gate rust/run-rs` -> `FAIL recording demo/mod.py changed since it was recorded: re-run record`, "Gate failed."
  (`disable` makes it pass again, `enable` fails it again). `go` run again prints `error: no hot function to port: none of the 4 hot functions is exported by a portable unit...`
  because the profile now sees the Rust-enabled app. The docs promise "Run it again after porting by hand: every finished step is kept" (go.rs:4).
  A user or agent that follows the `fix:` line runs `record`, which re-records against the file that now contains the block.
- Fix: strip the enable block (`enable::remove`) before fingerprinting, or have `enable`/`disable` refresh `recorded-from.json`; make `go` on an already-enabled crate say
  "already switched on" and run `check`, not profile.

### A4a-go-06 [H4] [MEDIUM] [PLAUSIBLE] The agent is only advised, not constrained, outside `src/port.rs`
- Where: `src/go.rs:255-276` (`claude -p --permission-mode acceptEdits --allowedTools Bash(cargo:*) Bash(python-anything:*)`, cwd = crate dir; custom agents run unrestricted), `src/go.rs:224-243` (TASK.md).
- What happens: after the agent, `go` re-runs build/diff/gate (good) but does not diff the crate tree against what it generated: `src/lib.rs`, `Cargo.toml`/`build.rs`, `python-anything.json`
  (the manifest decides `api` and what `enable` rebinds), `known-diffs.jsonl`, `test-inputs.jsonl` are editable, and `Bash(python-anything:*)` lets the agent run `record --count 3`, `record`
  on a changed original (the gate's own `fix:` says to), `enable --force`, `disable`. Gate protects `cases.jsonl` lines, tests/asserts counts and recorded literals, not these.
  Gate has no check that `port.rs` does not call the original (`std::process::Command` running `python3`/`node`, loading the source): I found no such check in `gate.rs` (`grep` for
  `std::process`/`Command` shows only cargo calls); `pitfalls.md` mentions only the front door's `original::`.
- Fix: before the agent, hash every generated file (`lib.rs`, `Cargo.toml`, `build.rs`, `python-anything.json`, `cases.jsonl`, `known-diffs.jsonl`); after each turn fail with "the agent changed X" and restore
  it; narrow the allowlist to `Bash(cargo build:*) Bash(cargo test:*) Bash(python-anything build:*) Bash(python-anything diff:*) Bash(python-anything gate:*)`; add a gate check for
  `std::process::Command`, `libloading`, `pyo3::Python::with_gil` in the port. Mutation test: a port that shells to `python3 -c` must fail gate.

### A4a-go-07 [H3] [LOW-MEDIUM] [CONFIRMED] `go` exits 0 when nothing was ported or enabled
- Where: `src/main.rs:1513-1516` (`WaitingForPort` and `Passed` -> SUCCESS), `src/go.rs:407-426`.
- What happens: `python-anything go -- cmd && next-step` treats "I wrote TASK.md and stopped" as success; `Stage::Passed` (Go/Ruby/Java) is success though the unit is off. The JSON `stage` is right,
  the process status is not. Also `Stage::On` is reached on `diff` + `gate` + `bench`; the workload (`opts.command`) is never run again with the port on, so a unit that
  matches its recorded cases but breaks the application (state, aliasing, call shape) is reported as "switched on" (README: "switches it on only when everything matches").
- Fix: exit 2 for `WaitingForPort`; after `enable`, re-run the workload and compare exit status and stdout with the profile run (it was already run once), and disable + report
  `Stage::WorkloadChanged` when they differ.

### A4a-go-08 [H2] [MEDIUM] [CONFIRMED] "record generated cases plus the calls the workload makes" is true for TS/JS and Python only
- Where: `src/go.rs:361-368` (`_ => None`), `src/mcp.rs:594-596` (tool text), `src/main.rs:324-325` (flag help), `docs/how-it-works.md:32`.
- What happens: for Go, Ruby and Java (all listed in the `go` MCP enum) only generated cases exist; the step line does not say so.
- Fix: print `no real calls captured for {lang}: the recording is generated inputs only` and put `captured: 0` in `Outcome`; fix the three texts (or implement capture).

### A4a-go-09 [H6] [MEDIUM] [CONFIRMED] No test drives `go()`
- Where: `src/go.rs:690-1066` (unit tests of `pick`, `task`, `differences`, formatting), `tests/switch.rs:296-325` (CLI parsing only), `tests/profile.rs`.
- What happens: the agent loop, retries, `Stage::{Mismatch,GateFailed,Slower,On,Passed}`, the stubs loop, the kept-crate path and `check()` are never run in CI. `STATUS.md`
  marks `go` "Verified (fixtures)" from two manual runs on 2026-11-22 with Claude Code 2.1.308 (macOS). `tests/profile.rs` asserts only that the hot function is present
  (`lev` found, `calls >= 3000`; Node `total_ms > 0.0`; Java `lev` or `spin`): no ranking, no percentage, no self/total check, and the Node and Java tests `return` silently
  (pass) when Node < 24 or `java` is absent (H6).
- Fix: a test with a scripted fake agent (`--agent "sh fake.sh"`, `fake.sh` copies a prepared `port.rs`) covering: correct port -> On; wrong port -> Mismatch after N rounds; port + known-diffs -> not On (go-01);
  agent exits 1 -> Err; agent leaves stubs; thin recording (go-02); slower port -> Slower; same-name different file (go-04). Make profile tests assert the order of two functions of known cost and fail (not skip) when the runtime is missing in CI.

### A4a-go-10 [H3] [LOW] [CONFIRMED] Agent failure and timeout abort the whole run; stale-state handling is otherwise sound
- Where: `src/go.rs:439-441` (`bail!("`{agent}` failed")`), `src/process.rs:281-299` (30 min limit, kill, `bail!`).
- What happens: a non-zero agent exit or the 30-minute kill returns `Err` with no `Outcome` (no stage, no steps, nothing in `--json`); the crate keeps the agent's partial edits. On the next `go`,
  `ported_check` and `check()` re-verify from scratch, so no stale pass leaks (good). The agent is not told about the timeout on the next turn.
- Fix: return an `Outcome` with `stage: AgentFailed`, the exit status and the tail of the agent's output, so a caller reading `--json` sees it.

### A4a-go-11 [H3] [LOW] [CONFIRMED] The agent prompt invites narrow but not wide invention; it hands over the answers on a mismatch
- Where: `src/go.rs:208-251` (TASK.md), `src/go.rs:646-688` (`differences`), `src/rules.rs:105-117`.
- What happens: "Match the original exactly on every recorded case ... port its behavior, not a cleaner idea of it" is good. Gaps: (a) "Port it, and only it" yet a picked outermost function usually calls
  other repository functions the agent must reimplement (the crate keeps all other exports in the original, and Rust cannot call back); the prompt does not say so, nor that behaviour beyond the recorded cases
  must follow the source, with the source file and line range named; (b) it does not tell the agent which crates are expected (`analyze` lists them) or to refuse unportable behaviour rather than approximate it;
  (c) the retry prompt prints `expected` values for failing cases (hard-coding bait; gate's literals check needs 3 or more); (d) `rust/RULES.md` text from the repository is pasted into the prompt
  unescaped (a repository-controlled instruction channel, expected for rules but worth a note).
- Fix: add the source path and line range of the function and "every repo function it calls must be ported into port.rs, read it first", "if you cannot reproduce a behaviour say so, do not approximate",
  "do not touch anything but `src/port.rs`".

### A4a-prof-06 [H3] [LOW] [PLAUSIBLE] Smaller attribution issues
- Java: overloads of one name in one file share `(file, name)` in `lowest` (`profile.rs:1395-1399`) and so one declaration line; anonymous/inner classes are folded to the outer file by `split('$')`, so
  `Outer$1.run` merges with `Outer.run` (`1384-1388`). Time of several methods is charged to one key.
- Ruby: the TracePoint stack is shared across fibers on the main thread (Enumerator `next`, Fiber schedulers), so a switch mid-method pops the wrong frame; `RUBYOPT` also reaches child Ruby processes
  which then overwrite `PYTHON_ANYTHING_PROFILE_OUT` (same path for all).
- Node: anonymous functions are keyed by line only (`(anonymous):N`, `profile.rs:593-597`), two arrows on one line merge; `hitCount * (duration/samples)` assumes uniform sampling.
- `--function NAME` matches by name across files (`go.rs:101-107`); top callers shown are repository callers only, so a library caller (`map`, `sorted(key=)`) is skipped and the next repo frame is shown as "the caller".
- Fix: key by `(file, name, line)` consistently including inner-class names; include the process id in the Ruby output path; add one fixture per language with two same-named functions.

### A4a-go-12 [H4/H5] [LOW] [PLAUSIBLE] `go` records the original with generated edge-case inputs unsandboxed
- Where: `src/go.rs:369-377` (`sandbox: false`), `src/harness.rs:497-526`.
- What happens: `record --sandbox` exists (no network, read-only repository) but `go` never uses it, and the workload command is run for profiling, capture and `from_tests` on the real file system. A picked function that
  deletes, writes or calls the network is exercised with garbage arguments. (I did not test effects detection; `src/effects.rs` was not read.)
- Fix: default `sandbox: true` where supported, fall back loudly.

## Verification improvements for this area (ranked)

1. **Scripted-agent end-to-end test of `go`** (go-09) with the mutation matrix: correct port, wrong port, wrong port + known-diffs, port with a real semantic gap that the thin recording does not catch, shelling port,
   agent edits `lib.rs`/`Cargo.toml`/`cases.jsonl`/`known-diffs.jsonl`, agent exit 1, timeout. Assert that none but the first reaches `On`.
2. **`go` refuses to enable unless the recording is substantial** (go-02): minimum non-error cases per function, real captured calls present, accepted diffs zero, coverage printed and thresholded where it exists; print
   generated/captured/erroring/accepted counts in steps and `Outcome`.
3. **Integrity snapshot of everything the agent must not touch** (go-06) plus narrower `--allowedTools`, restoring changed files.
4. **Profile honesty**: samples/calls/interval and profiler overhead in the report; self-time and foreign-callee share beside `total`; classify blocking builtins (`sleep`, sockets, locks) and other-thread work (prof-01..03);
   a floor on share and run length before `go` picks (prof-04); run twice and show the spread.
5. **Fair speed gate** (go-03): interleaved repeated timing, tie band consistent with `verdict`, measure captured real calls.
6. **Post-enable workload check** (go-07): rerun `opts.command` and compare exit/stdout; disable on difference.
7. **Crate identity** (go-04) and **idempotence after enable** (go-05).
8. Fix claims: `go` text in `mcp.rs`, `main.rs`, `how-it-works.md` (real calls only TS/Python; coverage only TS/JS; "everything matches" ignores accepted diffs); README line 134.

## Things checked and found sound

- Recursion: Node (`active.contains(k)`), pprof/JFR (`seen` per sample), Ruby (`ACTIVE`), cProfile (native) count a recursive function's inclusive time once; `profile::tests::cpuprofile_times_and_callers`
  covers Node.
- Callers skip anonymous callbacks and pick the nearest named repository frame; self time is added per node, inclusive once per outermost frame.
- Blocking `child_process` (Node `execSync`/`execFileSync`/`spawnSync`) and Python `subprocess`/`os.system` waits are attributed to the starting user function once, library hops included; the stdlib check
  stops a repo module called `subprocess.py` from counting; `child_pct >= 50` removes a function from `go`'s choice and `child_pct >= 50` of the run stops `go` unless `--function` is given.
- `go` re-verifies after every agent turn (`ported_check`, build, `diff`, `gate`) and again on every rerun; it does not trust the kept `cases.jsonl` blindly (`recording::stale` re-records when the unit file
  changed, `cases_tampered` fails gate on edited lines), and stub-only ports are caught by `stubs()`. A non-zero agent exit stops the run rather than being treated as success.
- `diff.total == 0` and missing exports are refused; `enable` is reached only after build+diff+gate+bench; `Slower` leaves the unit off and gives batch/caller advice that matches the profile.
- `--rounds` validation, rounds needing an agent, the empty-profile message, and the singular/plural counts are tested and correct; `speed_phrase` avoids "1.0x slower" rounding.
- Bench excludes functions whose cases do not all match from the geometric mean (`failing`), and `go` only benches after diff passes.
- MCP/CLI parity and `docs/tools.md` are generated from the tool list (`tests/tools.rs`), so the `go`/`profile` option sets cannot drift, though the description text itself is unchecked (go-08).
