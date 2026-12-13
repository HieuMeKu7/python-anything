# python-anything and REA, side by side

What each project does, how each decides what it may claim, and which of REA's practices this
change brings into python-anything, with the tests that hold them. REA (Reverse Engineer Anything,
`morluto/rea`, npm `rea-agents`) is the project DECISIONS D1 already names as the same shape: a
toolkit a coding agent drives, with the checks the agent cannot do reliably built in.

## Method

- **Versions read.** python-anything 5.2.0 at `9dde0cb`. REA 7.0.0 at `35f5e10` (2026-12-07), a
  shallow clone. Paths below that start with `src/`, `docs/`, `scripts/` or `tests/` inside REA are
  relative to the REA repository and say so.
- **Five read-only studies of REA**, one per area: architecture and tool catalog; evidence,
  caching, verification and setup; result shape, errors, limits and CLI/MCP parity; JavaScript
  analysis; process supervision and runtime capture. Each REA claim below names the file it comes
  from. Nothing was copied: both projects are MIT, and every idea taken was rewritten in
  python-anything's own terms.
- **Measured before changing.** python-anything was run on REA's own repository (`analyze`,
  `obligations`), and `profile` on a TypeScript project compiled with source maps, to see whether
  the gaps the studies suggested were real (sections 1 and 7). Sizes are bytes of compact JSON
  unless said otherwise. Machine: Linux x86_64 container, 4 cores.

## The two projects

| | python-anything | REA |
| --- | --- | --- |
| For | Moving code to Rust piece by piece and proving each piece behaves as before | Explaining how a feature of an app works, down to the binary, with the evidence behind each claim, so an agent can build its own version |
| Input | A repository's source in 11 languages: TypeScript/JavaScript, Python, Go, Ruby, Java, Kotlin, C, C#, PHP, PowerShell, Swift | Shipped artifacts: native binaries, JavaScript and Electron apps, .NET assemblies, APKs, firmware images, websites, network captures |
| Output | Rust crates with bindings, recordings, verdicts (`diff`, `gate`), a Rust front door for a whole app | Evidence records, ledgers and reports; the rebuilt code lives in the user's project |
| Agent interface | MCP server (32 tools, 55,221 bytes of `tools/list`), CLI, skill | MCP server (234 tools and 4,029,995 bytes in REA's own measurement, `docs/verification/mcp-catalog-codex-2026-11-05.md`; `scripts/verify/advertised-schemas/tools` now pins 285 schemas), CLI, skill |
| Built on | Rust; oxc for TS/JS, tree-sitter for the rest | TypeScript on Node (Babel, zod); providers wrap Ghidra, Hopper, IDA, rizin, Frida, Playwright and others |
| Size at the commit read | `src/` 160 files, 185,386 lines of Rust; `tests/` 86 files, 53,368 lines; 2,916 `#[test]` | 10,401 files; `src/` 5,436 files and 1.6 M lines of TypeScript (1,797 of them colocated test files); `tests/` 3,368 files, 795 k lines |

## What they share

Both are built on the same refusals, reached separately:

- **An unknown is not a pass.** REA: "`fail`, `unknown`, `unsupported`, `truncated`, and `skipped`
  never aggregate to `pass`" (`docs/development/reconstruction-readiness.md`). python-anything:
  "A check that cannot run fails; it never reads as nothing to check" (L16).
- **Loosening is visible.** REA counts every normalisation it applies to a replay
  (`src/application/environment/environmentCompareDiff.ts`); python-anything prints every tolerance,
  key-order relaxation and known difference on the verdict's first line (L17).
- **Obligation ledgers that close only on proof.** REA's
  `build_reconstruction_obligation_ledger` closes a claim only with a verifier bound to the owner's
  digest, and an empty bundle gives an `unknown` ledger, never closure
  (`docs/reference/reconstruction-obligation-ledgers.md`). python-anything's `obligations` registry
  calls no surface family complete, and only a person waives or attests (O26, O39).
- **The agent drives; the tool checks.** Neither calls a model itself. Both ship a skill whose
  rules are pinned by tests.

They differ in what they check. python-anything compares a port with the original, function by
function and then process by process. REA establishes what an artifact does, and leaves the
comparison of a rebuild to the project that rebuilds it: its DX-Ball showcase rebuilt one function
in C and checked it against 3,205 cases of the original x86 code in the reconstruction's own
repository (`website/evidence/dx-ball-sound-pan.md`), not through a REA tool.

## Area by area

### 1. Results an agent can read

**REA.** A tool result over a delivery budget, 32,768 bytes of compact JSON by default, is
delivered as the tool's summary view plus `delivery` facts (`budget_bytes`, `complete_bytes`,
`estimated_complete_tokens`, `retained`, `next`), and the complete record stays retrievable.
Claude Code moves MCP results above 25,000 tokens out of context, and dense JSON measured about
2.9 bytes per token (`docs/reference/limits-and-recovery.md`, `src/domain/agentResultBudget.ts`).
The budget never refuses work and never truncates; an invalid budget setting leaves delivery
complete rather than guessing. Admission limits, which do refuse work, are a separate thing with
their own facts.

**python-anything before.** Every tool answered with its complete result. Run on REA's repository,
`analyze` answered with 792,878 bytes (310 units; 1,112,712 bytes as the CLI pretty-prints it),
`obligations` with 7,556,188 bytes (25,148 obligations, 4,504 unresolved sites) and
`obligations --check` with 7,379,362 bytes: about 264,000, 2,520,000 and 2,460,000 tokens. No agent
could read any of the three.

**Adopted** (section "What this change adopts", item 1): the same budget, a summary view for the
three tools whose results grow with the repository, and a `result` tool that pages the kept result.
On REA the three answers became 23,431, 27,038 and 29,123 bytes.

### 2. Errors

**REA.** Every failure is a typed error with one projection for the CLI and MCP: `code`,
`category`, `retry_class` (`same_call`, `change_first`, `never`, `unknown_outcome`), a required
`remediation.action`, an optional small `recovery`, and `details` that keep what was learned before
the failure. A tag without a classification row fails compilation
(`src/domain/analysisErrorClassification.ts`, `src/domain/analysisErrorProjection.ts`); a script
generates the error catalogue and its JSON Schema (`scripts/generate-error-schema.mjs`).

**python-anything.** MCP failures carry `code`, `retryable` and `next`, but the code is found by
matching the error's text against 17 kinds in order (`FAILURES` in `src/mcp.rs`), and O41 records
one case where the order mattered. The CLI prints the message only. Not changed here: it touches
every command. It is the first follow-up below.

### 3. Identity of what was checked

**REA.** Evidence ids are `ev_` plus the SHA-256 of canonical JSON (RFC 8785) of the semantic
content; display metadata such as paths stays out, so two checkouts agree, and a record whose id
does not match its content is refused (`src/domain/evidence.ts`). A directory digest is framed
(`rea-directory-tree`, version, count, length-prefixed paths) and a tree that cannot be read whole
gives `partial` with reasons, never a digest (`src/domain/directoryTreeDigest.ts`). Producer
identity covers the release and the bytes of every embedded script
(`src/filesystem/ProducerIdentity.ts`).

**python-anything before.** `recorded-from.json` held one FNV-1a 64 fingerprint over the unit and
the files it imports, so a stale recording could only say "the unit changed", and the framing of
the hash (NUL separators) let different file sets give the same input.

**Adopted** (items 3 and 7): a SHA-256 per file, keyed by its path from the root, and the runtime
the recording was made under. The fingerprint is kept unchanged so recordings made before stay
valid.

### 4. Verdicts and unknowns

**REA.** Coverage is `complete`, `partial` or `unknown`, and unknown beats partial; a comparison
is `unchanged`, `changed` or `unknown`; a verification summary must count its items as they are
(`src/domain/coverage.ts`, `src/domain/process/processComparison.ts`,
`src/domain/reconstructionVerificationSchemas.ts`).

**python-anything.** `diff`, `gate`, `held-out` and `selftest` already refuse what they cannot
check (L16, L17, L18). One place did not: `doctor::grade` graded a runtime whose version it could
not read as `ok`, so a required `cargo` that printed something unexpected passed the minimum-version
check, and with `JAVA_TOOL_OPTIONS` set it read Java's version from the JVM's notice about those
options. **Adopted** (item 4).

### 5. Checking the checker

**REA.**

- Mutation testing with Stryker on named targets, every target resolved to exactly one syntax
  node; pull requests run a dry run, a daily sweep must produce non-empty reports, and the score
  does not block (`stryker.config.mjs`, `scripts/lib/reverse-tools-mutation-targets.mjs`).
- 111 CLI transcript goldens with exit code, stdout and stderr; orphan and missing goldens fail
  (`tests/boundary/cli/cliParityGoldens.test.ts`).
- CLI and MCP must give the same Evidence apart from how the caller spelled a path
  (`tests/fixtures/cliMcpEvidenceParity.ts`).
- Every advertised schema is compiled in the regex engines clients run (V8, Go RE2, Python `re`,
  Rust `regex`, ...), because one pattern an engine refuses can make a client drop the whole
  catalog (`scripts/verify-advertised-schemas.mjs`).
- Coverage matrices: each provider capability names its test cases or an exemption with a reason,
  and stale entries fail (`tests/conformance/providerCapabilityConformance.test.ts`).

**python-anything.** `selftest` plants wrong ports and requires the check meant to refuse each to do
so (L18); `tests/tools.rs` checks tool and CLI parameters against each other and regenerates
`docs/tools.md`; `tests/plugin.rs` pins every rule of the skill; mutation testing is run by hand
with the rules in `docs/pitfalls.md`. There are no CLI transcript goldens, no comparison of CLI and
MCP results, no schema check in other engines and no mutation job in CI: follow-ups 7 and 8.

### 6. Running other programs

**REA.** Each child gets a run token in its environment; a process counts as REA's only when the
token is read between two matching start-time reads, so a reused PID is never signalled; a process
group is signalled only while a member proven to carry the token pins it; cleanup is verified by
polling until no carrier is left, and a cleanup that cannot be verified is reported, retried and
kept, not dropped (`src/process/ProcessOwnership.ts`, `src/process/ProcessOwnershipObservation.ts`,
`src/process/TokenOwnedTermination.ts`, `src/process/RetainedCommandCleanup.ts`). Output keeps a
head and a tail with both counts, cut on UTF-8 boundaries, and the stream is drained to its end
(`src/process/BoundedOutputExcerpt.ts`).

**python-anything.** Every child runs through `crate::process`: stdin closed, a time limit, its own
process group, and capture that a shutdown can wake on Unix (L20). A daemon that leaves the group
(`setsid`) is out of reach, as it is for REA without the token sweep. Follow-up 2.

### 7. Reading JavaScript

**REA.** Babel with error recovery, a binding index and a semantic IR per file; bundles split into
factory modules with parameters bound by position; bundler helpers recognised by template; CommonJS
`exports` tracked through reassignment; effects attributed to `fs`, `http` or `process` only when
the callee is proven to be the real builtin, otherwise labelled a candidate
(`src/domain/javascript/javascriptSemanticDataEffectHelpers.ts`,
`src/domain/javascript/javascriptCommonJsExportReceivers.ts`). Source maps are read from real
comment tokens; index-map sections are never fetched, and that is a stated limitation
(`src/domain/sourceMapFormat.ts`, `src/javascript/sourceMaps/SourceMapDecoder.ts`). Call
resolution stays inside one file.

**python-anything.** oxc parses every file; `bridge` follows types through imports, re-exports and
`extends`, and its rules are shared with `analyze` and `profile`; calls are followed, into other
units too, to keep a caller of a function that reaches app state (`bridge::state_through_calls`). It did not read source
maps. A workload that ran compiled JavaScript was profiled at `dist/`, outside every unit, so
`profile` and `go` could not point at the TypeScript to port. **Adopted** (items 5 and 6), using
REA's decoding rules.

### 8. Profiling

**REA** has no CPU profiler. Its only hot-code signal is V8 precise coverage (call counts per
range) over the DevTools protocol (`src/browser/execution/CdpPreciseCoverage.ts`).

**python-anything** profiles with each runtime's own profiler (node `--cpu-prof`, cProfile, Go pprof,
JFR, a Ruby tracer; S8, S13) and ranks the repository's functions by inclusive time. With item 5 it
now also places compiled JavaScript at its source.

### 9. Setup and doctor

**REA.**

- Setup is a plan, then approval, then apply: each action discloses its target, operation, backup,
  commands and network origins, and a run without a terminal and without `--yes` returns
  `needs_confirmation` (`src/application/SetupPlan.ts`).
- A backup is reused only when its bytes equal the current file; otherwise the current file goes to
  a new recovery copy named by its digest (`src/application/SetupRecoveryBackup.ts`).
- Ownership of an entry (`owned`, `foreign`, `unknown`) is kept apart from its state (`aligned`,
  `stale`, `missing`, ...), and setup repairs only what it owns
  (`src/application/ClientRegistrationStatus.ts`).
- `doctor` can be scoped to one provider or client; only the checks in scope decide the exit code
  (`src/application/DoctorScope.ts`).

**python-anything.** `setup` writes each agent's file through a temporary file and keeps the first
`.python-anything.bak` as the file before the first change, by design and with a test
(`the_backup_keeps_the_file_as_it_was_before_the_first_change`). `doctor` checks runtimes, agent
entries and the MCP server, and **now grades an unreadable version `unknown`** (item 4). The rest
is follow-ups 6 and 9.

### 10. Differential testing

REA has no function-level differential runner (section "What they share"). python-anything's core
is one: `record`, `diff`, `gate` (with `literals`, `tests`, `recording`, `spawns` and `held-out`),
`fuzz`, `selftest`, then `app record` and `app replay` at the process boundary and `lift`. This is
where python-anything is ahead, and REA offers nothing to take here.

### 11. Documentation

**REA** refuses literal tool counts in living prose and checks that README translations link to
the same places (`scripts/lib/docs-facts.mjs`); generated files fail with the command that
regenerates them (`scripts/lib/generated-file.mjs`). **python-anything** keeps `docs/pitfalls.md`,
`DECISIONS.md` and `docs/STATUS.md`, and "every number in the docs is measured", but nothing checks
the 26 README translations against `README.md`: commits `6adbf6a` and `38ae3cf` each edited all of
them by hand. Follow-up 13.

## What this change adopts

Each item names its REA source, what changed, and the tests that hold it.

1. **A delivery budget, and `result`** (REA `docs/reference/limits-and-recovery.md`,
   `src/domain/agentResultBudget.ts`, `src/server/ToolResultDelivery.ts`).
   - `analyze`, `obligations` and `obligations_check` take `detail`: `auto` (the default over MCP)
     gives the complete result when its compact JSON fits 32,768 bytes
     (`PYTHON_ANYTHING_RESULT_BUDGET_BYTES` changes it, `0` turns it off), and otherwise its summary
     view with `delivery` facts; `summary` and `complete` ask for one or the other. The CLI takes
     `--detail` with `--json` and defaults to `complete`, so scripts see no change.
   - The summary keeps the first items of each list, each with `at`, its JSON pointer in the
     complete result, and `delivery.omitted` counts the rest. `analyze`'s units come in the plan's
     order (`start_here` first, then by priority), with counts in place of file lists.
   - The complete result is kept in the user cache under the SHA-256 of its JSON, 7 days, at most
     256 MiB (least recently used removed first). `result` (MCP tool and CLI command) selects a
     part by `pointer`, filters a list with `match`, and pages it with `offset` and `limit`, each
     answer held to the same budget. On REA,
     `result <id> --pointer /obligations --match family=env` found 209 of the 25,148 obligations.
   - The budget only chooses between the complete result and its summary: it never refuses or
     cuts. If even the smallest summary is over it, the answer is the delivery facts alone, which
     still lead to `result`. If the result cannot be kept, `retention_failure` says why and `rerun`
     says to ask for `complete`.
   - Tests: 16 unit tests in `src/delivery.rs`, 4 in `tests/delivery.rs` (CLI and MCP),
     `speaks_mcp` and `tests/tools.rs` for the tool list; `docs/tools.md` regenerated.
2. **`bridge` lists what it kept, as facts** (REA's rule that what an operation leaves out is
   stated as data, not only prose). `bridge`'s outcome, and so the MCP `bridge` answer, has `kept`:
   each export that stays in the original with its file, line and reason, for every language. The
   notes still say the same in sentences. Test:
   `the_outcome_lists_each_kept_export_with_its_place_and_reason`.
3. **Per-file digests in recordings** (REA `src/domain/directoryTreeDigest.ts`,
   `src/kuna/KunaCacheManifest.ts`). `recorded-from.json` gains `file_sha256`: the SHA-256 of
   every file the fingerprint covers, keyed by its path from the repository root (a file outside it
   is `(outside the repository)/<name>`). A stale recording now names its files:
   `src/a.ts changed since it was recorded (changed: util.ts (imported); added: src/c.ts; removed:
   src/b.ts): re-run ...`, five at most and then a count. A recording is stale when the fingerprint
   or any digest differs, so a change that keeps the 64-bit fingerprint is still caught. A recording
   made before digests is judged by its fingerprint as before. Tests (in `src/recording.rs`):
   `the_recording_keeps_each_files_digest_by_its_path_from_the_root`,
   `a_stale_recording_names_the_files_that_changed`,
   `a_change_that_keeps_the_fingerprint_is_stale_by_its_digest`,
   `a_recording_made_before_digests_is_judged_by_its_fingerprint`,
   `a_long_list_of_changed_files_is_cut_with_a_count`, `digest_keys_are_paths_a_person_writes`.
4. **`doctor`: an unreadable version is `unknown`, not `ok`** (REA
   `src/domain/evidenceCompletionLedger.ts`, `docs/development/reconstruction-readiness.md`). A
   runtime that runs but prints no version python-anything can read, where a minimum applies, is
   `unknown`: the detail quotes what it printed and the minimum, a required one fails the report,
   and the fix for `cargo` is `rustup update stable`. Looking for where else a version was read
   wrongly found one: a JVM started with `JAVA_TOOL_OPTIONS` set prints `Picked up
   JAVA_TOOL_OPTIONS: ...` before its version, and `doctor` read the first number of that line, so
   in this container Java's version was 127, from `-Dhttps.proxyHost=127.0.0.1`, and a Java 11
   would have passed the minimum of 17. The banner now skips the JVM's notices. Tests:
   `a_runtime_whose_version_cannot_be_read_is_unknown_not_ok`,
   `a_jvm_options_notice_is_not_read_as_the_version`,
   `runtimes_are_graded_against_their_minimum`, and `tests/doctor.rs` accepts the new status.
5. **`profile` reads source maps** (REA `src/domain/sourceMapFormat.ts`,
   `src/javascript/sourceMaps/SourceMapDecoder.ts`). New module `src/sourcemap.rs` follows only the
   script's own `//# sourceMappingURL=` (a file or a `data:` URL; a map on the network is reported,
   not fetched; an index map with `sections` is refused with the reason), decodes VLQ mappings, and
   maps a position to the greatest segment at or before it across lines, so a generated-only segment
   maps to nothing. A frame of compiled `.js`, `.mjs` or `.cjs` is reported at the source and line
   its map names; a source in `ignoreList` (or `x_google_ignoreList`) counts as a library; a map
   that cannot be used leaves the frame at the compiled file and says why. When `sourcesContent`
   differs from the file on disk, the report says the source changed since the build. The report's
   `source_maps` lists each script with its sources, why its map was not used, and the sources
   edited since the build. On a project compiled by `tsc`, `profile . -- node dist/main.js` now
   reports `scoreAll` at `src/score.ts:11` in unit `src/score.ts`, with "port it"; before, the
   time sat in `dist/`, outside every unit. Tests: 12 in `src/sourcemap.rs`;
   `compiled_frames_are_reported_at_the_source_their_map_names` in `src/profile.rs`.
6. **`go` says why a compiled workload records nothing.** Calls are captured in the TypeScript
   source, so a workload that runs `dist/` captures none. `go` now says so and names the fix (run
   the workload from the source, for example through `npx tsx`), and when Node cannot load the
   source as a module it suggests `record --module` with the compiled script. Tests:
   `a_workload_that_runs_compiled_code_says_why_it_captured_nothing`,
   `a_source_node_cannot_load_is_recorded_from_the_script_the_workload_ran`.
7. **The runtime a recording was made under** (REA `src/filesystem/ProducerIdentity.ts`,
   `src/hopper/HopperAnalysisProfile.ts`, where an analysis profile names the provider's version).
   `record` saves `runtime` in `recorded-from.json`: the program the harness runs the original with
   (`node`, `python3`, `java`, the C compiler, ...) and the first line of its version banner, read
   the way `doctor` reads it. `diff` and `gate` compare it with the runtime on the machine now and,
   when they differ, add a note, not a failure: "the recording was made under `node` (v22.11.0) and
   this run uses `node` (v24.1.0): a mismatch may come from the runtime rather than the port".
   `map` does not ask, so it starts no program per crate. Tests:
   `a_recording_made_under_another_runtime_is_noted_not_failed`,
   `verify_notes_the_runtime_only_when_asked`, and `a_changed_original_makes_the_recording_stale`
   in `tests/recording.rs` reads the runtime a real `record` saved.

## Considered and not adopted

- **A catalog that advertises a few tools first** (REA's `hot-cold` profile,
  `src/server/ProgressiveToolCatalog.ts`). REA needs it at 4 MB of tool schemas. python-anything's
  `tools/list` is 55,221 bytes for 32 tools.
- **Refusing when even the summary is over the budget**, as REA does. python-anything answers with
  the delivery facts alone, which lead to the kept result, so nothing has to be refused.
- **Replacing the first setup backup when the file changed since.** python-anything's
  `.python-anything.bak` is defined as the file before the first change, and a test holds it. REA's
  extra recovery copy is additive and is in follow-up 9.
- **Content-addressed ids for every verdict** (REA's Evidence ids). A change to every JSON contract
  for a gain the recording digests already give where it matters (knowing what was checked).
  Revisit with follow-up 1.

## Where python-anything is ahead

- **Differential testing of a port against its original**, with guards against the ways an agent
  makes a port pass without being the function (literal tables, deleted tests, edited recordings,
  running the original, held-out inputs), and `selftest` to show each guard refuses its cheat.
- **CPU profiling** on five runtimes (Node, CPython, Go, the JVM, Ruby), which REA does not have.
- **Process-boundary replay and `lift`**: a Rust front door replaces the original app only when its
  recorded cases replay without the original present.

## Follow-ups, ranked

1. **Typed errors.** Raise errors with their code where they happen (an error type read back with
   `downcast_ref`) instead of matching message text in `FAILURES`; add `retry_class` with
   `unknown_outcome` for a `record` stopped while writing; give the CLI's `--json` the same codes;
   generate the list of codes. REA: `src/domain/analysisErrorClassification.ts`,
   `src/domain/analysisErrorProjection.ts`, `scripts/generate-error-schema.mjs`.
2. **A run-token sweep** for children that leave their process group (Gradle daemons, dev
   servers): a token in each child's environment, read between two start-time reads on Linux, and
   cleanup verified by polling. REA: `src/process/ProcessOwnership.ts`,
   `src/process/ProcessOwnershipObservation.ts`, `src/process/LinuxProcessStat.ts`.
3. **A digest manifest for built libraries** instead of modification times: the sources' digest
   taken before cargo starts, the toolchain's identity and the artifact's digest in a file next to
   the library, so a save during a build mismatches by construction. Today `src/harness.rs`
   carries workarounds for macOS clone times, WSL's whole-second times and saves during a build.
   REA: `src/process/DarwinHelperCache.ts`, `src/kuna/KunaCacheManifest.ts`.
4. **The harness in the recording's identity**: the digest of the generated driver and the
   python-anything release that wrote it, next to the runtime item 7 saves, so a recording made by an
   older driver says so before it is compared. REA: `src/filesystem/ProducerIdentity.ts`.
5. **Pin app replay normalizers to the recording.** They live in
   `rust/app-cases/python-anything.json`, which `lift` lists as a gap; whether widening one after
   `app record` lets a wrong front door pass was not checked in this change. REA counts each
   normalisation it applies (`src/application/environment/environmentCompareDiff.ts`).
6. **A scoped `doctor`, and ownership apart from state** for agent entries (`--lang go` decides
   the exit code from Go's checks alone; an entry that points at a missing executable is "owned but
   stale" with one command to repair it). This session's own MCP server failed to start with
   "Executable not found in $PATH": the case REA reports with a repair command. REA:
   `src/application/DoctorScope.ts`, `src/application/ClientRegistrationStatus.ts`.
7. **CLI transcript goldens and CLI/MCP result parity**: exit code, stdout and stderr for the
   error paths (no library built, a stale recording, an unknown command), recorded with an
   environment variable, orphans failing; and the `mini` fixture through `--json` and through MCP
   with equal results. REA: `tests/boundary/cli/cliParityGoldens.test.ts`,
   `tests/fixtures/cliMcpEvidenceParity.ts`.
8. **Mutation testing in CI**: named targets checked to match at least one mutant, `--in-diff` on
   pull requests, a nightly sweep with `CARGO_TARGET_DIR` unset (pitfalls) that fails only on a
   failing baseline or an empty report. REA: `stryker.config.mjs`,
   `scripts/lib/reverse-tools-mutation-targets.mjs`.
9. **Setup as plan, approval, apply**, with a recovery copy when the file changed since the first
   backup and foreign entries left alone. REA: `src/application/SetupPlan.ts`,
   `src/application/SetupRecoveryBackup.ts`,
   `src/application/ClientConfigurationPublication.ts`.
10. **Proven builtins for TS effects**: resolve a callee through oxc's symbols to `require("fs")`,
    an `import` or an unshadowed global before calling it a file, network or clock effect, and
    label the rest candidates. REA:
    `src/domain/javascript/javascriptSemanticDataEffectHelpers.ts`,
    `src/domain/javascript/javascriptSemanticGlobalReference.ts`.
11. **`selftest` as a coverage matrix**: every `gate` check named by a plant that it must refuse,
    or by an exemption with a reason, and an accepted twin next to each refused plant so a check
    that refuses everything fails. REA:
    `tests/conformance/providerCapabilityConformance.test.ts`.
12. **Counted differences in replay**: at most 20 per case with `differences_total` and
    `differences_omitted`, each with a category. REA:
    `src/application/environment/environmentCompareDiff.ts`.
13. **Doc fact checks**: a test that compares the language and status tables of the README
    translations with `README.md` and names the file that drifted. REA:
    `scripts/lib/docs-facts.mjs`.
