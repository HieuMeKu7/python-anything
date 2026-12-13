# Agent-facing layer: MCP, CLI shell, setup, doctor, skills, plugin, evals, CI  (audit id A4b)

## Scope and coverage ledger

Read in full with the Read tool (every line), unless marked otherwise:

| File | Lines | Read |
| --- | --- | --- |
| `src/mcp.rs` | 2397 | 1-2397 |
| `src/mcp_prompts.rs` | 178 | 1-178 |
| `src/main.rs` | 2511 | 1-2511 (last 6 lines via shell) |
| `src/setup.rs` | 1139 | 1-1139 |
| `src/doctor.rs` | 1611 | 1-1611 |
| `skills/python-anything/SKILL.md`, `whole-app.md` | 242 / 266 | all |
| `skills/python-anything/languages/*.md` (11 files) | 480 | all |
| `plugin/` (`plugin.json` x2, `.mcp.json`, `skills/**`) | | all text; `skills/**` byte-identical to `skills/` (`diff -r`); `icon.png` is binary, not read |
| `evals/score.py`, `evals/probes/{ts.mjs,py.py,go/main.go}` | 353 / 100 / 102 / 73 | all |
| `evals/<case>/{case.yaml,prompt.md,scaffold.sh,graders/*,original/**}` (3 cases) | | all |
| `evals/heldout/*.jsonl` | 36 / 45 / 40 | all |
| `scripts/skill-eval/{run.py,tasks.json,README.md,tasks/py-slug/*}`, `scripts/check-secrets.sh` | | all |
| `action.yml`, `server.json`, `hk.pkl`, `mise.toml` | | all |
| `.github/workflows/{ci,release,ports-npm,website}.yml` | 184 / 125 / 99 / 78 | all |
| `tests/skill.rs`, `tests/doctor.rs`, `tests/types_doc.rs` | 154 / 142 / 194 | all |

Also read for cross-checking: `tests/plugin.rs`, `tests/common/mod.rs` (head), `docs/evals.md`, parts of
`docs/STATUS.md` and `docs/how-it-works.md`, and the paths I followed into `src/harness.rs` (diff/settle),
`src/gate.rs`, `src/recording.rs`, `src/enable.rs`, `src/tolerance.rs`, `src/card.rs`, `src/audit.rs`.
The `directory/` folder (checked against `skills/` by `tests/plugin.rs`) was not read.

Experiments (scratch copy of the `async-rs` demo and a copy of the debug binary; nothing in the repo was touched, no cargo
run inside the repo): MCP `gate`/`diff`/`enable` result shapes with a failing and a passing port, a stale recording,
a deleted case, and a missing crate. They are cited as "run" below.

## Summary

- 0 CRITICAL, 2 HIGH, 8 MEDIUM (A4b-03 to A4b-10), 4 LOW (A4b-11 to A4b-14). The MCP server itself is carefully built; the weak points are what a green
  result leaves out and a few instructions that contradict the tool.
- **A4b-01 HIGH**: `enable` (CLI and MCP) switches a unit on, editing the user's sources, on `diff` N/N alone. It checks
  neither a stale recording, nor an edited recording, nor the cheat guard (`gate`). Run: `enable` succeeded on a crate
  whose original had changed since `record`.
- **A4b-02 HIGH**: `--float-tolerance` (up to 0.999...) and `--ignore-key-order` are saved by `record` and used silently by
  `diff`, `gate`, `enable` and `report`. No output says a tolerance is in force; "N/N cases match" is printed as usual.
- **A4b-03 MEDIUM**: every MCP tool answers `isError: false` for a failed verdict (`gate` `passed:false`, `diff` mismatches,
  `app_replay`, `app_lift`, `app_drift`). Run: failing `gate` gave `isError:false`; the progress message says "gate finished".
- **A4b-04 MEDIUM**: MCP `diff` never reports a stale recording, which the CLI `diff` does (exit 1). Run: 130/130, no warning.
- **A4b-05 MEDIUM**: `languages/c.md` tells the agent to delete a case from `cases.jsonl` by hand; `gate` then fails
  ("edited or removed"). Run.
- **A4b-06 MEDIUM** (CI): PHP, C#, Swift and Kotlin suites are never in a `PYTHON_ANYTHING_REQUIRE` list and have no demo
  gate in CI, so they can silently stop running; `release.yml` publishes on a tag with no test job.
- Evals: the probes prove "a Rust function was entered", not "Rust did the work" (documented in `docs/evals.md`); the harness
  graders are presence checks. The held-out set is well designed (no overlap with `examples.jsonl`, hard cases) but public.

## Findings

### A4b-01 [H1][H4] [HIGH] [CONFIRMED] `enable` does not check stale recording, edited recording or the cheat guard
- Where: `src/main.rs:1518-1590` (CLI `enable`), `src/mcp.rs:1243-1292` (MCP `enable`), `src/enable.rs` (no mention of
  gate, stale or tamper), `docs/how-it-works.md:43` ("Turns a gated ... port on"), `skills/python-anything/SKILL.md:215`
  ("switches a gated unit on").
- What happens: `enable` builds, runs `harness::diff`, and if `failed == 0 && missing.is_empty()` rewrites the original
  source files to call the Rust module. `harness::diff` has no stale or tamper check (`recording::stale` and
  `cases_tampered` are called only from `gate`, CLI `diff`, `go` and `map`). The `literals` (hard-coded results), `tests`,
  `size` and `panics` checks live only in `gate`. In SKILL.md `enable` is step 4, before "5. Done means gate passes".
- Failing scenario: (a) `record`, then the original is edited upstream; port still old; `enable` switches Rust on. Run: after
  appending a line to the original `pipeline.ts`, CLI `diff` printed "Stale recording" and exited 1, while MCP `diff` gave
  130/130 and MCP `enable` returned `"on": true` and wrote the block into the original; `gate` then failed on `recording`.
  (b) A port that returns the recorded results from a table (the agent can read `cases.jsonl` in the crate) passes `diff`
  N/N and `enable` rewires every caller to it; only `gate` would refuse.
- Evidence: `mcp.rs:1271-1280` `anyhow::ensure!(d.failed == 0 && d.missing.is_empty(), ...)` is the only precondition;
  `audit::switched` logs `forced` but not whether gate ever passed.
- Fix / verification: `enable` (unless `--force`, logged as forced) should require the same recording checks as `gate`
  (`stale`, `cases_tampered`) and the last `gate` for this `port.rs` hash to have passed in `rust/audit.jsonl`; fix the doc
  wording "gated" to match. Self-test: record, edit the original, `enable` must refuse; record, replace `port.rs` with a
  literal table, `diff` N/N, `enable` must refuse. Mitigations that exist: `go` runs gate first; the skill says to ask the
  user before enabling; the `forced` flag is audited.

### A4b-02 [H1][H4] [HIGH] [CONFIRMED by code trace; not executed on a numeric fixture] Tolerance and key-order loosening are unbounded, saved, and invisible in every verdict
- Where: `src/tolerance.rs:12-17` (`check` accepts any value in `[0, 1)`), `src/mcp.rs:998-1039` and `src/main.rs:1092-1101`
  (saved into the manifest), `src/harness.rs:1284`, `1411-1425` (`settle` applies the saved values),
  `src/gate.rs:962-963` (gate passes `None` and so reads the saved ones), `src/gate.rs` (no text mentions tolerance or
  key order), `src/card.rs` (REPORT.md prints `matched / cases` only).
- What happens: `record --float-tolerance 0.9` is accepted. `near()` is `|e-a| <= t * max(|e|,|a|,1)`, so with 0.9 any two
  floats of the same sign within a factor of about 10, and any two numbers in [-1, 1], match. Every later `diff`, `gate`,
  `enable`, `report` and `go` uses it without a word: `DiffOutcome` has no field for it, the CLI prints
  "N/N cases match", gate's `behavior` line is "N/N recorded cases match", the card shows "N / N". The same holds for
  `--ignore-key-order`. MCP `diff` also takes `float_tolerance` per run with the same silent result.
- Failing scenario: numeric port off by 30%; mismatches reported; agent runs `record <crate> --float-tolerance 0.5`
  (re-records the same cases, changes only the manifest) and the next `gate` is green. SKILL.md says "Never widen a
  tolerance" but nothing in the tool enforces it, and the skill itself teaches the flag.
- Fix / verification: cap the value (for example above 1e-6 needs `--i-know-this-is-wide`, logged), add
  `loosened: {float_tolerance, ignore_key_order, known_diffs}` to `DiffOutcome`, `GateOutcome`, the card and the audit log, and
  make gate print "(float tolerance 1e-9 in effect)" in the `behavior` detail. Test: port off by 10%, record with 0.5, assert
  gate output names the tolerance (and, with the cap, refuses).
- Related (LOW): the manifest is written *before* `harness::record` runs (`mcp.rs:1030-1052`, `main.rs:1092-1111`); a record that
  then fails leaves the loosened setting with the old cases.

### A4b-03 [H3] [MEDIUM] [CONFIRMED by run] MCP reports a failed verdict as a successful call
- Where: `src/mcp.rs:185-190` (`isError:false` for every `Ok`), `128-137` (progress text "<tool> finished"), `698-701` (gate description).
- What happens: `gate` returns `Ok(GateOutcome{passed:false})`, `diff` returns `Ok` with `failed > 0`, `app_replay` with failures,
  `app_lift` with `lifted:false`, `app_drift` with `drifted:true`, `go` with `stage: mismatch|gate_failed|slower`. All come back as
  `isError:false` and the progress notification says "gate finished". Only `go`'s description says to read a stage. Also,
  `diff.passed` is a count while `gate.passed` is a boolean, so `"passed": 607` and `"passed": false` sit side by side.
- Failing scenario (run): port with `upper` lowercasing: MCP `gate` gave `isError:false, structuredContent.passed:false` with one
  failing `behavior` check (607/900). A client or agent that gates on `isError` (the usual meaning) sees success.
- Fix / verification: add a top-level `verdict: "pass"|"fail"` (and `ok: bool`) to the structured result of `gate`, `diff`, `bench`
  (when rows fail), `app_replay`, `app_lift`, `app_drift`, `go`; say it in each description; word the progress message from it
  ("gate failed"). Test: one failing fixture per tool, assert `verdict`.

### A4b-04 [H1][H3] [MEDIUM] [CONFIRMED by run] MCP `diff` (and `report`, `enable`) never report a stale recording; the CLI does
- Where: `src/mcp.rs:1123-1155` vs `src/main.rs:1267-1275, 1342`; `src/card.rs` (no stale check); `docs/how-it-works.md:333` claims
  "`diff` reports a stale recording (and exits non-zero)".
- Failing scenario (run): after the original changed, CLI `diff` -> "Stale recording: ..." plus exit 1; MCP `diff` -> `total 130, passed 130,
  failed 0`, no warning. `report` would print a green "130 / 130" card for it. Agents mostly use MCP, so the documented safeguard
  does not reach them until `gate`.
- Related (LOW, run): MCP `diff` on a crate that does not exist says "no cases.jsonl in ... (run `python-anything record` first)" with
  `code:"failed"`, `next:null`; the CLI has a `bridge first` pre-check for exactly this (`main.rs:1236-1245`) and the MCP classifier's
  `no_recording` rule only matches "no recorded cases", so the hint is wrong and the code is not set.
- Fix / verification: move the stale/tamper lookup into `harness::diff_full` (so `diff`, `enable`, `report`, `bench`, MCP and CLI share it)
  and add `stale: Option<String>` to `DiffOutcome`. Test: record, edit the original, assert MCP `diff` has `stale` set.

### A4b-05 [H3][H4] [MEDIUM] [CONFIRMED by run] `languages/c.md` instructs hand-editing `cases.jsonl`, which `gate` refuses
- Where: `skills/python-anything/languages/c.md:10-12` ("remove that case from `cases.jsonl` by hand and tell the user"), against
  `SKILL.md:234-235` ("never weaken a test or the recording") and `src/recording.rs:316-330`.
- Failing scenario (run): deleting the first line of `cases.jsonl` gives gate `FAIL recording ... its 130 recorded lines were edited or
  removed (appending cases is fine); record again instead of editing the recording`. An agent that follows the C file gets a failed gate
  and then has no sanctioned way out; one that "fixes" it by regenerating `recorded-from.json` has learned to edit the recording's
  own integrity file. Same paragraph: "inputs recorded as `crash:` ... any result passes", so any port output is accepted for those.
- Fix / verification: replace with a tool path (`known-diffs.jsonl` with a reason, or an `--exclude`/skip list that `record` writes and `gate` reads
  and prints). Add a `tests/skill.rs` lint that fails when a skill file tells the agent to edit `cases.jsonl` or `recorded-from.json`.

### A4b-06 [H6] [MEDIUM] [CONFIRMED] CI can pass with whole language suites skipped; release publishes with no tests
- Where: `.github/workflows/ci.yml:54,75,115,151` (`PYTHON_ANYTHING_REQUIRE` lists), `tests/common/mod.rs:13-40` (missing runtime => skip with
  a note and pass), `tests/app.rs:396,430,892,923`, `tests/loop.rs:1881,2456`, `tests/swift.rs:169`, `tests/error_resolution.rs:13,142`;
  `ci.yml:106-110` (macOS demo gate loop); `release.yml:11-125`.
- What happens: `php`, `dotnet`, `swiftc`, `kotlinc` appear in no `PYTHON_ANYTHING_REQUIRE`. The workflows install none of them; coverage
  depends on what the runner image happens to hold, and a missing tool is a passing skip. The demo gate in CI covers only
  `async-rs, classes-rs` (TS), `c-*`, `go-strkit`, `java-text`, `python-textkit`, `ruby-textkit`: no PHP, C#, Kotlin, PowerShell or Swift fixture.
  `STATUS.md` lists those languages as tested. `release.yml` triggers on `v*`, checks only that the tag equals the `Cargo.toml` version, runs
  `cargo build --release`, then publishes to npm and crates.io (`needs: build`); there is no `cargo test`, no `needs:` on the CI run, and
  no check that `server.json`, `plugin.json` and `package` versions match.
- Fix / verification: list every language CI claims in `PYTHON_ANYTHING_REQUIRE` and install it (or move it to a job that does); add a
  final step that prints how many tests skipped for a missing runtime and fails over zero; make the release `needs` a test job (or
  verify the tag's commit has a green CI run); add a version-consistency test for `server.json`.
- Minor (same area): `ci.yml:25-31` skips the macOS job, the only job that gates demo ports and runs Go/Java/Ruby, for changes outside
  `src/ tests/ demo/ Cargo.* build.rs ci.yml` (e.g. `skills/`, `plugin/`, `action.yml`, `scripts/`). Skill text is `include_str!`d, but
  only `tests/skill.rs` on the Linux job covers it.

### A4b-07 [H3] [MEDIUM] [CONFIRMED] Tool annotations say "not destructive" for tools that edit the user's source files
- Where: `src/mcp.rs:409-411` (comment: "only app_lift rewrites files the user wrote"), `440-441` (`enable`, `disable` = `[false,false,true,false]`),
  `435-439` (`go` destructive false, though it calls `enable`), `src/mcp.rs:552-553` and `record --from-tests`.
- What happens: `enable` writes a block into each original source file; `disable` edits them back; `go` enables; `record` with `test_command`
  appends capture code to the original and restores it; `app_wire` for a library changes how the original package imports. `readOnlyHint`
  is false but `destructiveHint` is false and `openWorldHint` false for `enable`/`disable`, so a client that auto-approves non-destructive tools
  lets an agent rewrite sources without the confirmation SKILL.md.219 promises ("Ask the user before enabling: it edits their source files").
  A cancelled call (`notifications/cancelled`, `mcp.rs:66-70`) is dropped but the worker thread keeps running and finishes the edit.
- Fix / verification: `destructive: true` for `enable`, `disable`, `go`, and `record` with `test_command`; a test that each tool whose
  description contains "source file" is annotated destructive; honour cancel by killing the child process group.

### A4b-08 [H6][H1] [MEDIUM] [CONFIRMED by reading] GitHub Action: empty `crates` passes; unpinned; no toolchain
- Where: `action.yml:11-14, 23-37`.
- What happens: `for crate in $CRATES; do ... done; exit $status` with an empty `crates` (an empty expression output, `crates: ''`) iterates
  zero times and exits 0: a green "Python Anything gate" that gated nothing. `$CRATES` is unquoted (globs expand; a path with a space splits).
  `version` defaults to `latest`, so the checker changes under a pinned port. The action installs no Rust toolchain, Node, Python or Go; gate
  needs them (gate fails rather than skips, good, but the failure is about the runner, not the port). The gate-failure path itself is right:
  `|| status=1` then `exit $status`; STATUS.md's own run (607/900, exit 1) matches what I saw.
- Fix / verification: fail when no crate was gated (`[ "$n" -gt 0 ] || { echo ::error::no crate; exit 1; }`), read `$CRATES` with
  `while read`, default `version` to the action's own release tag. Test with an `act`/self-hosted run on an empty input.

### A4b-09 [H4][H2] [MEDIUM] [CONFIRMED by reading; documented in `docs/evals.md`] Eval probes prove a Rust function was entered, not that Rust computed the result
- Where: `evals/probes/ts.mjs:24-46` (counts any exported function of any Rust-marked addon), `evals/probes/py.py:123-151`,
  `evals/probes/go/main.go:66-70` (`runtime.NumCgoCall()` rises for any C call), `evals/score.py:163-168, 199-204` (marker = substring in
  the binary: `rust_panic`, `/rustc/`, ...).
- Failing scenario: a TS module computes everything in JS and calls an exported no-op of a napi crate on each call: every probe row has
  `native == calls`, `rust_loaded` is true, `runs_in_rust` is true, and the driver output is exact. For Go, any cgo call plus the literal
  `"/rustc/"` in the binary (Go string constant) satisfies it. A Rust function that `exec`s the original passes too. `docs/evals.md`
  states the first limit ("a port that calls a trivial Rust function ... would pass"); the marker and shell-out variants are not stated.
- Fix / verification: add a "poison" pass to the probes: the wrapper that already counts the call returns a sentinel (or throws) instead
  of calling the Rust function; the share of held-out calls whose observable result is unchanged is the share Rust did not compute, and
  `runs_in_rust` requires it to be ~0. Add an exec trace (`strace -f -e execve`, or `RLIMIT_NPROC`) around the driver run and fail on any child
  `node`/`python3`/`go`. Test with a hand-made no-op-ping workspace for each case, expected `runs_in_rust: false`.
- Harness graders (`evals/*/graders/*.md`): `rust-crate` is "any `Cargo.toml` exists", `gate-run` is a regex over the Bash input
  (`python-anything[^"]*\bgate\b`: matches `echo python-anything gate` or `gate --help`, not a pass), `skill-loaded` is a tool use. `docs/evals.md` calls the
  last two "an indicator, not part of the score", so this is consistent; just do not read them as outcomes. `score.py` is manual, not in CI;
  STATUS.md says "no agent has run the current prompts", which matches.
- Held-out set: sound design (zero overlap with `examples.jsonl`, 36-45 hard calls per case; I checked all three), never copied into the workspace
  (`scaffold.sh` copies only `original/`), compared one process per call. It is public in the repo, so it holds only until a model has seen it;
  rotate or generate a fresh sample per run from a seed.

### A4b-10 [H2] [MEDIUM] [CONFIRMED by reading] `scripts/skill-eval/run.py` "passes" without checking the task function was ported
- Where: `scripts/skill-eval/run.py:78-83`, `tasks.json` (prompt "Port `slugify` ... keep `count_words` in Python").
- What happens: a run passes when any `rust/*/Cargo.toml` exists and `gate` exits 0 on all. `bridge --keep slugify` (or bridging only
  `count_words`) yields a green gate with the asked function untouched. Nothing checks that the original's callers use Rust either.
  Skill comparisons by "gate pass rate" would be inflated by that path. README says no result is claimed, which is honest.
- Fix: also require `slugify` in the crate manifest's non-kept exports and a post-run `pytest` through the enabled module.

### A4b-11 [H3] [LOW] [CONFIRMED] `doctor` is silent about things it does not check, and can call a working setup missing
- Where: `src/doctor.rs:290-473` (`cc`: `required: false`), `99-105` (`grade`: ran with an unparsed version => `Ok`),
  `931-1036` (agents), `819-840`.
- `cc` is optional, but on Linux and macOS `cargo build` of any bridge links through `cc`; without it doctor says "Everything required is in
  place" and the first `build` fails. A runtime whose banner has no version is graded `ok` even with a minimum. The MCP check proves
  `initialize` and `tools/list` answer, not a tool call. Claude Code is judged only by `~/.claude.json` top-level `mcpServers` and
  `~/.claude/skills/python-anything`: a plugin install (`plugin/.mcp.json`, skill in the plugin cache) or a project-scoped server reads
  "missing", `required: true`, exit 1, though it works. No check for the target runtime of the *ported* app beyond the banner.
- Fix: make `cc` required where Rust links through it; report `unknown` (not `ok`) when the version cannot be parsed; accept
  `claude plugin list`/project `.mcp.json` entries.

### A4b-12 [H3] [LOW] [CONFIRMED] Small contradictions between prompts, skill and CLI
- `mcp_prompts.rs:19` lists languages without `swift` (the file exists and `language_file` accepts it).
- `SKILL.md:168-174` tells every language to run `bench`; `languages/swift.md:6` says there is no `bench` for Swift.
- `mcp.rs:174-178` instructions: "analyze -> ... -> shadow (skip for PHP, C#, PowerShell, Swift) -> gate" never mentions `enable`, `fuzz`, `map`;
  `SKILL.md` never mentions `fuzz` (the one tool that finds what recording missed) or `package`.
- `initialize` echoes whatever `protocolVersion` the client sent (`mcp.rs:166`) instead of the one it supports.
- `tests/skill.rs` checks command names and links only; flags are not checked. I ran every `--flag` in the skill files against every
  `--help`: all exist (only `--urls`, a dotnet flag, does not). Cheap to add as a test.
- `whole-app.md:86-95` has subagents write `rust/research/<topic>.md` "citing the source of every claim"; nothing checks the citations.
  `mcp_prompts::get` appends `rust/RULES.md` of the repo verbatim into the prompt (a repo-controlled instruction channel; by design).

### A4b-13 [H6][H2] [LOW] [CONFIRMED] `ports-npm.yml` "compare with the originals" is one sample each and both sides may be empty
- Where: `.github/workflows/ports-npm.yml:206-219`. One `x.ts` (Prettier) and one `y.js` (ESLint, both sides `|| true`) are diffed. A front
  door that falls back to the original for the whole input passes, and an ESLint run that prints nothing on both sides passes. The file checks
  the package installs and the binary is an ELF, not that the Rust path ran. The workflow says nothing is published, which is true.
- Fix: assert the fallback counter is below 100% for the sample, and that the ESLint output is non-empty.

### A4b-14 [H5] [LOW] [WEAK] Unpinned tooling and environment-dependent defaults
`mise.toml` has `go = "latest"`, `pkl = "latest"`; the action `version: latest`; CI `rust-toolchain@stable`, `setup-go: stable`, `msrv` job 1.97
while `doctor` requires cargo 1.97.0 (consistent). `check-secrets.sh` word-splits file names (`for f in $files`) and only runs where hooks are installed
(CI runs `--all`, good). `setup.rs` says "Set up python-anything" in the text even when every row is `unchanged`.

## Verification improvements for this area (ranked)

1. Put the looseness in the verdict (A4b-02): `loosened` object in `DiffOutcome`/`GateOutcome`/card/audit; cap tolerance; test with a port 10% off.
2. One shared "is this recording still the recording" check inside `harness::diff_full` (stale + tamper), used by CLI, MCP, `enable`, `report`, `bench`,
   and require a passing gate for the same `port.rs` hash before `enable` without `--force` (A4b-01, A4b-04). Mutation self-tests: edit the original;
   replace the port with a literal table; both must fail `enable`.
3. MCP verdict field (`verdict`, `ok`) plus a per-tool failing-fixture test; progress text from the verdict (A4b-03).
4. Skill lints in `tests/skill.rs`: no instruction to edit `cases.jsonl`/`recorded-from.json`; every `--flag` exists; each tool name in SKILL.md exists in `tools/list`
   and vice versa; every language file has the section list the others do (A4b-05, A4b-12).
5. CI: `PYTHON_ANYTHING_REQUIRE` for every language claimed + install steps; fail when any test skipped for a missing runtime; release `needs` tests (A4b-06).
6. Probe poisoning and exec tracing in `evals/score.py`; a no-op-ping workspace per case as a negative control; generate held-out calls from a seed (A4b-09).
7. Action: fail on zero crates gated; pin version (A4b-08). Destructive annotations (A4b-07).

## Things checked and found sound (so nobody re-checks them)

- MCP transport: newline JSON-RPC, one writer thread owns stdout (no interleaved lines), parse errors answered with `-32700`, panics become `-32603`
  and the progress notice says "failed"; cancelled calls get no response and no progress after cancel (`mcp.rs:98-143`, tested). Nothing library-side prints to
  stdout (grep of `src/` outside `main.rs`).
- MCP argument handling: wrong-typed arguments are refused by name instead of dropped (`opt_*`, tested); `enable` refuses `partial` with `only`/`force`; stale build is
  refused by `diff` ("is older than the crate's sources") - seen when a pipelined `diff` raced a `gate`.
- Failure classification: `invalid_arguments` is checked first so quoted values cannot read as timeouts; stderr/first line of cargo failures are kept in `message`.
- CLI exit codes: `diff` (failed or stale), `fuzz`, `gate`, `app replay`, `app wire`, `front-door`, `lift`, `drift`, `shadow`, `map --check`, `doctor`, `go` (mismatch,
  gate_failed, slower) all exit non-zero on a bad verdict; `go` `waiting_for_port` exits 0 by design. Missing exports count in `failed` (harness driver sets
  `summary.failed++` and compares `{missing:true}` against a recorded result).
- `gate` really fails on a removed recorded line and on a stale recording (run); `known-diffs` entries are counted and listed on the card.
- `go` enables only after diff, gate and bench pass (`how-it-works.md:105`; I did not run `go`). Descriptions I compared with the CLI match flag for flag
  (`record`, `diff`, `enable`, `app_*`), apart from the points above.
- `plugin/skills` equals `skills` byte for byte (`diff -r`, and `tests/plugin.rs`); plugin, `server.json` and `Cargo.toml` all say 5.0.2.
- `setup`: files that do not parse are left alone, symlinks and permissions kept, backup made, remove touches only our entries; doctor reads back the same shapes.
- Skill text vs CLI: every command, `app` subcommand and `--flag` named in the skill files exists; links resolve. The loop order in the instructions matches the CLI help.
- `evals/score.py`: compares parsed JSON with key order and int/float type where the language has them, one process per call, builds the original fresh,
  checks the driver bytes, re-runs `gate` itself (never trusts the agent's report); a workspace with no crate shows gate "-", not a pass.
- `scripts/check-secrets.sh` patterns and placeholder exemptions work as written; CI runs it with `--all`.
- `release.yml` tag-vs-`Cargo.toml` check, `--locked` builds, `--verify-tag`, trusted publishing: fine as far as they go (see A4b-06 for what is missing).
