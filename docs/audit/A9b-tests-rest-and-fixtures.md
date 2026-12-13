# Test quality, part 2: the other integration tests, inline test modules, fixtures  (audit id A9b)

## Scope and coverage ledger

Everything below was read with the Read tool, start to end, unless a range says otherwise.
A9a owns `tests/loop.rs`, `http.rs`, `native.rs`, `fuzz.rs`, `switch.rs`, `analyze.rs` and `tests/common`. I did
not read those in full. I read `tests/common/mod.rs` (104 lines, needed for the skip rules), the cheat-guard test
at `tests/loop.rs:2560-2777`, and `tests/switch.rs:575-617`. For the rest of A9a's files I only listed test
names and grepped for assertion shapes (named in the table when I rely on it).

| File | Lines read |
| --- | --- |
| `src/app.rs` `#[cfg(test)]` | 3205-3995 (all) |
| `src/profile.rs` `#[cfg(test)]` | 2305-3891 (all) |
| `src/bridge.rs` `#[cfg(test)]` | 2060-2632 (all; 2060-2078 is a test inside a generated-code string, not a repo test) |
| `src/mcp.rs` `#[cfg(test)]` | 1416-1425 and 1427-2397 (all) |
| `src/harness.rs` test modules | 2833-3358 (`tests` and `verdict_tests`, all) |
| `tests/` read in full (11,251 lines) | `app`, `app_fresh`, `app_stale`, `android_device`, `audit`, `c_pointers`, `c_structs`, `card`, `diff_before_build`, `diff_missing_folder`, `doctor`, `effects`, `end_state`, `error_resolution`, `float_files`, `go_internal_packages`, `go_mod_directives`, `go_module_paths`, `go_record_cgo`, `go_unsigned`, `java_package_declaration`, `java_replay`, `library`, `mime`, `missing_crate`, `overloads`, `package`, `plugin`, `port_map`, `powershell`, `profile`, `record_cwd`, `record_timeout`, `recording`, `report`, `rules`, `ruby_recording`, `sandbox`, `skill`, `state_through_calls`, `swift`, `tools`, `types_doc`, `untyped_js_types` |
| Fixtures | `tests/fixtures/*`: all 31 folders listed and counted (files, source lines), searched for `.rs`/`Cargo.toml`/`cases.jsonl`/manifests, and for time/random/hash use. Opened: `cli/ts`, `python/.../words.py`, `http/python`, `swift-package/**`, `mini` file list, `rust/audit.jsonl`. The other fixtures were counted and grepped, not read line by line. |
| Docs/CI | `docs/how-it-works.md` (all), `.github/workflows/ci.yml` lines 30-175, `CONTRIBUTING.md` 44-52 and 186-194 |
| Source I traced to confirm a claim | `src/harness.rs` 780-840 and 1435-1460 (stale build), `src/main.rs` 1518-1570 (`enable`), `src/front_door.rs` 1135-1200 (`wire` gate), `src/gate.rs` 558-640 and 900-1060 and 1105-1200, `src/enable.rs` 50-120 and 205-300, `src/audit.rs` 200-215, `src/process.rs` 499-521, `src/harness.rs` 1725-1750 (traps), `src/risks.rs` 360-420 |

No `cargo` command was run in the repository. I used the existing `target/debug/python-anything` binary
(read-only commands, in the scratchpad) for two small experiments, described in A9b-05 and A9b-09.

## Summary

- No test in this area is outright broken, and the planted-bug tests that exist are good: wrong C ports
  (`c_structs`), a Swift grapheme and overflow port, a PowerShell case-fold port, a doubled email, a doubled DB row,
  a Python/TS library stand-in that changes `!` to `?`, a float tolerance of 1e-4 against a shift of 1e-2.
- The big gap is that **the two headline "refuses" claims have no test at the level where the refusal happens**:
  `enable` without `--force` (logic is in `src/main.rs`, never exercised) and `app wire` without `--skip-gate`
  (the failing-gate branch is never exercised). All `enable` tests in `audit.rs` pass `--force`.
- `diff`'s "a forgotten `build` would test the previous port" guard has **no test**, and its code covers only 6 of
  the crate shapes (not wasm, Go, Ruby, Java, Kotlin, C). It also only looks at `src/*.rs` and `Cargo.toml`.
- Silent skips: CI requires only `node,cargo` on Linux and `node,python3,go,ruby,java,cc,cargo,pwsh` on macOS.
  PHP, C#, Kotlin, Swift, Android, `npm` and the sandbox tool are never required, and some skips bypass
  `common` entirely. STATUS.md discloses this for Kotlin and C#; it does not for PHP or the Linux sandbox.
- One test writes into the source tree: `tests/swift.rs` runs `gate` with the fixture as the repository, which
  appends to the **committed** `tests/fixtures/swift-package/rust/audit.jsonl`. That file already holds a macOS
  temp-folder path, although the docs promise the audit log "holds no ... absolute path".
- Several `mcp.rs` inline tests assert only `.is_err()` on calls that fail anyway (no manifest at `"."`), so they
  cannot tell a type check from a missing manifest.

## Findings

### A9b-01 [H1] [MEDIUM] [CONFIRMED] `enable` refusing on a recorded mismatch, and `app wire` refusing on a failed gate, are never tested

- Where: refusal logic `src/main.rs:1545-1556` (`enable`: "N/M recorded cases match; switch it on once they all do");
  `src/front_door.rs:1147-1162` (`wire`: "does not pass gate ... fix it before wiring"). Docs:
  `docs/how-it-works.md` loop table, "6. Switch" ("It refuses while a recorded case differs") and the whole-app
  diagram ("gate passes, so the unit answers in Rust").
- What happens: `python_anything::enable::enable()` (the library function every test calls) is `enable_only(None)` and
  does **not** diff. The diff-then-refuse step lives only in the CLI arm in `main.rs`. `tests/audit.rs` calls the CLI
  five times and every call is `enable --force`. `tests/switch.rs:602-615` runs `enable` with and without
  `--force`/`--only`/`--partial` but only on a Go crate, to assert the "use the shadow module" error, and it asserts
  that "recorded cases match" does **not** appear. `tests/card.rs` and the `switch.rs` Python/TS tests call the library
  function. For `wire`, `skip_gate: true` is used in `tests/app.rs` (3 places), `tests/http.rs:1184`, and in
  `tests/library.rs` for 2 of 3 uses; the one `skip_gate: false` case (`a_c_library_lifts_to_one_pure_rust_crate`)
  asserts `wired.gate == Some(true)`, a pass, never a refusal.
- Failing scenario: someone deletes the `if d.failed > 0 || !d.missing.is_empty()` branch in `main.rs` (or
  `if !outcome.passed` in `wire`). Every test in the repository stays green. `enable` then switches a failing port on
  for every caller; `wire` wires a port that fails gate.
- Evidence: `main.rs:1545` `if !force { harness::build(...)?; let d = harness::diff(&diff_opts)?; if d.failed > 0 || !d.missing.is_empty() { bail!(...) } }`;
  `grep -rn '"enable"' tests/*.rs` gives only `audit.rs` (all `--force`) and `switch.rs:602`.
- Fix: two CLI-level tests. (1) bridge `mini`'s `util.ts`, record, put an all-stub port.rs, build, run
  `python-anything enable <crate>` and assert exit != 0, stderr contains "recorded cases match", and the original file
  is byte-identical (no marker block, no `audit.jsonl` line). Then fix the port, re-run, assert success. (2) call
  `front_door::wire` with `skip_gate: false` on a unit whose `port.rs` has an unformatted line; assert
  `Err` containing "does not pass gate (fmt)" and that `state.units` did not change. Cheap, and node-only for (1).
  Also move the diff-then-refuse step into `enable.rs` so the library entry point cannot skip it.

### A9b-02 [H1] [MEDIUM] [CONFIRMED] The "stale build" guard on `diff` has no test and covers only some crate shapes

- Where: `src/harness.rs:789-806` (`stale_build`) and `:1443-1454`.
- What happens: before `diff`, if the built library is older than `Cargo.toml` or any `.rs` under `src/`, it bails with
  "is older than the crate's sources, so diff would test the previous port". The `match manifest.kind` has arms for
  napi, PyO3, and `Ffi` for PHP, C#, PowerShell and Swift. The `_ => return None` arm covers wasm
  and every other `Ffi`/`CAbi` language: Go, Ruby, Java, Kotlin, C. For those, `diff` after an edit of `port.rs`
  without `build` replays the old binary and can report all cases matching. Also, only the crate's own `src/` is
  compared, so a port that lives in a dependency crate (the case `docs/pitfalls.md` "gate checked less than it seemed
  for a split port" describes) does not trigger it for any kind.
- Failing scenario: Go unit, `record`, `build`, `diff` (all pass). The agent now breaks `port.rs` or ports another
  function, forgets `build`, runs `diff`: it passes (or fails) on the previous binary and says nothing. `gate` is safe
  (it runs `harness::build` first, `gate.rs:910`), but the docs loop and the skill both put `diff` before `gate`.
- Evidence: `grep -rn "sources_newer_than\|stale_build\|older than the crate" tests` is empty; the only references are
  in `src/` (`harness.rs`, `package.rs`, `android_device.rs`, `mcp.rs:340` error-code mapping).
- Fix: a test per shape with `std::fs::File::set_modified` (or write the library first, then touch `src/port.rs`):
  assert the error for napi and PyO3 (tests/common::mark_built already writes the empty marker), and decide the policy
  for the `None` shapes. Cheapest real fix: make `diff` itself check that the `target/release` library for CAbi/Ffi
  and `pkg/` for wasm is newer than `src/**/*.rs`, `Cargo.toml` and any path dependency listed in `Cargo.toml`.

### A9b-03 [H5/H2] [LOW-MEDIUM] [CONFIRMED] A Swift test writes into the tracked fixture and leaks a machine path into the committed audit log

- Where: `tests/swift.rs:167-263` (`a_target_records_diffs_and_gates`); committed file
  `tests/fixtures/swift-package/rust/audit.jsonl` (in `git ls-files`, added by commit `ffcdff7`).
- What happens: the test bridges with `root = tests/fixtures/swift-package` and `out = <temp>`; `gate` then appends
  to `<manifest.root>/rust/audit.jsonl`, which is inside the repository checkout. The committed line reads
  `"crate_dir":"../../../../../../../../../private/var/folders/0h/fq2gb_pj68z3c53wf8wjqg1r0000gn/T/python-anything-swift-10958"`
  (a macOS per-user temp folder, via `audit::relative`, `src/audit.rs:206-212`, which prints `../` plus the rest when
  the crate is outside the repo). Every local run of this test on a Mac appends another line to a tracked file.
- Why it matters: `docs/how-it-works.md` says the log "holds no user name, email or absolute path ... meant to be
  committed". `scripts/check-secrets.sh` only matches `/Users/`, `/home/` and `C:\Users\`, so `/private/var/folders/...`
  passed the hook and `check-secrets --all` in CI. `docs/pitfalls.md` "A local path reached a committed manifest" is
  the same class of mistake.
- Fix: copy the fixture into a temp repo first (as `powershell.rs` and `audit.rs` do), and have `audit::relative`
  record only a crate folder inside the repository (else just the crate name). Add `/private/var/folders/` and
  `/var/folders/` and `/tmp/` to the secrets script, and delete the tracked file. Assertion to add to `audit.rs`:
  gate a crate whose folder is outside the repo and assert the line contains no `..` segment.

### A9b-04 [H6] [MEDIUM] [CONFIRMED] Large parts of the suite skip silently in CI; some skips bypass the `PYTHON_ANYTHING_REQUIRE` mechanism

- Where: `.github/workflows/ci.yml` lines 54, 75, 115, 151; `tests/common/mod.rs`; `src/profile.rs:2679-2685`;
  `src/harness.rs:3013-3017`; `tests/profile.rs:119`; `tests/sandbox.rs:13-21`; `tests/go_unsigned.rs:81-84`;
  `tests/untyped_js_types.rs:71`.
- What happens: `common::have(x)` fails the test only if `x` is listed in `PYTHON_ANYTHING_REQUIRE`. CI lists
  `node,cargo` (Ubuntu `check`), `node,python3,go,ruby,java,cc,cargo,pwsh` (macOS), `node,python,go,ruby,java,cargo`
  (Windows, 5 test targets only), `pwsh,cargo` (PowerShell job). Runtimes the tests probe that no job requires or
  installs: `dotnet` (4 call sites), `php` (3), `kotlinc` (1), `swiftc` (1), `npm` (1), plus Android device/SDK and the
  sandbox tool (`bwrap`; the workflow never installs it, and Ubuntu 24.04 runners restrict unprivileged user namespaces,
  so `sandbox_ready()` may fail there; not verified here). Other skips do not go through `common` at all: the inline
  `node_writes_profile_to_a_temp_path_with_spaces` (profile.rs) returns if `node` is absent; the inline
  `the_js_codec_keeps_marker_shaped_data_and_typed_arrays` (harness.rs) returns if `Command::new("node")` fails to
  spawn; `tests/profile.rs::profile_node_workload_finds_hot_function` returns for node < 24 (while the Python twin
  `expect`s Python); `go_unsigned` and `untyped_js_types` run their bridge half and silently drop the record/diff half.
  A skip prints one `eprintln!` line that `cargo test` hides unless `--nocapture`.
- Scale: `docs/STATUS.md` rows for Kotlin and C# say "CI skips it", so that part is disclosed. Not disclosed: PHP, the
  Linux `--sandbox` guarantee (the two sandbox tests that assert "no network, source read-only" run only where
  `sandbox_ready()` succeeds), and the fact that the Ubuntu job (the one every PR runs) exercises Python/Go/Ruby/Java only
  if the runner image happens to ship them. CONTRIBUTING.md "CI does this" is true only for the listed set.
- Failing scenario: a runner image drops `php` or `dotnet`; every PHP/C# test turns into a no-op; CI is green;
  STATUS.md still says "Tested".
- Fix: (1) make `missing()` append `<runtime>` to a file under `CARGO_TARGET_TMPDIR`, and add one last test
  (or a CI step) that reads it and compares against an allow-list in the repo (`tests/skips.allowed`); a new skip
  then fails CI. (2) Route the inline node checks and `sandbox_runs()` through `common`. (3) Replace the bare
  `return` after the bridge half in `go_unsigned`/`untyped_js_types` with the same helper. (4) Add `php` and
  `dotnet` to the macOS `PYTHON_ANYTHING_REQUIRE` if the image has them, install them otherwise.

### A9b-05 [H1] [LOW-MEDIUM] [CONFIRMED] Vacuous `.is_err()` assertions in the MCP argument tests

- Where: `src/mcp.rs:2180-2190` (`app_record_rejects_non_string_array_effect_response`), `:2207-2210`,
  `:2321-2327` and `:2337-2339` inside `numeric_args_reject_wrong_types_negatives_and_overflow`.
- What happens: e.g. `call("diff", {"crate": ".", "float_tolerance": "1e-9"}).is_err()`,
  `call("fuzz", {"crate": ".", "seed": "42"}).is_err()`, `call("app_record", {"repo": ".", "args": "db.json"}).is_err()`.
  `"."` is the repository root, which has no `python-anything.json`, so these calls fail whatever the argument types are.
  Experiment (scratchpad, existing debug binary): in an empty folder, `python-anything diff . --float-tolerance 1e-9`
  exits 2 with "reading .../python-anything.json (run `python-anything bridge` first)"; the same for `fuzz . --time 10` and
  `bench . --min-ms 5`. The same applies to the valid-typed value, so the assertion cannot see the type check.
- Failing scenario: the regression issues #671-#686 describe (a wrong-typed value silently dropped by `as_str()`,
  e.g. `"seed": "42"` read as "no seed") comes back in `fuzz`/`diff`/`bench`; these assertions stay green. The helpers
  `opt_u64`/`opt_f64`/`opt_bool` are tested directly, which is why the impact is limited to the wiring from `call()`.
- Also: `repo: "."` with `app_record` means that if validation ever moves after the run, the test records the project's
  own root (writes `./rust/app-cases`), outside a temp dir.
- Fix: assert the message (`assert_eq!(err.to_string(), "`seed` must be a non-negative integer, not \"42\"")`, as the
  neighbouring tests do) and point `crate`/`repo` at a fresh temp folder.

### A9b-06 [H2/H1] [LOW-MEDIUM] [CONFIRMED] The regex-trap mitigation in "What it can't catch" is untested end to end and narrower than documented

- Where: `src/harness.rs:1739-1741`; `src/risks.rs:363-418` (`REGEX_TRAPS`, `uses_regex`); docs "Regexes" bullet.
- What happens: only `uses_regex` detection has a unit test (`finds_regex_use`). No test records a unit that uses a
  regex and asserts `cases.jsonl` contains `"Iı İi"` or the Kelvin sign. The code adds the traps only when
  `regex && t == RType::Str`, so a parameter typed `string | undefined` (`Option<String>`), `string[]`, an
  `Option<&str>`/`Vec<String>` or a struct field gets none. The docs say the traps go to "every function in a file that
  uses regexes".
- Failing scenario: `function slug(text?: string)` using `/\w+/g`: no Turkish dotless i, no Kelvin sign is ever sent;
  a port with Rust's Unicode-aware `\w` passes every recorded case.
- Fix: a unit test on `harness::trap_cases`-equivalent (the function at `harness.rs:~1700`) that feeds a `string`,
  an optional string and a `string[]` parameter with `regex = true` and asserts the trap strings appear for each; then
  extend the code to reach optional and list-of-string types.

### A9b-07 [H4] [MEDIUM] [PLAUSIBLE] The cheat-guard tests cover one evasion form of each guard

- Where: `tests/loop.rs:2673-2777` (`gate_catches_hard_coded_results_edited_recordings_and_removed_tests`) and
  `src/gate.rs:558-640` (`literals_check`); docs "What gate refuses to count".
- What the test does cover: three 8+ char recorded strings in a `match` arm fail, the `// recorded-literal:` comment
  passes, removing the first line of `cases.jsonl` is detected, appending is allowed, a drop from 2 to 1 assertion
  fails `tests_check`. Unit tests in `src/gate.rs` (`scan_finds_literals_*`, `common_numbers_are_never_suspicious`,
  `literals_fail_from_three_*`, a `cases.jsonl` mention test near `gate.rs:430`) cover numbers and comments.
- What no test covers (code paths read, not run): a table in a second file loaded with `include_str!("../t.json")`
  or `include_bytes!` (only the three `RECORDING_FILES` names are flagged; the scanner reads `src` Rust text, not the
  included file); a table written into one of the files `port_files` skips as "generated bindings"
  (`gate.rs:94-103`: `lib.rs`, `js.rs`, `pinned.rs`, `pyconv.rs`, `pynum.rs`, `rbconv.rs`, `utf16.rs`, `wire.rs`; the
  agent can edit `lib.rs`, and the literals, size and unported scans never look at it); recorded bools, short strings (< 8 chars), arrays and objects (the `recorded.strings` / `numbers`
  sets only hold strings and numbers); a recorded string built with `concat!`/`format!` pieces or `\u{..}` escapes;
  an `#[ignore]` added (the docs say "more ignored" fails; no test); an edited (not removed) first line of
  `cases.jsonl` (the hash should catch it, no test); `literals_check` returning `None`, which omits the check and
  prints nothing, when `recorded_values` cannot read the recording.
- Fix: parametrise the loop.rs test over those variants and assert `check.passed == false` for each the docs
  promise; for the ones the guard cannot catch (bools, short strings), add them to the doc's "can't catch" list so the
  claim matches the check.

### A9b-08 [H3] [LOW] [CONFIRMED, currently harmless] The skill test checks command names, not flags

- Where: `tests/skill.rs:95-135` (`every_command_the_skill_names_exists`).
- What happens: it takes the word after `python-anything` (and after `app`) and checks it is a subcommand. Flags in
  `SKILL.md` and `languages/*.md` are not checked. Experiment: I extracted every `--flag` from
  `skills/python-anything/**/*.md` (35), ran `--help` for every top-level and `app` subcommand with the existing binary
  and looked each one up: all 35 exist except `--urls`, which is a flag of the user's `dotnet` server in
  `whole-app.md:129`. So today the skill is consistent; nothing keeps it so.
- Fix: extend the test to look up each `--flag` on a line that starts with `python-anything <sub>` in that
  subcommand's `--help` text.

### A9b-09 [H1] [LOW] [CONFIRMED] Tests named after real ports use a stand-in that is the original

- Where: `tests/library.rs` `a_ts_library_moves_unit_by_unit` (`STAND_IN` JS reimplementing `shout`/`initials`) and
  `a_python_library_keeps_what_cannot_move` (the "port" is the original's `words.py` + `stack.py` concatenated, with an
  empty `_native.abi3.so` marker).
- What happens: `replay.passed == replay.total` there is guaranteed by construction. These tests check plumbing
  (shadow modules, kill switch, fallback names, `pub use`, lift blockers), and they do: a changed stand-in
  (`+ '!'` to `+ '?'`) makes exactly `text: shout` fail. The name and the assertion text read as if a Rust port were
  verified, though. Only `a_c_library_lifts_to_one_pure_rust_crate` (a real Rust port, gate, lift) is end to end.
- Fix: a comment at the top of the file, or rename; no code change needed.

### A9b-10 [H6] [LOW] [CONFIRMED] Kotlin has no test where a correct Rust port passes `diff`

- Where: `tests/loop.rs:1836-1910` (`kotlin_functions_bridge_record_and_diff`, read only through its assertions) and
  the STATUS.md Kotlin row ("Tested ... bridge, record and diff").
- What happens: the diff step asserts `diff.passed == 0` for an all-stubs port. No other file mentions Kotlin
  record/diff (`grep -l kotlin tests/*.rs`: `analyze`, `android_device`, `loop`, `overloads`, `state_through_calls`,
  `types_doc`). Go has the same stub-only check in `loop.rs`, but `go_unsigned.rs` adds a real passing port. Every
  Kotlin e2e test also needs `kotlinc`, which no CI job installs.
- Fix: one Kotlin test with a correct hand-written port that passes, and its planted-bug twin.

## Doc claim to test table

"Doc" = `docs/how-it-works.md` ("What gate refuses to count", the gate row of the loop table, "What it can't catch",
"Switch a port on and off"). "Level" says where the test acts: **e2e** = through `gate::gate`/CLI/`wire`/`diff`,
**fn** = on the single check function, **unit** = pure helper. A9a files are cited by name only (not read in full).

| Claim | Test that proves the tool catches it | Level | Verdict |
| --- | --- | --- | --- |
| gate: `fmt` | none (only `fix_for` text, `src/gate.rs` test `failed_checks_say_what_to_run`) | - | NONE |
| gate: `clippy -D warnings` | none | - | NONE |
| gate: `cargo test` fails | none | - | NONE |
| gate: tests count / assertions drop | `tests/loop.rs:gate_catches_hard_coded_results_edited_recordings_and_removed_tests` (2 -> 1 assertion) | fn | covered; fewer `#[test]`s and more `#[ignore]` not asserted |
| gate: `unsafe` without `// SAFETY:` | `src/gate.rs:requires_safety_comments`, `unsafe_pass_detail_*` | unit | covered at unit level only |
| gate: nothing unported | `src/gate.rs:counts_every_kind_of_stub`, `ported_check_counts_*`, `missing_port_source_fails_the_ported_check`; stub ports fail `diff` in `tests/native.rs:unported_stubs_never_match_in_{typescript,python,...}` (A9a) | unit + diff | covered; no `gate()` e2e |
| gate: recorded failing case for every error path | `src/error_paths.rs:finds_where_the_original_fails_in_each_language`, `error_cases_detail_*` | unit | covered at unit level; `loop.rs:go_packages_*` asserts the passing side only |
| gate: no `unwrap`/`expect`/`panic!` where the original errors, `// INFALLIBLE` | `src/error_paths.rs:panics_outside_tests_and_markers_are_found` | unit | covered at unit level |
| gate: build | none needed | - | trivial |
| gate: API (missing exports) | none for the `api` check; `diff.missing` is used by `tests/loop.rs:benchmark_marks_functions_whose_cases_do_not_match` (A9a) | - | NONE at gate level |
| gate: behavior (all recorded cases) | `tests/fuzz.rs:fuzz_finds_a_mismatch_the_recording_missed_and_keep_makes_gate_fail` (A9a) | e2e | covered |
| gate: `known-diffs.jsonl` entry that no longer differs | `src/recording.rs:known_diffs_pass_only_with_the_listed_result` asserts `stale_known.len() == 2` | unit | the `known diffs` gate check itself: NONE |
| gate: recording stale (original changed) | `tests/recording.rs:a_changed_original_makes_the_recording_stale` (calls `recording::stale`, Python only) | fn | `diff` warns+non-zero exit, gate failing, `map --check` exit 1: NONE |
| gate: recording altered/removed | `tests/loop.rs:gate_catches_hard_coded_...` (`cases_tampered`: first line removed detected, append allowed) | fn | covered for removal; edit in place: NONE |
| gate: size (<= 3x + 50) | none (only the singular wording) | - | NONE |
| gate: cheat guard `literals` | `tests/loop.rs:gate_catches_hard_coded_...` (3 strings, escape comment); `src/gate.rs:scan_finds_literals_outside_comments_and_tests`, `common_numbers_are_never_suspicious`, `literals_leave_out_recorded_error_text`, `literals_fail_from_three_*` | fn + unit | one evasion form only (A9b-07) |
| gate: mention of `cases.jsonl` fails | `src/gate.rs` test near line 430 (`include_str!("../cases.jsonl")`) | unit | covered |
| diff: a forgotten `build` would test the previous port | none | - | NONE (A9b-02) |
| enable refuses while a recorded case differs | none; `--force` skips it in every test | - | NONE (A9b-01) |
| `--only`/`--partial` pick matching functions | `src/enable.rs:select_matching_handles_partial_and_only_modes` | unit | covered |
| disable restores files byte for byte | `tests/switch.rs:disable_after_enable_only_*`, `powershell.rs` (`original` equality) | e2e | covered |
| unit switch / kill switch `PYTHON_ANYTHING_UNIT_<NAME>=original` | `tests/library.rs:shadows_honor_the_unit_kill_switch` (text only), `tests/app.rs:front_door_then_wire` (runs it), `powershell.rs` | e2e | covered |
| every switch is logged, file append-only, no user/path | `tests/audit.rs:enable_and_disable_append_one_entry_each_and_never_rewrite_the_log` | e2e | covered, but a crate outside the repo leaks `../...` (A9b-03) |
| `app wire`: gate passes before the unit answers in Rust | `tests/library.rs:a_c_library_lifts_to_one_pure_rust_crate` (pass); failing gate: none | e2e | refusal NONE (A9b-01) |
| `app lift` refuses while glue hands cases to the original / cases fall back | `tests/app.rs:lift_end_to_end` (blockers asserted by text) | e2e | covered |
| `app lift`: result needs no original | `tests/app.rs:lift_end_to_end` renames the original away and replays the pure binary | e2e | covered |
| `app replay` fails on a changed original | `tests/app.rs:record_then_replay`, `the_command_exits_non_zero_on_a_mismatch`, `app_fresh.rs`, `float_files.rs` | e2e | covered, 9 languages |
| re-record drops cases the last recording wrote | `tests/app_stale.rs` (9 tests) | e2e | covered |
| What it can't catch: regex traps added to string inputs | `src/risks.rs:finds_regex_use` (detection only) | unit | traps in `cases.jsonl`: NONE (A9b-06) |
| What it can't catch: floats, tolerance never forgives formatting | `src/tolerance.rs` (`3` vs `3.0` not close), `src/app.rs:unordered_lines_*`, `tests/float_files.rs`, `tests/loop.rs:float_tolerance_preserves_object_key_order_unless_requested` | unit + e2e | covered; trap list `1e21` not asserted (`covers_number_edge_cases` checks NaN and -0 only) |
| What changes between runs: wildcards, order, `...` | `src/app.rs:noise_is_classified`, `noise_becomes_wildcards`, `unordered_output_*`, `tests/app.rs` (`noisy == ["example-006-now"]`) | unit + e2e | covered (the `...` leniency is by design: `head\n...\ntail` matches `head\ntail`) |
| What it can't catch: side effects (HTTP, SMTP, DB) | `tests/effects.rs` (second mail, second DB row, raw vs parsed MIME, HTTP response replay) | e2e | covered; "HTTPS shows only the host": NONE |
| `record` fails if a secret from the environment is recorded | `src/harness.rs:a_recorded_secret_is_found_by_the_variable_that_holds_it`, `a_secret_is_found_whichever_way_the_driver_escaped_it`, `a_recording_that_cannot_be_removed_is_emptied` | unit | covered (not e2e) |
| `record` leaves cwd alone; timeouts left out and reported | `tests/record_cwd.rs`, `tests/record_timeout.rs` | e2e | covered |
| `--sandbox`: no network, source read-only | `tests/sandbox.rs` (3 tests) | e2e | covered where `sandbox_ready()` succeeds; skipped silently otherwise (A9b-04) |
| `package` layouts, fallback to original | `tests/package.rs` | e2e | covered (napi needs `npm`, not required in CI) |
| docs/tools.md, skill commands, types.md match the code | `tests/tools.rs`, `tests/skill.rs`, `tests/types_doc.rs`, `tests/plugin.rs` | doc drift | covered (skill flags: A9b-08) |

## Fixtures survey (31 folders under `tests/fixtures`)

- **Size and realism.** All toy-sized: 0-137 source lines per language folder, the largest being `cli/*` (27 files,
  528 lines over 9 languages, ~60 each), `http/*` (520 lines over 6), `java` (137), `go` (120), `c` (130),
  `python` (118), `php-functions` (113). Several (`go-reqs`, `java-pom`, `python-reqs`, `python-includes`,
  `ruby-gems`, `csharp-comments`) are manifests only, for `analyze`/dependency tests. They are written to be
  semantically hostile, which is the right design: Python floor division and `\w` regexes with NFKD, signed `%`,
  UTF-8 vs UTF-16 vs grapheme length (`len`, `visibleLength`), Go unsigned 64-bit, a PHP namespace layout, a
  PowerShell case-insensitive `-eq`. Real-world scale is only in `demo/`, which this audit does not cover.
- **Deterministic only?** No. `cli/*` and `http/*` each include a `now` command/route printing a timestamp, and the
  tests assert it is classified noisy and replays through a wildcard (`tests/app.rs:record_then_replay`
  `noisy == ["example-006-now"]`). `effects.rs`, `app_stale.rs`, `app_fresh.rs`, `float_files.rs` generate their
  own originals in temp folders, some with env-dependent behavior (`MAILS`, `ROWS`, `SHIFT`, a flag file).
  Not covered by any fixture: concurrency/ordering of real servers beyond the `unordered` unit test, locale
  and time-zone dependence, and anything that reads the network.
- **Ports inside fixtures?** None. There is no `.rs`, `Cargo.toml`, `cases.jsonl` or `port.rs` under
  `tests/fixtures`. The ports that make tests pass are inline constants in the test files (`WORDCOUNT_PORT`,
  `textops_port(&Semantics)`, `C_PORT`, `PORT` in `c_structs`/`powershell`/`swift`/`go_unsigned`), each written per
  language so that using the wrong semantics fails (`app.rs`: C counts bytes and uppercases ASCII, Go counts bytes and
  uppercases simple, C# uses simple folding). The exception is plumbing tests that use the original as the "port"
  (A9b-09).
- **Only non-source artifact:** `tests/fixtures/swift-package/rust/audit.jsonl`, an accidentally committed test
  output (A9b-03).
- **Fixtures mutated by tests?** `tests/app.rs`, `app_fresh.rs`, `library.rs`, `audit.rs`, `port_map.rs`,
  `powershell.rs` copy first. `swift.rs` does not (A9b-03). Tests that bridge straight from a fixture
  (`bridge.rs` unit tests, `diff_before_build.rs`, `mcp.rs` `bridge_refuses_*`) only read it.
- **Fixtures with their own tests** (`python/tests`, `go/*_test.go`, `ruby/test`, `java/src/test`, `kotlin/src/test`,
  `php/tests`, `csharp/tests`, `mini/packages/a/test`): these are the inputs for `record --from-tests`; the repository
  tests that run them are in `recording.rs` (Python, TS) and A9a's `loop.rs`; Go/Ruby/Java/Kotlin/PHP/C#
  `--from-tests` are not exercised in the files I read.

## Other patterns checked (no finding)

- **Flaky patterns.** No fixed ports in the files I read: `TcpListener::bind("127.0.0.1:0")` and
  `http::free_port()` (the latter has the usual bind-then-release race, `effects.rs:700,718`). Time: the polls in
  `effects.rs` wait up to 60/120 s with 50 ms sleeps; scripts that `sleep(30)` are bounded by `--timeout 1|2`;
  `app.rs:replay_deadline_covers_descendants_that_keep_pipes_open` asserts `< 3 s` against a 6 s background `sleep`
  (a loaded machine can get close to, but not over, the margin). `profile.rs` serialises its profile runs with a mutex
  because the work folder is keyed by PID. Temp folders are PID-named (150 uses), distinct within a binary; I found
  no duplicate name inside one binary.
- **State dependence.** `doctor.rs` test 1 runs against the real `PATH` and asserts a `php` check exists and the
  `mcp server` check is `ok`; test 2 isolates `PATH` and `HOME`. `tests/sandbox.rs` branches on `cfg!(target_os = "linux")`
  and on `sandbox_ready()`. `tools.rs` rewrites `docs/tools.md` only with `UPDATE_TOOLS_DOC`. Builds write to the
  shared cargo cache in the user's cache folder (by design, `how-it-works.md` "One build cache"); `harness::build` in
  tests does not set `CARGO_TARGET_DIR`.
- **Test commands never run:** no test runs `python-anything setup` (writes agent config) or `clean` end to end.

## Verification improvements (ranked)

1. **CLI-level negative tests for the two "refuses" paths** (A9b-01): `enable` on a failing port, `wire` with a failing
   gate. Smallest change that protects the most important safety claim. Move the diff step into `enable.rs`.
2. **Skip ledger** (A9b-04): `missing()` writes the runtime name to a file; one test/CI step compares to an
   allow-list. A skip nobody agreed to becomes a red build. Also route the inline node/sandbox skips through `common`.
3. **Mutation self-test for gate** (one `#[test]` in a new `tests/gate_negatives.rs`): take the passing C port from
   `c_structs.rs` and apply, one at a time, an unformatted line, a clippy warning, a `// SAFETY`-less `unsafe`,
   a stub left in, an `unwrap()` on a path the original errors on, a 3x-size padding, a changed original source, an
   edited `cases.jsonl` line, an added `#[ignore]`; assert `gate::gate` returns `passed == false` with exactly the
   named check failing. This turns the ~10 "NONE/unit only" rows in the table into e2e.
4. **Stale-build tests per crate kind and a `None`-arm policy** (A9b-02).
5. **Trap-presence unit test** (A9b-06) and **evasion matrix for the cheat guard** (A9b-07), each a table-driven test.
6. **Make `audit::relative` never emit a path outside the repo and teach `check-secrets.sh` temp-folder prefixes**
   (A9b-03); delete the tracked artifact.
7. Tighten the `mcp.rs` `.is_err()` assertions to exact messages on a temp folder (A9b-05).

## Things checked and found sound (so nobody re-checks them)

- `src/app.rs` inline tests: trycmd-style matching, `[..]` and `...` semantics, unordered pairing with tolerance and
  wildcards (the pitfall "Sorting cannot pair lines that are matched loosely" has three direct tests), noise classification,
  trap spreading and truncation with a dropped count, name collisions on re-record, zero timeout refusing before
  touching cases, `compare_floats` incl. NaN and length mismatch.
- `tests/app.rs` is the strongest file in the area: record, replay of the original (all match), replay of a build with a
  changed message (only `div` cases fail, with the diff text), `--case`, front door, wire stub (fails), declining glue,
  kill switch, lift with blockers, replay of the lifted binary with the original moved away, audit entries; nine
  languages. Negative paths present.
- `tests/effects.rs`, `tests/app_fresh.rs` (buggy `rm -rf stale` removed), `tests/float_files.rs` (shift 1e-7 passes,
  1e-2 fails with a message), `tests/swift.rs` and `tests/c_structs.rs` (`graphemes` -> `chars`, `wrapping_add`, wrong
  `den`/`ptr` each fail only the expected functions), `tests/powershell.rs` (fold -> `==` fails only `Test-Equal`;
  an enabled unit records the original, not the broken port).
- `tests/java_replay.rs`: a port that returns `null` on input the original rejected is reported (`passed 1, failed 1`,
  `invalid: true`); wildcard and ordered-set wire cases; error class resolution including a non-resolving fallback.
  These test the generated driver/wire code with hand-written `cases.jsonl`; they do not claim more.
- `src/profile.rs` inline tests: all synthetic profiles (cpuprofile, cProfile entries), no machine dependence beyond
  `node` in one test; they pin the wait-vs-compute logic with exact numbers, mutual recursion and shared helpers
  included. `tests/profile.rs` runs the real profilers (Python, Node 24+, JFR twice).
- `src/bridge.rs`, `types_doc.rs`, `overloads.rs`, `state_through_calls.rs`: each doc table row and each overload /
  state-through-call rule is tied to the code; negatives (two kept functions with one name still clash) present.
- `src/harness.rs` verdict tests (`verdict`, `speed_phrase`): wording follows the numbers; failing functions are left
  out of the speedup.
- `tests/recording.rs`, `record_timeout.rs`, `record_cwd.rs`: `--count 0` refuses and keeps the old recording; a
  `kwargs` on a TS unit is refused; unencodable Ruby results fail and keep the old file (`ruby_recording.rs`).
- `diff_before_build.rs`, `diff_missing_folder.rs`, `missing_crate.rs`: the hint text follows the failure (bridge first vs
  record first vs build first).
- `tests/doctor.rs` second test: PHP FFI absent is optional and reported, with a fix.
