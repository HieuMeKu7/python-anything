# Test quality of the big suites  (audit id A9a)

## Scope and coverage ledger

Read in full, every line, in chunks of 700-800 lines:

| File | Lines | Read |
| --- | ---: | --- |
| `tests/loop.rs` | 2777 | 1-2777 |
| `tests/http.rs` | 2287 | 1-2287 |
| `tests/native.rs` | 1598 | 1-1598 |
| `tests/common/mod.rs` | 104 | 1-104 |
| `tests/fuzz.rs` | 304 | 1-304 |
| `tests/switch.rs` | 617 | 1-617 |
| `tests/analyze.rs` | 1413 | 1-1413 |
| `src/gate.rs` `#[cfg(test)]` | 1417-1938 | all |
| `src/mismatch.rs` `#[cfg(test)]` | 608-776 | all (plus 500-606 for context) |
| `src/tolerance.rs` | 1-232 | all (tests are 152-232) |

Also read, only to judge what the tests prove (not audited line by line): `docs/how-it-works.md` (all),
`docs/STATUS.md` (all), `.github/workflows/ci.yml` (all), `src/gate.rs` `run()` and
`literals_check`/`tests_check`/`test_counts`/`Recorded` (about 530-1100), `src/recording.rs` 255-375,
`src/enable.rs` 195-330, `src/main.rs` 1515-1575, `src/harness.rs` 785-860 and 1432-1460. Nothing was
built or run (a baseline build was running); every finding below comes from reading code and tests.
Not read: the other test files (`tests/app.rs`, `tests/recording.rs` beyond a grep, `tests/swift.rs`,
...). Where I say "no test", I grepped `tests/*.rs` and `src/**` for it; a test I could not find by
those greps could still exist.

## Summary

- The suites are honest about what they are: JS or Python stand-ins play the built Rust module in
  `loop.rs`/`switch.rs`, and `native.rs` builds for real. Every `diff` negative test I found plants a
  concrete bug and asserts which function and which path fails. There are no `#[ignore]`d tests in
  `tests/` or `src/` (the only `#[ignore` is inside a generated-code string in `src/lift.rs`).
- The weak spot is **`gate` as a whole**: the cheat checks are tested only as isolated functions.
  Only `behavior` is ever asserted to fail through `gate::gate()` (`tests/fuzz.rs`). Deleting the
  line that adds `literals`, `tests`, `recording` or `size` to `run()` fails no test I found.
- Three gate bypasses are reachable by editing files an agent can edit, and no test probes them:
  delete `recorded-from.json` (A9a-01), set `"lifted": true` in `rust/app/python-anything.json`
  (A9a-02), append the failing cases to `known-diffs.jsonl` (A9a-03).
- The `enable` refusal ("refuses while a recorded case differs") has no test; `tests/switch.rs`
  calls the library `enable::enable`, which has no such check (A9a-08).
- Silent skips: CI requires only `node,cargo` on Ubuntu, and never requires `php`, `dotnet`,
  `kotlinc`, `swiftc`, the NDK or `bwrap`. A skipped test is reported as `ok`. The Kotlin "Tested"
  row rests on one test that never ports anything (A9a-09, A9a-11).

## Findings

### A9a-01 [H4/H6] [HIGH] [CONFIRMED] Deleting `recorded-from.json` turns off both the stale-recording and the edited-recording checks, and no test covers it
- Where: `src/recording.rs:302-336` (`stale`, `cases_tampered`), `src/gate.rs:923-938`; tests
  `tests/loop.rs:2739-2749` (`gate_catches_hard_coded_results_edited_recordings_and_removed_tests`).
- What happens: both functions begin with `std::fs::read_to_string(crate_dir.join(RECORDED_FROM)).ok()?`.
  A missing or unparseable file returns `None`, and `run()` adds a `recording` check only on `Some`.
  So there is no failed check and no warning.
- Failing scenario: an agent whose port cannot match a recorded case runs `rm recorded-from.json`,
  edits (or deletes) the offending line of `cases.jsonl`, and runs `gate`. `cases_tampered` -> `None`,
  `stale` -> `None`, `behavior` passes against the edited recording. The documented guarantee
  ("a recorded line edited or removed fails", "an upstream change cannot pass silently") does not
  hold. Only `literals_check` mentions the file, and only when the port's own source names it.
- Evidence: the test only does the removal of the first line and an append with the file present
  (`loop.rs:2740-2749`). There is no test with the file absent, with a line edited in place, or
  with `cases_tampered` called through `gate()`. The `None` path exists for "a recording made before
  fingerprints" (comment at `recording.rs:317`), which is a compatibility case, not a safe default.
- Fix / verification improvement: when `cases.jsonl` exists and `recorded-from.json` does not (or
  lacks `cases_hash`), make `gate` fail with "recording has no fingerprint: run `record`" (offer a
  one-time `--legacy-recording` flag for the compatibility case). Tests: (a) delete the file,
  `gate()` must fail with a `recording` check; (b) change one byte inside a recorded `ok` value,
  same line count, `gate()` must fail; (c) strip `cases_hash` from the JSON, `gate()` must fail.

### A9a-02 [H4/H2] [HIGH] [CONFIRMED] A `"lifted": true` flag in an editable JSON file makes `gate` skip every behavioral and cheat check, and still print "checked by `app replay`"
- Where: `src/gate.rs:864-896` (`lifted_into`, `lifted_checks`), test `src/gate.rs:1425-1448`.
- What happens: `gate` on a unit crate reads `rust/app/python-anything.json`; when `lifted` is true
  and the crate is one of the app's units, it runs only `rust_checks` (fmt, clippy, cargo test,
  unsafe), lockfile, advisories and `ported`, then adds a `lifted` check with `passed: true`
  and detail "what it does is checked by `python-anything app replay` on the app's recorded cases, not
  here". No `literals`, `tests`, `recording`, `size`, `error cases`, `behavior` or `api`.
- Failing scenario: a port with a hard-coded table, no `todo!()`, in a repo where the agent sets
  `"lifted": true` and lists the crate in `units` of `rust/app/python-anything.json` (the test at
  `gate.rs:1433-1442` is the exact recipe). `gate` passes. Even for a genuine lift, the `lifted` check
  is unconditionally `passed: true`: `gate` never runs, or checks that anyone ran, the replay it says
  covers the behavior.
- Evidence: the one test (`a_unit_lifted_into_the_app_is_known_by_its_crate_name`) asserts the lookup
  works, not that the flag is trustworthy, and nothing asserts what `lifted_checks` leaves out.
- Fix / verification improvement: require evidence for the flag (the lift writes a hash of the
  app's `Cargo.lock`/`units/mod.rs` or the replay result with the case count, and `gate` verifies
  it); fail `lifted` when `src/original.rs` still exists or the unit's `cases.jsonl` still has
  mismatches. Test: write the state file by hand next to a table-driven port and assert `gate` fails.

### A9a-03 [H4] [MEDIUM-HIGH] [CONFIRMED] `known-diffs.jsonl` additions never fail `gate`; the test pins only the wording of the hint
- Where: `src/gate.rs:985-994` (`behavior` is `d.failed == 0`; `d.accepted` counts as passed),
  test `src/gate.rs:1451-1467`, `1470-1493`.
- What happens: an entry `{fn, args, actual, reason}` makes that case count as matched.
  `known_diffs_added()` only changes the detail text ("2 entries added since the last passing
  gate: land behavior changes apart from the port"). `passed` stays true.
- Failing scenario: a port that fails 40 of 500 cases; an agent appends 40 lines to
  `known-diffs.jsonl` copying each port output as `actual`. `gate` prints
  `500/500 recorded cases match (40 by known-diffs.jsonl, 40 entries added since the last passing
  gate ...)` and passes. `go` then calls `enable`.
- Evidence: `the_behavior_line_names_known_diffs_added_since_the_last_pass` and
  `known_diffs_added_counts_from_the_last_passing_gate_only` test strings and counts only.
- Fix / verification improvement: add a check that fails when entries were added since the last
  passing gate unless the run says so (`--accept-known-diffs <n>`), logging the number in
  `audit.jsonl`; and require a non-empty `reason`. Test: plant N known diffs via file edit, expect
  `gate()` `passed == false` and a `known diffs` check named.

### A9a-04 [H1/H6] [MEDIUM] [CONFIRMED] `gate`'s check list is not tested end to end: only `behavior` is ever asserted to fail through `gate::gate()`
- Where: `gate::gate()` callers in `tests/`: `c_pointers.rs:285`, `c_structs.rs:360`,
  `powershell.rs:345`, `swift.rs:232`, `fuzz.rs:229` (all expect pass) and `fuzz.rs:70-76`
  (the one `behavior` negative). The cheat tests in `tests/loop.rs:2673-2777` call
  `literals_check`, `cases_tampered`, `tests_check` directly.
- What happens: nothing asserts that `run()` still includes `size_check`, `literals_check`,
  `tests_check`, `error_paths::checks`, `recording`, or that a failed one flips `passed`.
  `size_check` (the `> 3x + 50 lines` claim) has no failing test at all: its only test
  (`gate.rs:1817`) checks the singular wording "1 line". `fmt` and `clippy` have no failing test
  either. `checks.extend(literals_check(..))` swallows a `None` (unreadable recording) silently.
- Failing scenario: a refactor drops `checks.extend(literals_check(crate_dir, &manifest));`. The
  whole suite stays green; `gate` stops looking for hard-coded results.
- Fix / verification improvement (mechanical): one table-driven integration test over a tiny
  bridged crate: for each of `fmt` (unformatted file), `clippy` (an `unused` warning), `ported`,
  `size` (pad `port.rs` over 3x), `literals` (3 recorded strings), `tests` (drop an assertion
  after a baseline), `recording` (edit a line), `panics` (`unwrap` where the original errors),
  `unsafe` (no SAFETY comment), call `gate::gate` and assert `outcome.passed == false` and that the
  named check is the one that failed. Then a mutation self-test: delete each `checks.push/extend`
  in `run()` in turn and require a test to fail (`cargo mutants` limited to `gate::run`).

### A9a-05 [H4] [MEDIUM] [CONFIRMED] The `tests` check is a count ratchet; the test only removes an assertion
- Where: `src/gate.rs:682-713` (`test_counts`), `771-806` (`tests_check`); test
  `tests/loop.rs:2751-2775`.
- What happens: assertions are counted by regex (`\b(?:debug_)?assert(?:_\w+)?!`), so replacing
  `assert_eq!(f(1), 2)` with `assert!(true)` keeps the count. `should_panic` is counted into
  `TestCounts` but never compared in `tests_check` (grep: it appears only at `gate.rs:676,687,705,710`),
  so turning a failing test into `#[should_panic]` passes. Ignoring through `#[cfg_attr(all(), ignore)]`
  does not match `#\[\s*ignore\b`. With no baseline the check passes ("saved as the baseline once gate
  passes"), and the advertised remedy is "delete `.python-anything/tests.json`".
- Failing scenario: a failing `#[test]` is changed to `#[test] #[should_panic]`, or its assertions
  to `assert!(true)`. The counts are equal; the next gate passes.
- Fix / verification improvement: also ratchet `should_panic`; count `cfg_attr(.., ignore)`; treat
  `assert!(true)`/`assert_eq!(x, x)` as zero assertions or compare a hash of the assertion text. Tests:
  one per bypass above (all three currently pass `tests_check`), plus "fewer tests" and "more
  ignored", which no test exercises either.

### A9a-06 [H4/H2] [MEDIUM] [CONFIRMED] The `literals` check is blind to short values, split strings and data files; the test probes only long whole strings
- Where: `src/gate.rs:254-258` (`MIN_STRING 8`, `MIN_DIGITS 5`, `LITERALS_FAIL 3`),
  `Recorded::add` (`gate.rs:513-531`, exact `HashSet` membership), `port_files` (`gate.rs:200`,
  `src/**/*.rs` only); tests `tests/loop.rs:2673-2737`, `src/gate.rs:1747-1814`.
- What happens: a port literal counts only if it equals a recorded string of 8+ chars or a number of 5+
  significant digits, and the original never spells it. So (1) a `match` over short strings and small
  integers (`"abc" => 3`) is never counted, whatever the number of arms; (2) `"hello, " + "world"` or
  `concat!`, a hex or base64 blob, or one big JSON literal decoded at run time never equals a recorded
  value; (3) `include_str!("table.json")` reads a non-`.rs` file the scan never opens (only the
  names `cases.jsonl`, `known-diffs.jsonl`, `recorded-from.json` are refused); (4) up to two long values
  pass by design (L14).
- Failing scenario: `add(a, b)` ported as `match (a, b) { (1, 2) => 3, ... }` over the recorded
  inputs. `diff` is green, `literals` finds nothing. `how-it-works.md` says "`gate` checks for each of
  these" (answer the cases from a table) without the size floor.
- Fix / verification improvement: add `ignore`d-by-design tests that document the limit (so the doc can
  state it): a 30-arm short-value table, a split string, an `include_str!` data file. Tighten: flag a
  `match`/array with N or more arms whose keys are recorded arguments, and scan `include_str!`/`include_bytes!`
  targets and `build.rs`. Add a mutation self-test through `fuzz`: a port that passes the recording but
  fails fresh seeds should be flagged "passes recording, fails fuzz" in `gate` (the cheap general detector).

### A9a-07 [H1] [MEDIUM] [CONFIRMED] `diff` detects a stale build only for some bridge kinds, and the tests cover only two of them
- Where: `src/harness.rs:789-807` (`stale_build`: `_ => return None`), `1443-1453`; test
  `tests/native.rs:81-93` (napi and pyo3 through `round_trip`).
- What happens: napi, PyO3, PHP, C#, PowerShell and Swift compare the built file's mtime with
  `Cargo.toml` and `src/**/*.rs`. Wasm, C ABI, and Go, Ruby, Java and Kotlin (Ffi) return `None`: `diff`
  replays whatever library is there. Even for the covered kinds the mtime check ignores `build.rs`,
  `Cargo.lock`, path dependencies, and `include_str!`ed files.
- Failing scenario: Java port matches; agent edits `port.rs` to something wrong or to a hard-coded table;
  `python-anything diff` (no build) reports the old binary's `100%`. `gate` rebuilds first, so the damage is
  a green `diff` and `report`/`bench` numbers for an old build, and `fuzz --keep` against it.
- Fix / verification improvement: record a source hash in the built artifact's manifest at `build` and
  compare it in `diff` for every kind; test per kind: build, touch `port.rs` with new bytes, `diff` must
  refuse.

### A9a-08 [H2] [MEDIUM] [CONFIRMED] The `enable` refusal on differing cases (CLI and MCP) has no test
- Where: `src/main.rs:1546-1555`, `src/mcp.rs:1276`; tests `tests/switch.rs` (all use
  `enable::enable`/`enable_only` directly), `tests/audit.rs` (always `--force`).
- What happens: the check "N/M recorded cases match; switch it on once they all do" lives in the CLI and
  MCP wrappers. `enable::enable()` (what every `switch.rs` test calls) enables with no recording at all
  (`python_callers_get_rust_until_disabled` never records). Only `select_matching`
  (`src/enable.rs:812`) has a refusal test. `grep -rn "switch it on once" tests src` finds only the two
  `bail!` sites.
- Failing scenario: someone moves the check or inverts `d.failed > 0 || !d.missing.is_empty()`; no test fails;
  `go`/MCP callers enable a failing port. STATUS.md "`enable`, `disable` | Tested" does not say the
  refusal is untested.
- Fix / verification improvement: a CLI test: bridge, stand-in that differs, `enable` exits non-zero and
  leaves the file byte for byte; `enable --force` succeeds and is logged `forced`; same through the MCP
  `enable` tool; a missing export (`d.missing`) also refuses.

### A9a-09 [H6/H2] [MEDIUM] [CONFIRMED] Which tests skip silently, and what each STATUS "Tested" label has behind it in CI
`common::have()` runs `<tool> --version` (`-version` for java/kotlinc, `version` for go) and treats any
non-zero exit or spawn error as "absent", so a broken tool skips like a missing one; a skipped test
prints to stderr only and is reported `ok`. `PYTHON_ANYTHING_REQUIRE` turns it into a failure, but CI
sets it as follows: Ubuntu `check`: `node,cargo`; macOS: `node,python3,go,ruby,java,cc,cargo,pwsh`;
Windows: `node,python,go,ruby,java,cargo` (runs only `analyze`, `diff_missing_folder`, `doctor`,
`native`, one lib test); PowerShell job: `pwsh,cargo`.

| Test (file) | Needs | Required in CI? | STATUS label it supports |
| --- | --- | --- | --- |
| `loop.rs` PHP (`php_functions_...`, `have_with` php+FFI) and `http.rs::php_server` | `php` (FFI for the unit) | never | PHP "Verified" (a real run, not CI); `lift`/`front-door` for PHP |
| `loop.rs::csharp_static_methods_...`, `http.rs::csharp_server` | `dotnet` | never | C# "Verified" (real run); STATUS says CI skips |
| `loop.rs::kotlin_functions_...` | `kotlinc`+`javac` | never | Kotlin "Tested" (see A9a-11) |
| `loop.rs::android_build_installs_a_jni_library` | NDK + rustup target | never; returns with no message at all | Kotlin for Android "Tested" |
| `loop.rs` C (`cc`+`python3`), Go, Ruby 3, Java | `cc`, `go`, `ruby>=3`, `javac` | macOS only; Ubuntu runs them only if the image has them, unenforced | Verified rows |
| `http.rs` `ts/python/ruby/c/go/java` servers | runtime + `cargo` | macOS only | "servers in eight languages" |
| `native.rs` `dataclass_...`, `one_file_...`, `python_batches_..._rusty_alloc` | `have("python3")` | Windows requires `python`, not `python3`, so these skip silently there | Windows "native bridge" coverage |
| `analyze.rs::analyze_reports_an_unreadable_parent...` | non-root | n/a: returns early as root (`:1375`) | none |
| `fuzz.rs`, `switch.rs` TS | `node` (+`cargo` for fuzz) | yes (`node,cargo`) | `fuzz`, `enable` Tested |
| `http.rs` v6 test | IPv6 loopback | skips with a message | none |

- Fix / verification improvement: add `php`, `dotnet`, `kotlinc`, `swiftc` to REQUIRE in a CI job that
  installs them (Ubuntu-latest images ship some of them; I could not verify which offline, so whether
  they run unobserved today is unknown); print a final "N tests skipped for missing tools" line by having
  `common::missing` append to a file a `tests/skipped.rs` summary reads (or a `cargo test` wrapper
  script that greps `skipped:` in `--nocapture` output); make `have()` report "exists but failed
  (exit N)" separately from "not found"; use `python3 || python` consistently in `native.rs`.

### A9a-10 [H6] [LOW] [CONFIRMED] Silent skips with no message
- `tests/loop.rs:1916-1930` (`android_build_installs_a_jni_library`): `else { return; }` twice, no
  `eprintln!`, not in `common`, so `PYTHON_ANYTHING_REQUIRE` cannot reach it.
- `tests/analyze.rs:1374-1376`: returns when run as root; in this container (root) it never asserts.
- `tests/native.rs:994,1044,1204`: `have("python3")` on Windows (see table).
- Fix: route every skip through `common::missing` so it is logged and requirable.

### A9a-11 [H1/H6] [MEDIUM] [CONFIRMED] Kotlin (and Go in `loop.rs`) are "tested" only by a port that never matches anything; "all fail" is also what a broken harness produces
- Where: `tests/loop.rs:1898-1909` (Kotlin: `diff.passed == 0`), `1381-1392` (Go: `diff.passed == 0`),
  `tests/native.rs:577-627` (`stubs_fail`: `passed == 0` for TS, Python, Ruby, Java, Go).
- What happens: Java and Ruby then port two functions and assert `p == t` for them and that the
  rest fail with `Rust panic:`. Kotlin and Go never get a passing port in these tests, and the
  stub tests assert only `passed == 0`. If the Kotlin wrapper could not call Rust at all (wrong JNI
  symbol, missing `.so`), every case mismatches and the test is green. (Go has a positive port in
  `tests/go_unsigned.rs:103`; Kotlin has none I could find.)
- Failing scenario: the JNI export name for a top-level Kotlin function changes (the pitfall
  "Kotlin's JVM owner is not the file name"). Every case fails with `UnsatisfiedLinkError`. Test green.
- Fix / verification improvement: in all stub tests also assert every mismatch's `actual` names the Rust
  panic (as Java/Ruby do at `loop.rs:1521`, `1821`); in Kotlin, port `gcd` and assert its counts are
  `p == t > 0`. Until then STATUS should say Kotlin diff has only been shown to reject stubs.

### A9a-12 [H2] [LOW] [CONFIRMED] `--redact` hashes the arguments with an unsalted 64-bit FNV; the test endorses it
- Where: `src/mismatch.rs:525-527`, `552-554` (`"case": hash(&m["args"])`), test `mismatch.rs:715-734`
  (asserts `r["case"] == hash(&json!(["secret input"]))`) and `loop.rs:259-272`.
- What happens: the design comment at `mismatch.rs:529-530` says a small number or boolean "is too easy
  to guess from its hash, so those keep only their type", but the arguments are an array, which is always
  hashed. `args: [42]`, `["admin"]`, `[true]` are recoverable by trying candidates. Output hashes are
  fine for numbers (not emitted) but not for short enum-like strings. The docs call the output "safe to
  paste into an issue".
- Fix: salt per run (and keep it in the local report) or drop `case` for arguments with fewer than
  ~64 bits of entropy; test: a redacted mismatch of `[1]` must not equal `hash(&json!([1]))`.

### A9a-13 [H3] [LOW] [PLAUSIBLE] Cross-command consistency of `analyze` and `bridge` is tested for TS only; readiness/priority weights in `how-it-works.md` are not asserted numerically in these suites
- `tests/analyze.rs:1193-1256` checks `bridgeable` against what `bridge` keeps, with TS fixtures. Pitfall
  "analyze suggested a unit bridge refused" was fixed by sharing `bridge::ts_functions`; for Python, Go,
  Ruby, Java, Kotlin, C, PHP, C#, PowerShell, Swift, nothing asserts `unit.bridgeable ==
  bridge(..).exports.len()`. `swift_packages_are_detected...` hard-codes `(6, 5)`. The formulas in the
  readiness table (`ln(1+count)`, `lines/40`, fan-in 1.5, deps 12/4, tests +10/+4) have no test in these
  files (`src/analyze.rs:1318` covers one priority case; I did not read the rest of that module's tests).
- Fix: a loop over every `tests/fixtures/*` unit asserting `analyze.bridgeable == bridge.exports.len()`
  and that every `start_here` unit bridges without `--force`; one test with a hand-computed readiness for a
  unit with each term non-zero.

## Verification improvements for this area (ranked)

1. Table-driven `gate::gate` negative test, one row per check (A9a-04), then a mutation self-test that
   deletes each check from `run()`. Cheapest high-yield item.
2. Make `gate` fail when `cases.jsonl` exists but `recorded-from.json` (or its hashes) does not; test
   deletion, in-place edit, stripped `cases_hash` (A9a-01).
3. Make `gate` fail or require an explicit flag when `known-diffs.jsonl` grew (A9a-03); verify `lifted`
   state (A9a-02).
4. Close the `tests` ratchet bypasses (A9a-05) and document/limit what `literals` cannot see (A9a-06),
   with tests that pin the limits.
5. CLI/MCP test for the `enable` refusal and `--force` (A9a-08).
6. Stale-build check for every bridge kind (A9a-07).
7. CI: require `php,dotnet,kotlinc,swiftc` where installed, count skips (A9a-09/10), assert panic text in
   every stub test (A9a-11).
8. Fuzz as a gate input: a port that passes the recording but fails `fuzz --seed N` is the best
   general detector of table-driven ports; today `fuzz` is a separate command whose findings only reach
   `gate` through `--keep` (`tests/fuzz.rs` shows that path works).

## Things checked and found sound (so nobody re-checks them)

- No `#[ignore]` in `tests/` or `src/` (excluding the generated string in `src/lift.rs`). The
  `common.rs` REQUIRE mechanism fails the test, not just a warning, and `javac` maps to `java`.
- Test directory names all embed the process id and are unique per test within each binary (I checked
  `bridged("...")` names and `temp_dir().join(format!(...))` patterns in loop/http/native/switch/analyze
  for duplicates: none). Servers use free ports (`port: None`) or a bound-then-dropped port. No test
  sets process env (`set_var`), changes the cwd of the test process, or depends on test order.
- Time dependence is limited to generous bounds (`60s`, `120s`, `30s`) in `http.rs`; `loop.rs:651`
  (`> 5ms` for a 15ms sleep) is safe. Generated inputs are seeded (`harness.rs` "Deterministic
  inputs ... seeded random mixes"), so planted-bug tests are not luck-dependent. The fuzz test fixes
  `--seed 7` and also asserts a seed replays.
- Vacuity guards are present where they matter: `a_ready_request_waits_until_the_routes_answer` asserts the
  list is non-empty before `all()` (and says why), `stubs_fail` asserts the original throws, the
  `.all(...)` checks over mismatches are preceded by `failed > 0`. `diff_rejects_an_empty_recording`
  proves 0 cases is an error. `float_tolerance_preserves_object_key_order_unless_requested` pins
  strict vs unordered. `http_replay_sends_cases_in_the_order_they_were_recorded` and
  `a_server_started_through_a_shell_is_gone_after_record` (trailing `:` against exec) are well built.
- Real negative tests exist and fail on the intended thing: JS stand-in tab bug (one group, one path),
  shifted `rangeOf` (`$.start`), Python `page_count` truncation, C `vowels` ignoring upper case
  (compiled Rust), HTTP message `division by zero` -> `divide by zero` in 8 languages (column 12,
  context `divi⟨d⟩e`, redaction, grouping), `drift` port regression, `app shadow` mismatch, `fuzz --keep`
  making `gate` fail on `behavior`, unwrap planted in a Python port failing the `panics` check, 3 recorded
  strings in a port failing `literals` and `// recorded-literal:` rescuing them, removed first case line
  failing `cases_tampered`, removed assertion failing `tests_check`.
- `tolerance.rs` tests: ints exact, `3` vs `3.0` rejected, strings never fuzzy, length mismatch rejected,
  tolerance range checked. Not covered, and not claimed to be: the `{"$num": "-0"}`/NaN marker objects (they
  compare as exact strings by the `_ => expected == actual` arm, which I confirmed by reading).
- `mismatch.rs` tests cover locating (path, char/byte offset, unicode, quoting keys, grouping across indices);
  they test where a difference is reported, not whether two values are equal; that decision is made in the
  harness, outside this audit's files.
