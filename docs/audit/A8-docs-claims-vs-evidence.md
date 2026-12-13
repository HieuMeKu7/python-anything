# Docs: claims vs evidence (audit id A8, area H2)

## Scope and coverage ledger

Method: every quantitative or status claim was extracted and compared with the code, the CI file
and the committed `demo/` artifacts. Files were read with the Read tool or dumped whole with `cat`
into a scratch file and read from there.

| File | Lines | Read |
| --- | ---: | --- |
| `README.md` | 185 | 1-185 |
| `docs/STATUS.md` | 120 | 1-120 |
| `docs/how-it-works.md` | 350 | 1-350 |
| `docs/real-world.md` | 750 | 1-750 |
| `docs/real-world-languages.md` | 264 | 1-264 |
| `docs/evals.md` | 133 | 1-133 |
| `docs/faq.md` | 157 | 1-157 |
| `docs/languages.md` | 115 | 1-115 |
| `docs/types.md` | 365 | 1-365 |
| `docs/tools.md` | 399 | 1-399 |
| `docs/privacy.md` | 25 | 1-25 |
| `docs/install.md` | 167 | 1-167 |
| `docs/examples.md` | 48 | 1-48 |
| `docs/hdfs-hbase.md` | 51 | 1-51 |
| `docs/research/whole-app-port.md` | 369 | 1-369 |
| `docs/design/whole-app-port.md` | 270 | 1-270 |
| `CHANGELOG.md` | 1662 | 1-1662, in four reads |
| `SECURITY.md`, `CONTRIBUTING.md`, `ACCESSIBILITY.md` | 43, 219, 28 | all |
| `npm/python-anything/package.json`, `bin/python-anything.js` | 25, 26 | all |
| `DECISIONS.md` (not on the list, read because it holds "Known limits") | 132 | all |
| `website/pages/en/**/*.md` (every English page) | 1300 | all, from a concatenated dump |
| `website/pages/en/{index,about}.*`, `website/lib/messages/en.ts`, `website/components/landing/Home.tsx` | 28+55+12+9, 305, 492 | all |
| `website/content/home-code.json`, `404.html` | 14, 46 | all |
| `website/content/cli-help.json` | 133 | parsed: version, command list, grep for strong words. Not every help line read |
| `website/content/contributors.json` | 170 | count only (42) |

**Not read.**
- The ~780 non-English files under `website/pages/*/`. I only grepped them (the "31 titles" sentence is copied into the Tamil pages).
- `docs/README_*.md`. I spot-checked the status tables of DE, TR, JA, ZH, ES, RU and KO. Their case counts equal `README.md`'s. I did not read the rest of those files.
- `docs/whole-apps.md`, `docs/packaging.md`, `docs/examples/x18n.md`, `docs/translations.md` (not assigned).

**Code and artifacts consulted to check claims:**
- `src/risks.rs`, `src/analyze.rs` (score, priority, `start_here`), `src/gate.rs` (literals, size), `src/enable.rs`, `src/go.rs`, `src/profile.rs`, `src/process.rs` (sandbox), `src/harness.rs` (TS diff), `src/harness_py.rs`, `src/mismatch.rs` (redact), `src/bridge.rs` (batch refusals), `src/doctor.rs`, `src/from_tests.rs`, `src/main.rs` (command list).
- `.github/workflows/ci.yml`, `action.yml`, `evals/*/case.yaml`, `demo/**/cases.jsonl`, `demo/real-world/*/README.md`, `demo/x18n-core/README.md`, the test-file list.

## Summary

- 1 HIGH, 11 MEDIUM, 9 LOW. All CONFIRMED against code or committed files unless marked otherwise.
- Most headline numbers hold. They add up (Prettier milestones, ESLint fallback breakdown, ffmpeg's 226,447 and its 18/8/16 speed tally, json-server's 514 and 3,399, and 9 demo crates' `cases.jsonl` line counts).
- The docs overstate three things:
  - **A8-01.** Errors are "checked against the original like any other output". For TS/JS any throw matches any recorded throw (`src/harness.rs:2819`). For Python a Rust `TypeError` matches any recorded error.
  - **A8-02/04/05.** Counts and scopes that the code contradicts: "the same 31 risk titles" (code has 34), `go` for PowerShell (`profile` refuses it), and the sandbox's "memory limits" (none on macOS, Linux never run).
  - **A8-03/12.** The "Verified" label in `STATUS.md` is not applied by its own definition, and "gate passes" on the big real ports refers to a thin wrapper crate and to an older gate.
- The website's English language pages are the stalest text in the repo. They say PHP and C# units "cannot be bridged yet", and that Kotlin and Swift "are not supported yet".
- Retracted Java and Go batch speedups are still published in four places.
- Only `types.md` (`tests/types_doc.rs`) and `tools.md` (`tests/tools.rs`) are mechanically tied to code. Everything else drifts silently.

## Findings

### A8-01 [H2/H1] [HIGH] [CONFIRMED] The docs say errors are compared like any other output; for TS/JS and Python they are not

- Where: `docs/faq.md:34-39`, `README.md:115` ("saves what each call returns, throws"), `docs/how-it-works.md:38` (`throw` channel), against `DECISIONS.md:41` (L7), `src/harness.rs:2819-2821`, `src/harness_py.rs:560-567`.
- What happens: the FAQ says "several drivers compare the error type as well as the text" and "errors are checked against the original like any other output". For TS/JS, the flagship language of every real port, the `diff` script treats a throw as agreeing with any recorded throw:
  ```js
  // Both sides throwing counts as agreement: error messages are not part of the contract.
  const pass = !panicked && ('error' in expected && 'error' in actual) || (...)
  ```
  Neither the error class nor the message is compared. The Python driver compares the class, but `error_type(actual) in (error_type(expected), "TypeError")` accepts a Rust `TypeError` for any recorded error. The FAQ and DECISIONS M7 do not mention that exception.
- Failing scenario: a recorded case `{"fn":"parse","args":[""],"error":"RangeError: empty input"}`. A TS port returning `Err("something else entirely")` passes. A Python port returning `Err("TypeError: x")` passes every recorded error case of every function.
- Evidence: the quotes above. The FAQ table (lines 23-32) explains how `Err("TypeName: message")` is turned into a typed exception, which implies the type is then checked.
- Fix / verification improvement:
  - Either compare the JS error `name` (cheap, and the port already maps `TypeName`), keeping messages opt-in, or state in the FAQ and README that TS/JS only checks "throws vs returns".
  - Narrow Python's `TypeError` escape to the case where the binding rejects the argument.
  - Add a mutation self-test that breaks a port's error type and asserts `diff` fails.
  - Add a docs test that greps the FAQ sentence against a per-language "error comparison" table generated from the harnesses.

### A8-02 [H2] [MEDIUM] [CONFIRMED] "These are the same 31 titles `analyze` can emit" is false; the code has 34

- Where: `docs/how-it-works.md:232`, with the table at `:198-230`; `docs/how-it-works.md:211` ("all ten"); copied into `website/pages/ta/docs/concepts/{the-loop,analyze}.md`.
- What happens: `src/risks.rs:122-158` has 34 variants. The three Swift risks are missing from the table:
  - "Runtime traps (overflow, `!`, index out of range)", medium
  - "Strings counted in grapheme clusters", medium
  - "Double to text", low
  The Exceptions row says "all ten" languages; there are 11.
- The 31 listed titles and severities do match the code. I checked every one.
- Failing scenario: an agent or reader reading `python-anything analyze` on a Swift repo sees titles the doc says do not exist.
- Fix / verification improvement: add `tests/risks_doc.rs` that parses the table rows and compares title and severity with `Risk::all()`, as `types_doc.rs` does for types. Drop the hard-coded "31".

### A8-03 [H2/H6] [MEDIUM] [CONFIRMED] "Verified" in STATUS.md is applied against its own definition

- Where: `docs/STATUS.md:5-8` (legend) against rows `:14-19, 22, 24, 34-35, 43, 45-48, 50, 58, 61-62`; `README.md:158`.
- Definition: "Verified: run end to end ... on real code someone else wrote". Rows that do not meet it:
  - `go` (line 50): "Verified (fixtures)", from the project's own fixtures `go-fuzzy` and `go-search-ts`.
  - `analyze` (line 34): Verified on "every language above, x18n's 142 units". "Every language above" includes Kotlin, PowerShell and Swift, which are Tested only. x18n is the project's own case-study repository.
  - `bridge, record, diff, gate, build` (line 35): Verified "the runs above", and the same cell lists the PowerShell and Swift fixture suites.
  - `shadow` (line 48): Verified on "x18n's `packages/core`", TS only. The matrix at lines 83-95 offers `shadow` for Go, Ruby, Java, C and Kotlin with no real run behind it.
  - `--batch` (line 46): Verified on Fuse.js, vercel/ms and x18n, all TS. The Go and Java batch numbers were retracted (A8-06).
  - `app record/replay`, `front door/wire`, `lift` (lines 58, 61, 62): the real runs are json-server, Prettier and ESLint, all Node. The other seven languages are fixtures (`tests/fixtures/{cli,http}`).
  - `Coverage of the original`, `fuzz`, `report`: single or fixture runs.
- Per-language "Verified" rests on one small module each (Python `colorsys` 6 functions, Ruby `shellwords` 3, Go `path` 7). Java and C go through facades written by the project, and PHP through a facade (`docs/real-world-languages.md:231-235`). Those are disclosed in the "Checked on" column but not in the label.
- A8-12 below is the "gate passes" half of this.
- Also in the legend: lines 7-8 define "Whole apps ... units cannot be bridged yet", a status no table row uses, and false for PHP, C#, PowerShell and Swift.
- Failing scenario: a user picks Go or Ruby for `shadow` or `--batch` because the STATUS row says Verified.
- Fix / verification improvement: make "Verified" a per-cell value tied to the real-code language list, or add an "Evidence" column (real / fixture / none). Add a docs test that no row containing "(fixtures)" or "not yet run on a real port" is labelled Verified. Drop the stale "Whole apps" legend.

### A8-04 [H2] [MEDIUM] [CONFIRMED] README says `go` works for PowerShell; `go` cannot run for it

- Where: `README.md:134`; `docs/how-it-works.md:43` (that sentence is only about `enable`); `docs/STATUS.md:95,110` ("`go` needs `profile`").
- What happens: the README says `go` "switches it on only when everything matches (TS/JS, Python and PowerShell; ...)". `go()` calls `profile::profile` first (`src/go.rs:299`). `profile` bails for PowerShell: `src/profile.rs:340` "`profile` does not run PowerShell workloads yet".
- For Go, Ruby and Java, `go` runs but never switches on: `enable::is_supported` is false (`src/enable.rs:411-418`). The README does not say what happens there.
- Fix / verification improvement: reword to "`go` runs where `profile` does; it switches on in place for TS/JS and Python (PowerShell units via `enable` after `go` is not possible)". Add a docs test linking the README `go` claim to `profile`'s language list.

### A8-05 [H2] [MEDIUM] [CONFIRMED] The sandbox is advertised with "memory limits" on both platforms; macOS has none and Linux was never run

- Where: `README.md:99-101` (WARNING box), `docs/tools.md:72,325`, `src/mcp.rs:554,727`, `src/main.rs` help; against `src/process.rs:324-326` ("no memory limit, which macOS does not enforce"), `CHANGELOG.md:146`, `docs/STATUS.md:44` ("The Linux path ... is written but not run yet").
- Failing scenario: a user records an untrusted original with `--sandbox` on macOS expecting a memory cap. A recorded trap like `[w]*2147483647` allocates gigabytes (CHANGELOG 1.5.1 documents this class of case). The watchdog stops it after 10 s, but the memory is not limited.
- The only mitigation is that the user reads STATUS. The README's WARNING box is where the claim sits.
- Fix / verification improvement: say "no network, repository read-only, CPU limit; memory limit on Linux only (not yet run there)" in the README, tools.md and the help text. Add a CI job with `bwrap` on ubuntu so the Linux claim has a run behind it.

### A8-06 [H2] [MEDIUM] [CONFIRMED] Java and Go batch speedups retracted in CHANGELOG 2.0.1 are still published

- Where: `docs/real-world-languages.md:110-111` (table row `Java ... 3.0x`, `Go ... 3.3-4.1x`), `website/pages/en/docs/languages/java.md:27` ("ran **3x faster**"), `.../go.md:19` ("**4x faster**"), `docs/examples.md:19-21` ("as batches, all of them win"), `DECISIONS.md:94,97` (S11/S14), `CHANGELOG.md:1643-1644` (1.0.0). The correction at `docs/real-world-languages.md:127-140` says:
  - the Java 3x claim "does not hold up" (the race ran 4 cores against one thread);
  - JMH measured the Java original faster, 9.8 ms against 24.7 ms on 4 workers;
  - the Go row "was measured the same way and has not been re-run".
- `docs/how-it-works.md:94-95` correctly leaves Go and Java out. The other four places did not follow.
- Fix / verification improvement: remove the Java row and the Go speedup. Either re-measure Go with JMH-equivalent rules or mark it "not re-measured". Add a docs test that no file outside `real-world-languages.md` repeats a speedup number from a retracted row, or keep a `claims.toml` with `retracted = [...]`.

### A8-07 [H2] [MEDIUM] [CONFIRMED] English website pages contradict STATUS on what exists

- Where:
  - `website/pages/en/docs/concepts/bridge.md:137` says "PHP and C# units cannot be bridged yet", and its per-language table lists six languages.
  - `.../languages/php.md`, `.../csharp.md`, `.../overview.md:796-811`: "Preview: `analyze` and whole apps only; units cannot be bridged yet", "Bridge: coming next". csharp.md:728 also says "Kotlin and Swift are not supported yet".
  - `.../introduction/what-is-python-anything.md:620-622` lists six languages.
  - `.../concepts/batches.md:50` says "Every language except C gets batches"; code and `docs/languages.md:18` say except C, PHP, C#, PowerShell and Swift (`src/bridge.rs:963-975`).
  - `.../languages/c.md:692` says "The C bridge carries scalars and `const char *` only".
  - `.../introduction/doctor.md` and `.../languages/go.md` say "Go 1.21+" (`src/doctor.rs:353` says 1.22+).
  - `.../languages/typescript.md:918` says "`profile` needs Node 24+" (STATUS and FAQ: 22.6+, 22.23 via npx).
  - `.../introduction/agents.md` omits OpenCode and lists only 10 of the MCP tools.
  - `.../about.island.tsx:34` says "Two real ports so far".
- Meanwhile STATUS marks PHP and C# **Verified** and Swift/PowerShell/Kotlin Tested. A visitor sees "units cannot be bridged yet" for two Verified languages.
- Fix / verification improvement: include `docs/languages.md` and STATUS rows into the language pages (the site already has an include mechanism: `<!-- include: ... -->`) instead of hand-copying. Add a test that every `Status` line in `website/pages/en/docs/languages/*.md` matches STATUS.

### A8-08 [H2] [MEDIUM] [CONFIRMED] The x18n "7,925 recorded cases" number does not match the committed recordings

- Where: `docs/STATUS.md:14`, `docs/real-world.md:9`, `docs/examples.md:7`, `demo/x18n-core/README.md:9` and its table, against `demo/x18n-core/*/cases.jsonl` and `demo/fuzzy-rs/cases.jsonl`.
- Case counts:

  | Unit | README table | Committed |
  | --- | ---: | ---: |
  | `text-rs` | 1112 | 1250 |
  | `project-rs` | 1298 | 2817 |

  Sum of the committed files (fuzzy 2000, keys 1216, text 1250, message-tree 748, locale 916, schema 20, plugins 308, contracts 307, project 2817) is 9,582. The doc says 7,925.
- It is a stale figure, not a different claim, but a reader or agent cannot reproduce it from the repo. `x18n-builtins` (3,672) does match.
- Fix / verification improvement: a `scripts/check-claims.sh` run in CI that extracts `N/N` and "N recorded cases" next to a demo path and compares with `wc -l` of the matching `cases.jsonl`.

### A8-09 [H2] [MEDIUM] [CONFIRMED] "Prove it behaves the same" against "matches every recorded case, nothing more"

- Where:
  - `README.md:21` "prove it still behaves the same", `:115` "What counts as done".
  - `website/lib/messages/en.ts:120` hero "Prove it behaves the same", `:42`, `quick-start.md:588` ("prove it behaves the same").
  - `docs/how-it-works.md:18-19` ("a frame that proves the whole program"), `:295` ("A recording proves behavior").
  - `website/.../whole-apps/*` ("proved by replay").
  Against `docs/how-it-works.md:264` ("Passing means the Rust matches every case that was recorded, nothing more"), `docs/design/whole-app-port.md:259-260` (decision 51: "The pitch claims what is checked ... checked against the original's recorded behavior"), and the npm description ("checked against the original's recorded behavior").
- The project's own decision 51 says the pitch should not say "prove". The README tagline, hero and quick-start do.
- Fix / verification improvement: a docs lint that flags `prove|proves|proved|guarantee` outside quoted text, with an allow-list. Use "checks" or "matches every recorded case".

### A8-10 [H2] [MEDIUM] [CONFIRMED mechanism] `--redact` output is "safe to paste" but uses unsalted FNV-64 of values and of the arguments

- Where: `docs/how-it-works.md:38`, `docs/tools.md:109,342`, `docs/privacy.md:11-16`, `README` CLI help ("never values or arguments; safe to paste into an issue or hand to another agent"), code `src/mismatch.rs:426-435,524-535`.
- What happens:
  - The `case` field is `hash(&m["args"])`: FNV-64 of the canonical JSON of the whole argument list.
  - `expected_hash` and `actual_hash` are FNV-64 of any string, array or object result.
  - The code itself says "a small number or a boolean is too easy to guess from its hash, so those keep only their type". But `args == [5]` or `["admin"]` is hashed as a string `"[5]"` and is just as guessable.
  - FNV-64 is unkeyed and unsalted, so a dictionary or enumeration attack on short strings, small argument lists, ids or enum-like outputs recovers the value.
- Failing scenario: pasting a redacted mismatch for `check_password("hunter2")` into a public issue publishes a hash an attacker can dictionary-check offline.
- Fix / verification improvement: salt the hash per run (printed, so two runs from the same machine stay comparable only if the user shares the salt), or drop the value hashes for strings under N characters. State "hashes are not encryption: low-entropy values can be guessed" in privacy.md.

### A8-11 [H2/H6] [MEDIUM] [CONFIRMED] STATUS rows marked Tested depend on runtimes CI does not require; they can pass CI by skipping

- Where: `.github/workflows/ci.yml:macos` (`PYTHON_ANYTHING_REQUIRE: node,python3,go,ruby,java,cc,cargo,pwsh`); STATUS lines 20-25, 112-120; README table (Kotlin, Swift "Tested").
- What happens: `swiftc` is not in `PYTHON_ANYTHING_REQUIRE`. A macOS image without Xcode would skip `tests/swift.rs` and CI stays green while STATUS and README say "Tested". `php`, `dotnet`, `kotlinc` and the Android device are known not to be installed (STATUS discloses that). The `swiftc` gap is not disclosed beyond "it has been run on macOS arm64 only".
- Fix / verification improvement: add `swiftc` to the macOS `PYTHON_ANYTHING_REQUIRE`. Have the STATUS "Where the tests run" section generated from the workflow files, or tested by `tests/` against `ci.yml`.

### A8-12 [H2] [MEDIUM] [CONFIRMED] "gate passes" on Prettier and ESLint measures a thin wrapper, and predates the cheat checks

- Where: `docs/STATUS.md:14,61`, `docs/real-world.md:264-266,657`, `README.md:115`, against `src/gate.rs:200-208,219-225` (`port_files` is `crate/src/**.rs` only), `docs/pitfalls.md` ("`gate` checked less than it seemed for a split port"), and `docs/real-world.md:425-428`.
- What happens:
  - `eslint-stdin-rs`, `js-format-rs` and `doc-printer-rs` are what `gate` passes on. The ~33,700 lines of `linter-rs` and ~12,000 of `prettier-js-rs` are in dependency crates that the unwrap/panic/size/literals checks never read.
  - The README sells the "check for recorded answers pasted into the port" as part of "done".
  - The `literals`, `tests` and `recording` checks arrived in 5.0.0 (2026-11-25), after every real run listed (all dated 11-16 to 11-22). STATUS:55 says the cheat guard is "not yet run on a real port". Yet the Verified rows read "gate passes" with no date or version of the gate.
  - CHANGELOG 5.0.1/5.0.2 record that the new `literals` check "wrongly flagged" recorded error text and "failed the demo gate on macOS" before being fixed. So it is not known to pass on those ports.
  - CI gates only `demo/fixtures/*-rs` and `demo/fixtures/async-rs` (`ci.yml:106-109,182-184`). None of the `demo/real-world` crates is gated.
- Fix / verification improvement: say "gate (version X) passes on the wrapper crate; the port crates below it are checked by Y". Run `gate` over `demo/real-world/*` crates that have `cases.jsonl` in CI. The nine crates with committed cases have no `recorded-from.json`, so the `recording` check is silently not applicable to them. Add one so the check is exercised.

### A8-13 [H2] [LOW] [CONFIRMED] Real-world headline numbers have no recording in the repo

- Where: `demo/real-world/{prettier-rs,eslint-rs,ffmpeg-rs}/README.md` ("No ... recorded case is copied here", "no cases are kept here"); `docs/STATUS.md:14,19,61`.
- 17,224 (Prettier), 10,585 and 10,192 (ESLint) and 226,447 (ffmpeg) can only be re-derived by cloning the upstream, building it and running the scripts. This is disclosed in each demo README, but not next to the numbers in STATUS or real-world.md.
- The nine small crates (`go-path-rs` ... `vercel-ms-rs`) do have `cases.jsonl`, and their counts match the docs exactly (1,859; 2,941; 3,414; 2,642; 4,492; 1,838; 2,400; 1,617; 975). json-server's 514 `.toml` cases and 3,399 unit cases are committed and match.
- Fix / verification improvement: add the commit of the upstream clone and `scripts/verify.sh` output (counts) to a committed `RESULT.json` per big port, and have the claims script compare.

### A8-14 [H2] [LOW] [CONFIRMED] "Everything python-anything writes lives in `<repo>/rust/`"

- Where: `README.md:132`; against `docs/how-it-works.md:105` and `src/enable.rs` (`enable` writes a marked block into each original file), `setup` (agents' config files), `record --from-tests` (source files are temporarily instrumented, `src/from_tests.rs`), `bridge --out` (the docs' own example uses `--out demo/fuzzy-rs`).
- Fix: "Everything it generates lives in `rust/`; `enable` edits the original's files with one removable block."

### A8-15 [H2] [LOW] [CONFIRMED] Stale "Last real run" date for Prettier

- Where: `docs/STATUS.md:14` says Prettier 2026-11-18. The 17,224 at 7.9% fallback and 15,861-in-Rust figures come from the equivalence-check fixes in CHANGELOG 3.0.0 (2026-11-21, `CHANGELOG.md:1055-1059`). CHANGELOG 2.1.0 (2026-11-20) still has 15,837 and 8.1%.

### A8-16 [H2] [LOW] [CONFIRMED] Limits that the repo itself disproved are still written as current

- Where: `DECISIONS.md:113-114` and `docs/real-world-languages.md:218-223` and `website/.../c.md:692` ("C bridge carries scalars and `const char *` only", "output buffers stay in C"); `DECISIONS.md:119-121` (Java: "needs Maven dependencies ... cannot be recorded yet"); `DECISIONS.md:122-123` (no way to mark a UB case).
- Counter-evidence: `docs/types.md` C section (byte pointers, out-pointers, structs), `docs/real-world.md:467-637` (ffmpeg, 226,447 calls through those pointer shapes), CHANGELOG 3.4.0/5.0.2 (`CLASSPATH`), and CHANGELOG 3.0.0 (`diff` passes any answer when the original returned a pointer outside its arguments).

### A8-17 [H2] [LOW] [CONFIRMED] Website landing page drifts from the README

- Where: `website/lib/messages/en.ts:140` (stat "10 languages: eight with verified ports, Kotlin and PowerShell tested end to end") and `:5,229`.
- The README lists 11 (Swift too). The page says "tested end to end" while STATUS defines Tested as fixtures only. The batch sentence omits Swift. The Prettier alt text says "19x" while the visible figure is "18x" (`:248` vs `Home.tsx:139`; 18x is the 59-file run, 19x the 2,360-file run).

### A8-18 [H2] [LOW] [CONFIRMED] SECURITY.md lists only 1.x as supported

- Where: `SECURITY.md:8-11`, "Latest minor (1.x) Yes / Older No"; `Cargo.toml` is 5.0.2. Read literally, the current release is unsupported.

### A8-19 [H2] [LOW] [CONFIRMED] Design doc claims more than STATUS shows

- Where: `docs/design/whole-app-port.md:3` ("built, all six milestones ... in all six languages"), `:125-126` ("proved ... on one real open-source CLI per language before it is called done").
- STATUS shows real whole-app runs only for Node apps. Libraries have fixtures for C and TS only (`tests/fixtures/lib`); CHANGELOG 1.1.0 says "proven end to end in TypeScript, Python and C so far".

### A8-20 [H2] [LOW] [CONFIRMED] README claims without scope

- `README.md:117` `--pin-clock` "fixes the clock and random numbers on both sides": TS/JS (napi) and Python only (`docs/tools.md:71`); STATUS:42 says Python "untested on a real port".
- `README.md:154` Kotlin "Tested ... including Android": `docs/STATUS.md:37` says the on-device diff matched 279/291 and "12 ... not investigated".
- `README.md:117` "records every call it makes": `src/from_tests.rs:245-262` leaves out calls whose arguments include a function, symbol, cycle, RegExp, Error, URL, ArrayBuffer, boxed primitive or `toJSON` object. The count of dropped calls is not reported in the docs.

### A8-21 [H2] [LOW] [CONFIRMED] Minor internal inconsistencies

- `CHANGELOG.md:1142` says ffmpeg "135,773/135,773" and `:1104` says "226,447/226,447", both in the 3.0.0 entry.
- `CHANGELOG.md:1074` lists `fuzz` languages as seven; `docs/tools.md:201` lists eleven. The code does not restrict.
- `docs/real-world-languages.md` is titled "eight languages" but covers seven plus TS; the site's page is "six languages".
- `ACCESSIBILITY.md:18` says "The README's animated GIFs have no pause control"; `README.md` contains none.
- `docs/STATUS.md:51` (`enable` row) omits PowerShell, which `src/enable.rs:416` supports.
- `CONTRIBUTING.md:23` says Node "22.6+ works except for `profile`"; STATUS and FAQ say `profile -- node` works on 22.6+.

## Verification improvements for this area (ranked)

1. **Docs-facts test** (`tests/docs_facts.rs`), cheap and mechanical. Using the pattern of `tests/types_doc.rs` and `tests/tools.rs`:
   - the risk table against `Risk` (A8-02);
   - the README language table against `Lang::all()`;
   - the STATUS matrix columns against `enable::is_supported`, `ensure_batch_support`, `profile` refusals and `shadow` refusals (A8-04, A8-07);
   - `how-it-works` thresholds against `gate.rs` consts (MIN_STRING, MIN_DIGITS, LITERALS_FAIL, MAX_GROWTH, ALLOWANCE) and `analyze.rs` weights. These already agree today; the test keeps them agreeing.
2. **Claims script** (`scripts/check-claims.sh`, in CI). It extracts `N/N` and `N cases` next to a path, and compares with `wc -l` of the matching `cases.jsonl` or `app-cases` (A8-08, A8-13).
3. **Label lint.** Fail if a STATUS row labelled Verified contains "(fixtures)" or "not yet run on a real port"; add an Evidence column (A8-03). Lint for `prove|proves|proved|guarantee` outside quotes (A8-09).
4. **Retraction registry.** A `docs/retracted.toml` of withdrawn claims (Java 3x, Go 3.3-4.1x) that a test greps for across `docs/`, `website/` and `DECISIONS.md` (A8-06).
5. **Single source for website language pages.** Include STATUS and `docs/languages.md` rows instead of hand copies; fail the website build when a page says "units cannot be bridged yet" for a language STATUS marks Verified (A8-07).
6. **CI honesty:**
   - add `swiftc` to macOS `PYTHON_ANYTHING_REQUIRE` (A8-11);
   - gate the committed `demo/real-world/*` crates (A8-12);
   - add a `bwrap` job so the Linux sandbox claim has a run (A8-05).
7. **Mutation self-test for the error path** (A8-01): break a port's error type or message, and assert `diff` fails. If it cannot fail on TS, document it in the FAQ.
8. **Redaction:** salt the hash, or add a privacy note (A8-10).

## Things checked and found sound (so nobody re-checks them)

- Risk severities for all 31 listed titles match `Risk::severity()`.
- Readiness weights (risk log, `lines/40`, fan-in 1.5 up to 15, deps 12/4, tests +10/+4), priority weights (`density*4` up to 50, tests 30/15, size bands 80/600), and `start_here` rules (10, <3 fallback, size floor) match `src/analyze.rs`.
- Gate thresholds (8 chars, 5 digits, 3 literals, 3x + 50) match `src/gate.rs`.
- Command timeouts (30 min tests/builds, 60 s quick, 10 s case) match `src/process.rs` and `src/harness.rs`.
- `go --rounds` defaults to 3. `enable` supports TS, Python and PowerShell only. `--batch` is refused for C, PHP, C#, PowerShell and Swift only.
- Doctor minimums are Go 1.22, JDK 17, PowerShell 7.4 and Swift 5.9. Rust MSRV is 1.97 (`Cargo.toml`, CI `msrv` job).
- Demo case counts equal the docs for Go (2,642), Ruby (1,617), Python (2,400), Java (4,492), C (1,859, one removed by hand as stated), PHP (1,838), C# (2,941 plus 2 known-diffs), vercel/ms (975), Fuse.js (3,414), x18n-builtins formats (3,672) and `fuzzy-*` (2,000 each).
- json-server: 514 case files, and 243+461+853+1346+289+207 = 3,399 unit cases.
- ffmpeg: ten crates, per-crate counts sum to 226,447; the "18 even, 8 faster, 16 slower of 42" tally reproduces (I recomputed it).
- ESLint: 8,856+902+555+272 = 10,585; 8,848+886+458+12 = 10,204; the fallback reasons sum to 381 = 3.6%.
- Prettier: milestone case totals (3,143 -> 4,621 -> 5,468 -> 8,812 -> 15,162 -> 17,224) and the per-language "not in Rust" remainders are arithmetically consistent.
- `docs/evals.md` figures (3 runs x 2 arms x 3 cases = 18; 150 turns; 45 minutes; held-out 40/45/36) match `evals/*/case.yaml` and `evals/heldout/*.jsonl`. It claims no results.
- `docs/privacy.md`: the CLI has no outbound HTTP client (`Cargo.toml` dependencies, no `ureq`/`reqwest`). `reqwest` appears only in generated front doors.
- `CONTRIBUTING.md` lists all 50 test files. `website/content/cli-help.json` has all 24 top-level plus 7 `app` commands, at version 5.0.2.
- The status tables in the DE, TR, JA, ZH, ES, RU and KO READMEs carry the same case counts as `README.md`.
