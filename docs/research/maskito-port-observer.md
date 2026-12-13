# Observer log: porting maskito to Rust with python-anything

An independent observer reads the transcript of the porting session ("Maskito port to Rust") and
records where python-anything helped and where it got in the way. Target: maskito
(`taiga-family/maskito`, commit `5bb93e4`, v5.6.1): `@maskito/core`, `@maskito/kit`,
`@maskito/phone`. The task given to the porting agent: port with python-anything, make performance
significantly better, and keep behaviour 100% identical.

Times are UTC on 2026-12-06. Event ids are the first 8 characters of the transcript event uuid.
"Observation" is what the transcript shows; "Interpretation" and "Proposal" are the observer's.

Coverage so far: events from the first (22:48:27) up to `c1370e74` (02:00:16, 2026-12-07), plus two messages the porting session sent the observer (01:59 and 02:21 UTC). Items known only from those messages are marked "reported". This is the final version; events after 02:00 (final regex engine vendored, quiet-machine bench, commit) were not observed. Since 23:15 the transcript interleaves the main agent and its regex sub-agent; entries say which when it matters.

## 1. Timeline

| Time | Event | Step |
|---|---|---|
| 22:48:27 | `d6ab6945` | Task given: port maskito with python-anything, faster and 100% identical, plus an observer. |
| 22:48:31 | `723c4293`, `5b6eec56` | Orientation: README, `docs/STATUS.md` (46 KB, persisted to a file because too large for one tool result). |
| 22:48:36 | `0f80fec4` | Toolchain check: Node v22.23.5 on PATH, cargo/rustc 1.97.0, 4 cores, 15 GB RAM. |
| 22:48:41 | `f3a3b39a`, `1d564f58` | Reads `skills/python-anything/SKILL.md` and `skills/python-anything/languages/typescript.md`. |
| 22:49:21 | `b6d47df6` | Clones maskito (depth 50) into `/home/user/work/maskito`. |
| 22:49:27 | `218e7042` | Sizes the code: ~7.5k lines of TS in core + kit + phone, 66 Jest spec files. |
| 22:50:08 | `db65f0bb` | Builds the python-anything CLI itself (`cargo build --release`, background). |
| 22:50:08 | `f2a6ab3b`, `47c88c0c` | Reads `docs/real-world.md` (vercel/ms, Fuse.js write-ups) as a model for a library port. |
| 22:50:45 | `8a64db56` | `npm ci` fails: `EBADENGINE` (see F1). |
| 22:51:05 | `9f02cc35` | `npm ci` again with `/opt/node24/bin` first on PATH; succeeds at 22:52:02 (3211 packages, 51 s). |
| 22:50:48–22:50:55 | `2876c8f4`…`04a16de8` | Plans six tasks: observer, analyze, adapter+bridge+record, port, gate+bench+batch, docs. |
| 22:51:42 | `16c2c625` | Starts this observer session. |
| 22:51:50–22:52:02 | `14192948`, `d0f68ea0` | Reads maskito core (`MaskModel`, processors, utils) and kit number mask source by hand. |
| 22:52:06 | `90e9ad71` | Runs maskito core Jest: 7 suites pass (~4 s). |
| 22:52:12 | `be7c218d` | Runs kit and phone Jest: all green (core 60, kit 1,275, phone 36 tests). |
| 22:53:33 | `ed188657` | CLI built (~3.5 min); symlinks it into `/root/.local/bin`; `python-anything analyze .` in 0.09 s. |
| 22:53:35 | `0dfe2e1a`, `1a68a98e` | Reads the plan: 10 packages, 298 files, 106 units; 78 ready, 25 caution, 0 blocked, 3 keep. |
| 22:54:28 | `735fc8be` | Hand-written JS baseline bench of maskito via an esbuild bundle (e.g. number transform 107,763 ns/call, date transform 9,593 ns/call). |
| 22:55:27–22:56:35 | `b6e0aa35`…`1ba938ac` | Reads kit date/time/date-time/date-range masks, plugins and phone (libphonenumber-js) source by hand. |
| 22:58:12–23:01:11 | `b3dbc66e`…`3206f581` | Reads python-anything internals: Fuse.js demo adapter, `src/ts/shape.rs`, `src/fuzz.rs` (held-out), `src/harness.rs` value generator, generated `js.rs`. |
| 23:02:27–23:02:46 | `99ca1bad`, `0df76c8b` | Own probes of V8 behaviour (`Intl.DateTimeFormat` years, number printing, Annex B regex syntax). |
| 23:04:20 | `02f5754a` | Writes a plain-data adapter `projects/rust-adapter/src/maskito.ts` (a `MaskSpec` instead of options full of closures and RegExps). |
| 23:04:31 | `74e62de3` | `python-anything bridge . projects/rust-adapter/src/maskito.ts --kind napi --name maskito-rs --end-state bindings --batch transform:value`: 12 exports, none kept in TS. |
| 23:04:48 | `a24111a2` | Bundles the adapter with esbuild (did not try `record` on the `.ts` first, see F4). |
| 23:04:52 | `fec208fe` | `record --module ... --messages` fails in 0.7 s: `error: unexpected end of hex escape at line 1 column 482` (F3). |
| 23:07:14 | `6f7e951d` | Porting agent's context compacted (about 19 minutes in; see F5). |
| 23:07:16–23:12:14 | `ff4c8b72`…`235b6210` | Diagnoses and fixes python-anything's TS recorder and shadow for lone surrogates in error messages; adds a regression test in `tests/loop.rs`, and checks it fails without the fix. |
| 23:12:20 | `b4cad3b1` | Rebuilds the CLI; the recording holds 2,630 cases over 12 functions, 6 with `$utf16`. |
| 23:13:04–23:13:56 | `0d1bf287`…`f18728ab` | Evaluates the `regress` crate (ECMAScript regex) against V8 with a hand-written differential script: 82/86 agree (F6). |
| 23:15:41 | `4ff32b02` | Starts a background sub-agent to build "a self-contained Rust implementation of JavaScript's `RegExp` ... matching Node 24's V8 exactly" in `/home/user/work/jsre` (F6). |
| 23:16:03 | `8b532d5c` | Re-records with the fixed CLI: `Recorded 2630 cases (946 threw)`. |
| 23:16:07–23:21:38 | `b914d623`…`f38023c7` | Downloads V8 sources (regexp parser, compiler, builtins, `string.cc`) from the Node v24.22.3 tree and reads them in chunks (mostly the sub-agent's events, interleaved in the transcript). |
| 23:20:59–23:26:24 | `3d57661f`…`52688f77` | Probes V8 limits: number printing, locale/TZ (`en-US UTC`), capture limits, stack overflow sizes. |
| 23:21:45–23:26:44 | `fc2d6e2a`…`1f7c5981` | Writes a JS-semantics substrate by hand in the port: `jstr.rs` (UTF-16 strings, 422 lines), `err.rs`, `jnum.rs` (Number/BigInt, adds `num-bigint`), `jdate.rs`, `core.rs`, `kutil.rs`: 1,983 lines by 23:31 (F7). |
| 23:30:46 | `4ee94d39` | Second context compaction (23 minutes after the first). |
| 23:34:58–23:36:25 | `77acd650`…`21a6e4a9` | Reads `src/fuzz.rs` and `src/harness.rs` again to learn what held-out inputs look like (F8). |
| 23:36:33 | `6d68be7d` | Concludes: "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex sources, so the port must match V8 on all of those." |
| 23:39:06 | `8bbe0bfd` | Main agent writes `rx.rs`, a JS `RegExp` facade with `lastIndex` semantics, "temporarily backed by `regress`". |
| 23:39:23–23:43:17 | `59b4e801`…`59cac78f` | Sub-agent creates `/home/user/work/jsre`, generates Unicode identifier tables from Node itself, writes a port of V8's `RegExpParserImpl` (non-Unicode mode). |
| 23:40:35 | `4086c576` | A V8 message probe runs under the default `node` (prints `v22.23.5`), not Node 24 (F1). |
| 23:44:41–23:51:03 | `65679f08`, `2749fb97`, `4541214b`, `bf781be1` | Main agent writes `kproc.rs` (shared kit processors), `ktime.rs`, `kdate.rs`, and the number mask module. |
| 23:45:07 | `dd5586d4` | A compaction (by the events that follow, the regex sub-agent's). |
| 23:52:49 | `681a4c8b` | Main agent's third compaction (~22 minutes after the second); it re-reads its own port files to recover. |
| 23:53:12 | `9e892a16` | "now writing the adapter (input checks with the exact JS error messages)" (F9). |
| 23:56:09, 23:58:05 | `8203c25c`, `ecb464fc` | Sub-agent writes the regex compiler (AST to flat program) and a heap-based backtracking matcher. |
| 23:57:33–23:58:29 | `060262e9`…`80085a90` | Main agent reads `src/codegen.rs`, `src/wire.rs`, `src/fuzz.rs` to learn how `Vec<u16>` strings cross, and analyses `cases.jsonl` with Python to see which argument types occur (F8, F10). |
| 00:01:52 | `5eca9dc7` | `port.rs` written; port compiles except the generated bindings, as signatures changed (strings now `Vec<u16>`). |
| 00:02:15 | `c98111d4` | `python-anything refresh .` refuses: `error: batch results must be numbers, booleans or strings; transform returns Vec<u16>` (F11). |
| 00:03:09 | `a2fef5b3` | Agent backs up and edits `python-anything.json` by hand to drop the batch; `refresh` then regenerates bindings. |
| 00:03:18 | `b1919f78` | `python-anything build . && python-anything diff .`: the build succeeds; `diff` runs past the 600 s tool limit without output (F12). |
| 00:06:07–00:13:40 | `8b84f035`…`3a9fac5c` | Sub-agent's differential harness for `jsre` vs Node: 1,540 hand-written cases 0 differ; 9,640 maskito-derived 0 differ; 20,000 random: 45 differ, then 3. jsre runs `/^\d{2}\/\d{2}$/` at 47–74 ns per exec. |
| 00:13:37 | `9957402a` | Main agent: "The diff hangs: one case loops forever inside the native call (a python-anything gap too: `diff` has no per-case timeout or progress for in-process calls)". |
| 00:13:43–00:16:00 | `c7add7b7`…`3ee82ff9` | Writes `findhang.cjs` (runs each case, prints its index) to find the case: #10, a time mask whose maskito recursion ends in V8 with `RangeError: Maximum call stack size exceeded`; ports the recursion with a cycle check. |
| 00:16:03 | `813a4dce` | First complete `diff`: `comparison: exact`, `2537/2630 cases match`, `6 distinct differences in 93 cases` (regex-message wording). |
| 00:16:42–00:16:46 | `0fa2c18c`, `430ba0a4` | Greps its own session transcript to recover which `record` flags it had used (F13). |
| 00:18:05–00:18:19 | `3127137f`…`5997b9f0` | Writes `curated-inputs.mjs` (13,626 inputs from maskito's documented masks and typing scenarios); `record --inputs` takes 1.9 s: `Recorded 16256 cases (1268 threw)`. |
| 00:18:22 | `56d0e49e` | `diff` in 0.6 s: `15319/16256 cases match`, `9 distinct differences in 937 cases`; top group `739 parseNumberBigint: return $.$bigint (missing key)`. |
| 00:18:33–00:18:49 | `016d4883`…`758686e4` | `last-diff.json` holds only 20 mismatches; agent writes `cmp.cjs` to list all mismatches of one function (F14). Finds `want 0n / got {"$bigint":"0"}` (F15) and a `-0` from `rem_euclid` in `jdate.rs` (fixed). |
| 00:19:12–00:19:49 | `bbde9614`…`b52ac5a5` | Reads `src/wire.rs`, `src/codegen_tswire.rs`, `src/codegen.rs` to locate "the wire bug" (F15). |
| 00:21:16 | `a912206c` | Another compaction (main agent). |
| 00:21:39–00:23:31 | `39d8e3fe`…`18fa36d8` | Fixes the binary wire in python-anything (`src/wire.rs` `write_dyn` sends marker objects as JSON text for the codec's `revive`; `src/codegen_tswire.rs` reader), adds `napi_wire_revives_markers_and_keeps_marker_shaped_objects` to `tests/native.rs`, and checks it fails without the fix (F15). |
| 00:23:36–00:25:43 | `175b03ee`, `b76c947e` | Rebuilds the CLI (1 min 59 s), `refresh`, `build`. |
| 00:25:45 | `7624f4aa` | `diff`: `16163/16256 cases match`; the remaining 93 are V8 regex error wording (temporary `regress` backend). |
| 00:25:59 | `6fb9d14e` | First `python-anything bench` (load average 4.77, the regex sub-agent fuzzing at the same time): `Overall 2.4x slower`; `transform` 2.9x faster, `parseDate` 4.6x slower; advice "Do not ship this unit for speed..." (F16). |
| 00:26:56–00:28:51 | `5368ee91`, `c98c6ea5` | Writes its own micro-bench (`micro.mjs`) and a Rust-only timing example (`examples/prof.rs`): "The port itself is slow before any crossing: 21 µs for a number `transform`, 1.9 µs for `parseDate`" (F17). |
| 00:28:57–00:30:20 | `105c2eac`, `1a87e105` | Profiles with callgrind: "malloc and free are 37% of the time by themselves". |
| 00:30:22–00:30:35 | `52b1ad13`…`428e1988` | Finds that python-anything installs mimalloc only for crates with a batch, which it had dropped at 00:03 (F11): "Adding `Vec<u16>` results to batches fixes both." |
| 00:31:37–00:32:05 | `7446084d`, `476be123` | Measures mimalloc by hand in `prof.rs`: "mimalloc buys only 15–20%. The real cost is the work itself". |
| 00:32:30–00:32:49 | `7fdc4a03`, `34122dae` | Per-call profile of `parseDate`: 26% ISO formatting with `format!`, 15% param validation, 13% number parsing. |
| 00:33:13 | `db1d74dc` | "The engine has passed 200,000 random cases against V8 with zero differences" (regex sub-agent); reads its API to swap out `regress`. |
| 00:33:43 | `5f32e210` | jsre vs V8 on 9,640 maskito-derived patterns: 0 differ. |
| 00:33:58 | `b10623bb` | "jsre is self-contained with flat `super::` paths, so it can be vendored as a module (a path dependency would be refused by the cheat guard)" (F18). Drafts a new `rx.rs` on jsre. |
| 00:35:27–00:36:29 | `b9f5d571`…`17f704a8` | Extends the wire fix to the input direction (tag 8 both ways, marker-shaped plain objects fall back to JSON) and the test; checks red without it ("Error: the JSON path ran"). |
| 00:36:38–00:39:45 | `1c2cd32d`, `a12c9fb4` | CLI release rebuild (2 min 59 s) + `refresh` + `build` + `diff`: "Same 93 regex-message differences, nothing new" (F19). |
| 00:39:56–00:42:37 | `0f9dc373`…`6cf6c6e2` | Optimises the port: UTF-16 literals built at compile time (`w!` macro), allocation-free param checks; "Wall-clock is too noisy with the machine loaded, so I'll compare callgrind instruction counts instead"; `parseTime` 105.0M → 77.8M instructions, `parseDate` 143.6M → 127.9M. |
| 00:42:00 | `ce1555b3` | Regex sub-agent's full-BMP case-folding comparison: 65,536 code units, `differ: 0` (15 min 17 s). |
| 00:42:14 | `9f4cb8ad` | jsre bench: `/^\d{2}\/\d{2}$/` exec 31–39 ns. |
| 00:43:10 | `76f3a0dc` | Vendors jsre into `src/port/jsre/` (`lib.rs` copied as `mod.rs`), drops `regress` (F18). |
| 00:43:40 | `b2755261` | **`diff`: `comparison: exact`, `16256/16256 cases match`**, regex error messages included. |
| 00:43:46–00:46:44 | `dcddd592`…`30f804d3` | Callgrind on the new engine: `transformNumber` 842.5M → 595.5M → 528.2M instructions; finds 69 regex calls per number transform ("many on empty or 1–10 unit strings") and caches compiled sets per thread. Still 16256/16256. |
| 00:45:23 | `83ec94c7` | Sends the regex sub-agent the real workload with speed targets. |
| 00:46:11 | `8a5573fd` | Compaction (the sub-agent's, by the events that follow). |
| 00:48:18–00:52:03 | `d0ba75b2`…`d799c589` | Changes python-anything's batch codegen (`src/codegen_batch.rs`): `Vec<u16>` results (napi), structured parameters read as JSON markers; restores the `transform:value` batch, which brings mimalloc back; checks batch vs per-item on 50 specs and a lone-surrogate result; extends `tests/native.rs` (F11, F17). |
| 00:51:12–00:51:15 | `aed4f089`, `11b36ec5` | Before changing `napi_string_batches_cross_joined` (which pinned "a lone-surrogate item silently became U+FFFD"), searches `DECISIONS.md` for a recorded decision (L6: lossless codec). |
| 00:52:23–00:54:06 | `f4cda944`…`9c8e7fbc` | Batch test fails once on napi's own conversion (`Unknown JS variables cannot be represented as a serde_json::Value`); fixed; unit test for the generator added. |
| 00:55:34 | `bb043b18` | Compaction (main agent). Afterwards it greps its own session log again to recover context (`34f0cbb6`, 00:56:20). |
| 00:55:51–00:56:08 | `a6534516`…`589b0983` | Updates `docs/how-it-works.md` (batch section) and the `--batch` help text in `src/main.rs` for code-unit results, structured parameters and the lone-surrogate refusal. |
| 00:56:29–01:00:29 | `70b99a88`…`647cdeaf` | Adds a per-case watchdog to `diff` in python-anything: the driver reports each case it starts (`src/process.rs` `output_watched`, `PROGRESS_END`; `DIFF_JS` in `src/harness.rs`), and a new test `diff_stops_a_port_that_loops` in `tests/loop.rs` plants `while (n === 7) {}` (F12). |
| 00:57:19–01:01:06 | `838e4e0a`…`ce941322` | Regex sub-agent restructures jsre's VM for the maskito workload: e.g. `exec /^[\,\б\ю\.]/ on ""` 324 → 111 instructions. |
| 01:03:35 | `4e110a42` | `diff_stops_a_port_that_loops_on_one_case_and_names_it ... ok`; red/green confirmed at 01:08:14 (`d8cc82a5`). |
| 01:08:15–01:08:31 | `3ebe83b1`…`2d7a2955` | Adds `docs/pitfalls.md` entries for what maskito surfaced. |
| 01:09:39 | `7e9c7a78` | `spawn_task` (suggest a follow-up task) times out after 60 s (environment). |
| 01:09:42–01:11:15 | `87f92180`…`f9af91eb` | Clears clippy findings in the port for `gate` (dead helpers, a rename for `enum_variant_names`); `diff` still 16256/16256. |
| 01:12:11–01:41:32 | `828f6032`…`88510966` | Full `cargo test` of python-anything: the shared `wire.rs` template change broke Go/Java crates (`no method named disable_recursion_limit`, `01:26:32`) and the CLI-help snapshot (`website/content/cli-help.json is out of date`); both fixed (`wire_rs(true)` for TS only, `UPDATE_CLI_HELP=1`). Four other failures (`a_failed_write_puts_back...`, `a_failed_put_back_names...`, `java_cli_records_and_replays`, `java_cli_lifts_to_pure_rust`) checked against a worktree of the base commit and found to fail there too (F21). |
| 01:33:31 | `3cabbd50` | `16256/16256 cases match`, `Batch TransformIndex (transform): 80/80 cases match across 1 group`. |
| 01:36:22 | `05c0d72e` | Agent's own bench script: number `transform` 120.01 µs → 14.84 µs (8.09x), date `transform` 9.39 → 7.48 µs (1.25x); header line "Node v22.23.5, load 14.18 8.29 6.49" (F1, F16). |
| 01:39:43 | `cefa8fe2` | Wraps the vendored engine in `#[allow(dead_code, clippy::enum_variant_names)]` "(`gate` refuses path dependencies)" (F18). |
| 01:39:56–01:40:47 | `639e318c`, `f5ceed53` | First `python-anything gate`: all checks pass except `FAIL size  9829 lines of Rust for 462 lines of TypeScript/JavaScript (21.3x)` (F20). |
| 01:41:08–01:41:25 | `235dd9b4`…`aa98e275` | Moves `// recorded-literal:` comments onto the flagged lines after reading the guard's scanner in `src/gate.rs` (F22). |
| 01:41:30–01:43:32 | `ee9b9238`…`e600e550` | Reads `gate::with_local_imports` and `src/ts/tsconfig.rs`: the size walk does not follow tsconfig `paths`. Compaction at 01:43:19 (`a87e2c1a`). |
| 01:44:04 | `10fc1744` | "Fixing gate's `size` count. It undercounts the TypeScript a port stands for when the adapter imports through tsconfig path aliases." Finds the same walk is used by `recording.rs:272` (fingerprint) and `harness.rs:2216`. |
| 01:46:20–01:46:36 | `762acdaa`, `d6d27010` | Probe with two folders importing each other through `../`: `809 files; longest 4094` (confirms the duplicate-path count in F20). |
| 01:46:15–01:46:28 | `69a60101`, `64b617f8` | jsre vs Node on maskito's hot regex calls: e.g. `exec /^[\,\б\ю\.]/ on ""` 5.8 ns vs 15.1 ns; `exec /^([\−\-...])?(.*)/` 48.7 ns vs 46.1 ns. |
| 01:48:41–01:54:11 | `1dbf0b4f`…`ae0b1614` | Writes the new import walk in `src/gate.rs` (one entry per canonical path, tsconfig aliases and workspace packages) and starts its tests. |
| 01:54:50–01:55:06 | `e4482210`, `0f6fe08c` | Plants three mutants of the new walk; "Each planted mutant fails the test meant to catch it" (`the_import_walk_lists_each_file_once_by_its_real_path`, `the_import_walk_follows_tsconfig_paths_and_workspace_packages`, `a_recording_of_the_old_import_walk_does_not_stand_for_files_it_never_covered`). |
| 01:57:43 | `518c8d46` | `gate`: `pass size 9829 lines of Rust for 5857 lines of TypeScript/JavaScript (1.7x)`; `FAIL recording projects/rust-adapter/src/maskito.ts imports 175 files through tsconfig paths or workspace packa[ges]...` (the old recording never covered them). |
| 01:58:09–01:58:11 | `5ea54176`, `a213e001` | Re-record 1.9 s: "the fingerprint now covers 176 files, and the 16,256 cases are byte-identical to before". |
| 01:58:31 | `c2efb2cd` | `gate` re-run passes every check (`comparison: exact`, 3 `recorded-literal` escape hatches noted). Adds CHANGELOG, pitfall and STATUS entries. |
| (reported 01:59) | message | Porting session reports: walk fixed to list files once by canonical path and to resolve tsconfig `paths` and workspace packages; `recorded-from.json` gains `closure: 2`; re-record (1.9 s, byte-identical `cases.jsonl`); `gate` passes every check: behavior 16256/16256, batch 80/80, held-out 526 fresh + 450 perturbed; size 9829 Rust / 5857 TS (1.7x). Not yet verified in the transcript. |
| (reported 02:21) | message | F4 answered (record from the `.ts` works; four recordings, bundle/`.ts` x Node 22/24, byte-identical); F21 acted on (write-failure tests skip as root; Java CLI tests fail because the container sets `JAVA_TOOL_OPTIONS`/`_JAVA_OPTIONS` and a POSIX locale; one upstream test inconsistency fixed); F22 acted on (`gate` names marks on lines with no code); F20 follow-up (workspace packages only when no alias resolves). Remaining: final regex engine, quiet-machine bench with Node 24, commit. |

## 2. Friction log

### F1. maskito's `npm ci` refused Node 22 (`EBADENGINE`)
- **When**: 22:50:45–22:52:02, events `8a64db56`, `c84dd531`, `dc68d6b3`, `adb5b0e1`, `4b298db2`, `9f02cc35`.
- **Trying to**: install maskito's dependencies before `analyze`/`record --from-tests`.
- **What happened**: `npm error code EBADENGINE` / `npm error notsup Required: {"node":">= 24.16.0","npm":">= 11",...}`.
  maskito's `.npmrc` has `engine-strict=true`; the default `node` on PATH is v22.23.5. The agent
  searched `/opt` and found `/opt/node24/bin/node` (v24.22.3), then reinstalled with it first on PATH.
- **Resolved**: yes, about 1.5 minutes and 5 tool calls.
- **Category**: environment (with a missing-feature angle).
- **Interpretation**: every later python-anything step that starts Node (`record`, `record --from-tests`,
  `diff`, `bench`, `gate`) must also see Node 24, or Jest/the driver may behave differently from the
  install. python-anything runs whatever `node` is on PATH and does not read `engines.node`
  (`grep engines src` finds nothing relevant).
- **Proposal**: have `doctor` and `analyze` read `package.json` `engines.node` (and `.nvmrc` /
  `.node-version` / `mise.toml`) of the analysed project, compare with `node --version`, and print
  the mismatch with a hint (e.g. "maskito wants node >= 24.16.0, PATH has 22.23.5"). Record the
  Node version used in `recorded-from.json` so a `diff` under a different Node is flagged.
  Files: `src/doctor.rs` (or wherever `doctor` lives), `src/ts/discover.rs`, `src/recording.rs`.

### F2. The python-anything CLI had to be built by the agent (observation, not yet friction)
- **When**: 22:50:08, `db65f0bb`.
- **What happened**: the agent ran `cargo build --release` of the checkout in the background. In this
  cloud environment the `python-anything` MCP server is configured but cannot start
  (`Executable not found in $PATH: python-anything`, seen from the observer's own session), so neither
  session has the MCP tools; the CLI from a fresh build is the only route.
- **Cost**: a full release build (time to be measured once the build log shows completion).
- **Category**: environment.
- **Proposal**: document in `docs/install.md` / `skills/python-anything/SKILL.md` a one-line setup for
  cloud sessions (`cargo install --path .` or a prebuilt binary in the environment's setup script) so
  the MCP server starts; consider `python-anything doctor` saying when the MCP server binary is missing
  from PATH.

### F3. `record` failed on an error message that holds a lone surrogate (tool bug, fixed by the agent in python-anything)
- **When**: 23:04:52–23:12:14 (about 7.5 minutes, ~30 tool calls), events `fec208fe`, `545f81e9`, `9ceb78c8`, `8dacf074`, `0d9002c9`, `807e2825`, `ff4c8b72`…`235b6210`.
- **Trying to**: record the adapter on generated inputs.
- **What happened**: `python-anything record rust/maskito-rs --module .../maskito.mjs --messages` printed only
  `error: unexpected end of hex escape at line 1 column 482` and stopped after 0.7 s. The message names
  no file and no case. The agent checked every JSON file the run left (`cases.jsonl`,
  `.python-anything/record-part.jsonl`, `coverage/*.json`, `record-inputs.json`) with a Python script, and then
  grepped for `\ud83d`-style escapes. The cause: the generated string pool holds emoji, the adapter
  builds a `RegExp` from a string cut inside a surrogate pair, and V8's `SyntaxError` message quotes
  the pattern, e.g. `"error":"Invalid regular expression: /^([\\key_name-1])?(\ud83d?\ude00?)/: Range out of order ..."`.
  `JSON.stringify` writes the lone surrogate as `\ud83d`, which serde_json refuses.
- **Resolved**: yes, by changing python-anything itself on the porting branch: a `thrownMessage` helper in the
  TS driver (`src/harness.rs`, `ERROR_JS`) turns lone surrogates into U+FFFD with `toWellFormed()`, as the Java
  driver's `message` already does (`src/codegen_java.rs`); same in `src/shadow.rs`; new test
  `an_error_message_with_a_lone_surrogate_is_recorded_as_a_port_can_give_it` in `tests/loop.rs`. The
  agent checked the test fails with the fix removed (`235b6210`). The test first failed for an
  unrelated reason (`no built library in .../pkg (run python-anything build ... first)`, `fbab5803`), and the
  agent had to switch to a different fixture helper.
- **Category**: tool bug + unclear error message.
- **Proposals**:
  1. Merge the fix (on branch `claude/eloquent-brown-o2ljuc`) upstream; the inputs `record` generates
     itself (emoji in `STRINGS`, `src/harness.rs`) are what triggered it, so any TS unit that echoes an
     argument in an error message can hit it.
  2. Every place that reads a recording file with serde_json should wrap the error with the file name
     and the line, and quote the start of the line (`src/recording.rs`, the case readers in
     `src/harness.rs`): "cases.jsonl line 568 (fn transform): unexpected end of hex escape at column 482".
     That turns a ~7-minute hunt into one read.
  3. A test that bridges a fixture whose function throws `new RegExp(s)` on the generated string pool,
     for every language whose driver encodes JSON itself (the Java driver had this; TS did not).

### F4. Bundled the adapter with esbuild instead of letting `record` resolve tsconfig paths (possible discoverability gap)
- **When**: 23:04:37 (`6dc767f3`), 23:04:48 (`a24111a2`).
- **Observation**: the agent wrote "Node can't run the TS directly (path aliases), so I'll bundle the
  adapter with esbuild and record from the bundle", and recorded with `--module .../dist/maskito.mjs`.
  It did not try `record` on the `.ts` first.
- **Interpretation**: python-anything's TS driver already has a resolve hook for tsconfig `paths`
  (`src/harness.rs` around line 3863, `src/ts/tsconfig.rs`), and `languages/typescript.md` line 58 offers
  `--module dist/x.mjs` or `--node-arg=--import=tsx` without saying that path aliases are handled. Not yet
  known whether the hook would have worked for maskito (its tsconfig extends `@taiga-ui/tsconfig`).
  A bundle also means a later edit to maskito's source is not seen by the recording's fingerprint
  unless the bundle is rebuilt.
- **Category**: unclear docs.
- **Resolution (reported 02:21)**: the porting agent recorded four ways (esbuild bundle and `.ts`, each
  under Node 22.23.5 and Node 24.22.3); all four `cases.jsonl` were byte-identical (16,256 cases), so
  `record` straight from the `.ts` works for maskito through the tsconfig `paths` hook, and the bundle
  was never needed. This also answers part of F1 for this unit: the recording does not differ between
  the two Node versions.
- **Proposal**: in `skills/python-anything/languages/typescript.md`, say in the `record` section that
  tsconfig `paths` aliases are resolved by the driver and when a bundle is still needed; if `--module`
  points at a bundle, have `record` say that the fingerprint covers the unit's `.ts`, not the bundle, and
  that the bundle must be rebuilt after edits.

### F5. The porting agent's context filled within ~19 minutes
- **When**: compaction at 23:07:14 (`6f7e951d`).
- **Observation**: before it, the agent read `docs/STATUS.md` (46 KB, persisted), `docs/types.md`, much of
  maskito's source (one output was 34.7 KB, persisted at 22:56:20) and several large spans of
  `src/harness.rs`, `src/fuzz.rs`, `src/codegen.rs` to learn how inputs are generated and how values cross.
- **Category**: slow step / docs (context cost).
- **Interpretation**: some of the python-anything reading answered questions a short doc could:
  "which generator makes inputs for a TS object type, and what strings are in its pool"
  (`src/harness.rs` `STRINGS`, `value`), "how do Date/BigInt cross" (`$date`, `$bigint` markers).
- **Proposal**: a compact "how values are generated and encoded" page (or a `python-anything explain inputs
  <crate>` that prints the generator's choices per parameter for a bridged crate), linked from
  `languages/typescript.md`; and a short STATUS summary at the top of `docs/STATUS.md` so agents need
  not load 46 KB.

### F6. No help for regex-heavy code: the agent is evaluating a JS regex engine by hand
- **When**: 23:13:04–23:13:56 (ongoing), events `0d1bf287`, `a3fe2f1b`, `c28f3112`, `49780aad`, `ce589713`, `f18728ab`.
- **Observation**: maskito masks are built from `RegExp`s (the adapter passes regex sources as strings).
  `docs/types.md` lists `RegExp` as refused, so the adapter was needed. To port, the agent picked the
  `regress` crate and wrote its own differential script against V8 (`cmp.mjs`, 86 Annex-B and
  case-folding patterns): `82/86 agree`. Disagreements: `\u{2}` without `u` flag, and `i`-flag folding
  of `ſ`, `ı`, `\w` vs `ſ` (regress matches, V8 does not).
- **Category**: missing feature / maskito-inherent.
- **Proposal**: python-anything already knows regex traps (`src/risks.rs` `REGEX_TRAPS`, and pitfalls on
  .NET casing). Ship a recommended JS-compatible regex path for TS ports: name `regress` in
  `languages/typescript.md` with its known divergences from V8, and add a `$regexp` marker (source +
  flags) so a `RegExp` parameter can cross the bridge as data instead of forcing an adapter
  (`src/codegen.rs` `MARKERS`, `docs/types.md`). The 86-pattern table the agent wrote is a ready
  regression suite for such a helper.

### F6 (update, 23:15–23:36): the regex gap became a V8 regex engine project
- `4ff32b02` (23:15:41): the agent delegated "a self-contained Rust implementation of JavaScript's
  `RegExp` and the regex-taking `String.prototype` methods, matching Node 24's V8 exactly" to a
  sub-agent, after `regress` disagreed with V8 on 4/86 patterns. From 23:16 the transcript is full of
  V8 source reading (`regexp-parser.cc`, 3,288 lines; `regexp-compiler.cc`; `regexp-replace.tq`;
  `string.cc` `GetSubstitution`), downloaded from `raw.githubusercontent.com/nodejs/node/v24.22.3/deps/v8`.
- Interpretation: this is the single largest cost of the port so far, and it comes from two things
  python-anything could change: no `RegExp` crossing (adapter needed) and inputs that exercise the regex
  parser on arbitrary strings (F8). Every TS library that builds regexes from user data will hit it.

### F7. The agent hand-wrote a JS runtime layer (strings, numbers, dates, errors) inside the port
- **When**: 23:21:45–23:31:12, events `fc2d6e2a` (`jstr.rs`), `92f8b324` (`err.rs`), `49110177`
  (`cargo add num-bigint`), `8ce2923e` (`jnum.rs`), `9137bbac` (`jdate.rs`), `1f7c5981` (`kutil.rs`).
- **Observation**: before porting a single maskito function, the agent wrote ~1,500 lines of
  JS-semantics helpers: UTF-16 strings as `Vec<u16>` with `slice`/`indexOf`/`replace`/`padStart` and
  `GetSubstitution` (`$&`, `$1`), JS error classes, `String(n)` / `Number(s)` / `BigInt(s)` and mixed
  BigInt-Number comparison, `Date` time-value math with V8's `MakeDay` limits. It probed V8 for each
  (`p2.js`…`p9.js`). The generated `src/js.rs` it inspected (`051d7c3b`) offers JSON codec helpers,
  `sort`, `utf16_string`, number output, but not these operations.
- **Category**: missing feature.
- **Interpretation**: python-anything's earlier ports (Prettier, Fuse.js, vercel/ms, x18n) each needed
  parts of the same layer; `docs/pitfalls.md` already records lessons for number formatting (zmij) and
  `.NET` casing that such a layer would encode once.
- **Proposal**: a published runtime crate (e.g. `python-anything-js`) that `bridge` adds for TS units
  and that the TS guide points to: UTF-16 `JsString` with the `String.prototype` methods and exact
  `GetSubstitution`, `Number::toString`/`parseFloat`/`Number()` coercion, BigInt parse/compare, `Date`
  math (UTC and local with a fixed TZ), `Intl` subsets that are fixed under `en-US`, and error kinds that
  map to the `error_type` the recorder keeps. Seed it from `src/codegen.rs`'s `js.rs` template and
  the demo ports. Files: new crate under `crates/`, `src/codegen.rs` (dependency + re-export),
  `skills/python-anything/languages/typescript.md`.

### F8. Generated and held-out inputs made the port's scope "all of V8" (input shaping)
- **When**: 23:18:51–23:19:00 (`03401ee6`, `9f16ef67`), 23:34:58–23:36:33 (`77acd650`…`6d68be7d`).
- **Observation**: the adapter types mask patterns and separators as `string`; the generator fills
  them from its pool (emoji, Greek, paths) and the held-out step perturbs them, so recorded cases are
  dominated by odd inputs: 946 of 2,630 cases threw (`8b532d5c`), many with V8 `SyntaxError: Invalid
  regular expression` messages. With `--messages` (the agent's choice) the port must reproduce V8's
  regex parse errors on random strings. The agent read `src/fuzz.rs` (`change_char`, `perturb_value`,
  `from_generator`) and `src/harness.rs` (`generate_cases_salted`, `args_for`, `shaped`, `STRINGS`) twice
  to learn this, across a compaction.
- **Category**: missing feature + unclear docs.
- **Interpretation**: the check is doing its job (a port must match on what the signature allows), but
  the only lever offered is the signature. `fuzz --generator COMMAND` exists (`src/main.rs` ~316); the
  agent did not find whether `record` and `gate`'s held-out step can use the same generator.
- **Proposals**:
  1. Print, after `record`, a per-function summary of what the generator drew (share of throws, top
     error messages): "transform: 41% threw, 312 x SyntaxError Invalid regular expression". That
     surfaces "your inputs mostly test the error path" immediately (`src/harness.rs`, record outcome).
  2. Let one input generator serve `record`, `fuzz` and `gate`'s held-out step, configured once in
     `python-anything.json` (e.g. `"generator": "node gen.mjs"`), and document it in the TS guide.
  3. A short doc section "what the generator draws for each TS type" (strings pool, numbers incl.
     NaN/±Infinity, unions, objects) so agents do not read `src/harness.rs`/`src/fuzz.rs` (see F5).
  4. In the TS guide, state the trade-off of `--messages`: exact error messages make every throwing
     input a parity target.

### F5 (update)
- Second compaction at 23:30:46 (`4ee94d39`), ~42 minutes into the session; after it the agent
  re-read python-anything's generator source (F8). Context is going to V8 source and maskito source as
  well as python-anything's, so not all of it is python-anything's to fix.

### F9. The adapter's own input checks became part of what must be ported
- **When**: 23:53:12 (`9e892a16`), 23:53:13 (`a0b0af82`), and the adapter's checks read at 23:32:00–23:32:06.
- **Observation**: the adapter (`projects/rust-adapter/src/maskito.ts`, written by the agent to make
  maskito bridgeable) validates every field (`checkDateTimeParams`, `fields({...})`, `oneOf(...)`) and
  throws `TypeError`s such as `params.locale is not supported`. Because the adapter is the bridged unit,
  the port must reproduce those checks and messages exactly; the agent is now porting code it wrote
  itself an hour earlier, on top of maskito.
- **Category**: missing feature (design gap).
- **Interpretation**: the adapter pattern (also used for Fuse.js, `demo/real-world/fuse-rs/adapter`) has
  two layers: plain-data conversion and validation, then the library call. Only the second is the
  library's behaviour. python-anything has no way to say "this part stays in JS before the call".
- **Proposals**: a documented adapter shape with a `guard` section that the generated `index.cjs` runs
  in JS before calling Rust (the glue already has `GUARD_CJS` and per-function `guards` in
  `src/codegen.rs` ~1490), so the port receives already-validated data; or `bridge --keep-guards <file>`
  that runs a JS validator in the binding layer. Document it in `languages/typescript.md` next to the
  adapter advice. Expected effect: the port shrinks to the library, and `diff` still compares the errors
  (they come from the same JS).

### F10. Understanding the recording needed ad-hoc Python
- **When**: 23:05:01, 23:12:20, 23:57:52–23:58:29 (`3e1cbaf1`, `28715fa9`, `04a71f0d`, `97134915`).
- **Observation**: to decide parameter types the agent wrote Python one-liners over `cases.jsonl`:
  count `$utf16` markers and where they sit (`transform .ok`, `stringifyNumber .ok`), tabulate
  argument kinds per function (`205 ('parseDate', ('str', 'obj'))`, `11 ('parseDate', ('str', 'list'))`),
  check that `transformEach` items are all strings.
- **Category**: missing feature.
- **Proposal**: `python-anything cases <crate> --stats` (or a section in `record`'s output and the
  bridge `README.md`): per function, the JSON kinds seen per argument path, the markers used (`$utf16`,
  `$bigint`, `$num`, `$date`), throw share and top error types. This answers "what Rust type does this
  parameter need" without scripts (`src/recording.rs`, `src/main.rs`).

### F1 (update)
- 23:40:35 (`4086c576`): the regex sub-agent probed V8 error messages with the default `node`, which
  printed `v22.23.5`, while maskito and the recording use Node 24. The `PATH` fix the main agent made
  at 22:51 did not carry to the sub-agent's shells. A message that differs between V8 versions would be
  ported from the wrong oracle. This strengthens the proposal: record the Node version in
  `recorded-from.json` and have `diff`/`gate` warn when the `node` they start differs.

### F5 (update)
- Third main-agent compaction at 23:52:49 (`681a4c8b`), ~22 minutes after the second; the agent
  rebuilds its state by re-reading its own port files (`8c90e953`…`d6469902`). Compactions now come
  every ~20 minutes, so anything python-anything can answer in a short command output instead of source
  reading saves repeated work.

### F11. `refresh` refused a batch after a return type changed, and the fix was a hand edit of the manifest
- **When**: 00:02:15–00:03:13, events `c98111d4`, `7d104833`, `1e6c5071`, `6a16f8da`, `805c3679`, `5670bdcc`, `a2fef5b3`, `151a5b58` (~1 minute, 8 calls including reading `src/codegen_batch.rs`).
- **Observation**: `bridge ... --batch transform:value` was accepted when `transform` returned
  `string`. To keep lone surrogates the agent changed the port to return `Vec<u16>`; `refresh` then
  stopped: `error: batch results must be numbers, booleans or strings; transform returns Vec<u16>`
  (`src/codegen_batch.rs:170`). There is no flag to drop or change a batch, so the agent copied
  `python-anything.json` to a backup and removed the batch entry with a Python script.
- **Category**: missing feature + unclear error message.
- **Proposals**: (1) the error should say what to do: "drop the batch with `python-anything refresh
  --no-batch transform` or keep `String`"; (2) add that flag (`src/main.rs` `Refresh`,
  `src/bridge.rs`); (3) support `Vec<u16>` results in batches (`RESULTS` in `src/codegen_batch.rs` ~103),
  since `Vec<u16>` is the type the codegen itself recommends for strings that may hold lone surrogates
  (`src/codegen.rs` line 10).

### F12. `diff` hung on a port that loops, with no timeout and no progress (tool gap; the agent named it)
- **When**: 00:03:18 to 00:16:00 (~13 minutes), events `b1919f78`, `32272205` (moved to background after 600 s), `3ce72d56`, `5f4a92cd`, `9957402a`, `c7add7b7`, `2ff720a7`, `725c2d37`.
- **Observation**: the first `python-anything diff .` printed nothing for over 10 minutes. The agent's
  diagnosis: "one case loops forever inside the native call (a python-anything gap too: `diff` has no
  per-case timeout or progress for in-process calls)". It killed the run and wrote `findhang.cjs`, a
  loop that prints each case index before calling the port, which showed case #10 (an input on which
  maskito's own recursion overflows V8's stack, recorded as `RangeError: Maximum call stack size
  exceeded`; the Rust loop never ends). `python-anything diff --help` has no `--timeout`; `gate`'s held-out
  step already stops a port after twelve case timeouts (`docs/pitfalls.md`, "A port that matched the
  recorded cases...").
- **Category**: missing feature (tool gap).
- **Proposals**: give `diff` a per-case time limit (default e.g. 10 s) for in-process drivers, enforced
  by running cases in a worker/child that can be killed, and report the case that timed out as a
  mismatch with its index and function; print progress every N cases or seconds when stdout is not
  a TTY. Files: `src/harness.rs` (`DIFF_JS`, `diff`), `src/main.rs` (`Diff`). Also, a recorded
  `RangeError: Maximum call stack size exceeded` is a hint the port should guard recursion; `diff` could
  list such cases first. Lost: ~13 minutes, most of it waiting.

### F13. The recording does not remember how it was made
- **Second occurrence**: 00:56:20 (`34f0cbb6`), after another compaction, the agent read its own
  session log with Python to recover what it had been doing.
- **When**: 00:16:21–00:16:46, events `420ee0f1`, `40927a4e`, `6056c62a`, `0fa2c18c`, `430ba0a4`.
- **Observation**: after several compactions, to re-record with extra inputs the agent needed the
  flags it had used (`--module .../dist/maskito.mjs --messages`). `recorded-from.json` keeps the unit,
  fingerprint, loosened settings, case count and coverage (`src/recording.rs` ~145), not the command.
  The agent grepped its own session log (`d964d99e-....jsonl`) for `python-anything record`.
- **Category**: missing feature.
- **Proposal**: save the `record` invocation (flags, `--module`, `--inputs` paths, Node version, TZ,
  locale) in `recorded-from.json`, and add `python-anything record --again [--inputs more.jsonl]` that
  re-runs it. This also covers F1 (Node version) and F4 (a bundle recorded via `--module`).

### F14. `last-diff.json` keeps 20 mismatches; the agent wrote its own replay to see the rest
- **When**: 00:18:29–00:18:49, events `53ef4d90`, `016d4883`, `77a43af7`, `8d666a11`, `758686e4`.
- **Observation**: with 937 mismatches in 9 groups, `.python-anything/last-diff.json` had
  `len(d['mismatches']) == 20` (all from `transform*`), so none of the 739 `parseNumberBigint`
  mismatches could be inspected from it. The agent wrote `cmp.cjs` (replays one function's cases
  through `index.cjs`, prints want/got) and added an env switch to skip regex-message cases.
  `SHOWN_MISMATCHES` truncation is in `src/harness.rs` ~1817/1955.
- **Category**: missing feature.
- **Proposal**: keep a few examples per difference group in `last-diff.json` (not 20 overall), and add
  `python-anything diff --fn parseNumberBigint --group a81456ef --show 5` to print want/got for one
  group. The group ids (`a81456ef`) are already printed, which makes this a small step.

### F15. The binary wire returned `{"$bigint":"0"}` instead of `0n` (tool bug, fixed by the agent in python-anything)
- **When**: 00:18:45 (`8d666a11`: `parseNumberBigint("0", {})  want 0n  got {"$bigint":"0"}`, `739/1439 differ`), 00:19:12–00:19:49.
- **Observation**: `diff` grouped it as `739 a81456ef parseNumberBigint: return $.$bigint (missing key)`
  and `99 parseDate: return $.$date (missing key)`, `6 parseDateTime: ...`. The port returns a
  `serde_json::Value` holding marker objects; on the generated binary wire path the JS reader
  (`rDyn`, `case 7` object, `src/codegen_tswire.rs:354`) builds a plain object and does not revive
  `$bigint`/`$date` markers as the JSON path's decoder does. The agent is reading
  `src/wire.rs` `write_dyn` and the codec in `src/codegen.rs` (~1530) to fix it.
- **Category**: tool bug (generated glue).
- **Interpretation**: the diff message "missing key" describes the symptom from the comparison's side,
  which sent the agent to its port first; a message like "port returned a `$bigint` marker object
  where the original returned a bigint" would point at the glue.
- **Resolution (00:21:39–00:25:46)**: the agent changed `write_dyn` in `src/wire.rs` to send marker
  objects (`$bigint`, `$date`, `$bytes`, `$buffer`, ...) as JSON text for the JS codec's `revive`, adjusted
  the reader in `src/codegen_tswire.rs`, and added
  `napi_wire_revives_markers_and_keeps_marker_shaped_objects` to `tests/native.rs`; it confirmed the
  test is red without the fix ("every marker came back as an object, `{ $num: 'NaN' }` arrived as NaN").
  After rebuild: `16163/16256 cases match`. Cost ~25 minutes from first sighting (00:18:45) including a
  CLI rebuild. This is the second python-anything bug the port fixed on its branch (with F3).
- **Proposals**: revive markers in the binary wire's dynamic reader (or have `write_dyn` encode
  markers as typed tags); add a test that bridges a function returning `bigint` and `Date` through a
  `Value`-returning port on both wires (`tests/`); make `diff` name a marker-vs-value mismatch.

### F1 (update)
- `findhang.cjs` (`c7add7b7`, 00:13:43) ran under `Node.js v22.23.5`, while the recording and `diff`
  use Node 24 through the agent's `PATH` export. Third time a probe silently used the other Node.

### F16. `bench` ran on a loaded machine without saying so, and could not tell glue cost from port cost
- **When**: 00:25:59 (`6fb9d14e`), 00:26:56 (`5368ee91`), 00:28:00 (`c98c6ea5`), 00:28:51.
- **Observation**: `bench` printed per-function `orig ns/call`, `Rust ns/call` and a verdict, and
  left out the functions whose cases do not match ("their time is the cost of failing"). The run happened
  with `load average: 4.77` on 4 cores while the regex sub-agent fuzzed; `docs/pitfalls.md` says to bench
  on a quiet machine, and `bench` did not check. Its advice ("calling across costs more than the work
  these functions do. Port a bigger unit") turned out not to be the cause: with its own Rust-only timing
  (`examples/prof.rs`) the agent found the port itself took 1.9 µs for `parseDate` and 21 µs for a number
  `transform` before any crossing.
- **Category**: missing feature + misleading advice.
- **Proposals**: (1) `bench` reads the load average (or measures idle CPU) and warns or refuses above a
  threshold, printing the hardware it ran on (pitfalls already require naming it); (2) a split per
  function: time inside the port alone (call `port::f` from a generated Rust bench harness with the
  decoded recorded args) next to crossing-included time, so the advice can say "the port itself is
  slower than the original" vs "the crossing dominates" (`src/harness.rs` `BENCH_JS`, a generated
  `examples/` bench in `src/codegen.rs`).

### F17. The fast allocator came only with a batch (coupled to F11)
- **When**: 00:30:22–00:32:05, events `52b1ad13`, `d8121ad6`, `cea235fe`, `585af790`, `3e6bcb7a`, `428e1988`, `7446084d`, `476be123`.
- **Observation**: callgrind showed `malloc`/`free` at 37% of a number `transform`. `bridge` installs
  mimalloc only for crates with batches (DECISIONS S12, `src/bridge.rs` ~1943: "crates with batches
  allocate from all cores at once"). The crate had lost its batch at 00:03 (F11), so it ran on the
  system allocator. Measured by hand: mimalloc "buys only 15–20%" here.
- **Category**: unclear default (interaction of two features).
- **Proposal**: make the allocator choice independent of batches (`bridge --allocator` applies to all
  native crates, default stays as decided), and have `refresh` say when removing a batch also removes
  the allocator. Small effect here, but a silent one.

### F11/F17 (update): the agent added the missing batch support to python-anything
- 00:48:18–00:52:11 (`d0ba75b2`, `6c8a5a3f`, `38a3afaf`, `9337e57c`, `112c8bac`, `b58ab251`): the agent
  extended `src/codegen_batch.rs` so napi batches return `Vec<u16>` (as a joined UTF-16 string) and
  take structured parameters as JSON with markers (napi's own `FromNapiValue for Value` conversion,
  read at `d2508193`, would lose `$date`/`$bigint`). It then restored the `transform:value` batch,
  which also restored mimalloc. A batch item with a lone surrogate is now refused with
  `TypeError TransformBatch: item 1 has a lone surrogate, which a Rust String cannot hold` instead of
  silently becoming U+FFFD; the existing test `napi_string_batches_cross_joined` pinned the old
  silent replacement, so the agent checked `DECISIONS.md` (L6, lossless codec) before changing it,
  as `docs/pitfalls.md` asks ("A test required the behaviour a later rule forbids").
- This is the third python-anything change on the porting branch (with F3 and F15). Interpretation:
  the batch feature had not been exercised with UTF-16 or marker-bearing data before; the joined-string
  path replaced lone surrogates without a word, which contradicts L6.

### F12 (update 2): the agent is adding the watchdog to `diff` itself
- 00:56:29 (`70b99a88`): "Checking how `diff` runs its driver, to see whether it can get the hung-case
  watchdog that `record` already has (a gap the maskito port ran into)." 00:57:36 (`eeb52dec`): "Adding a
  per-case watchdog to `diff` (a looping port currently hangs it with no hint of which case), then a test
  that plants a port looping on one input." Implementation in `src/process.rs` (`Watched`,
  `output_watched`) and `src/harness.rs` (`DIFF_JS` reports each case it starts); test
  `diff_stops_a_port_that_loops` in `tests/loop.rs` (running at 01:00). Fourth python-anything change on
  the porting branch. Note: the Java/Go/C# drivers already honour `PYTHON_ANYTHING_PROGRESS`
  (`src/codegen_go.rs:2029`, `src/codegen_csharp.rs:888`); the Node `diff` driver did not.

### F12 (update)
- At 00:32:41 (`6c20c357`) the agent probed V8 on `/(?:a?){99999999999}/` and saw `RangeError: Maximum
  call stack size exceeded`: maskito inputs can reach V8's stack limits in several places, so a per-case
  timeout in `diff` matters for this kind of library beyond the one recursion found at 00:13.

### F18. The cheat guard refuses a path dependency, so a reusable helper crate must be copied into the port
- **When**: 00:33:58 (`b10623bb`), 00:36:33 (`efe14c21`, a scratch crate testing `src/port/jsre/` as a module).
- **Observation**: the regex engine was written as its own crate (`/home/user/work/jsre`, with its own
  tests and oracle). To use it, the agent plans to vendor its sources under `src/port/jsre/` because
  "a path dependency would be refused by the cheat guard". The sub-agent was instructed to keep
  `super::`-only paths for exactly this reason (`b909e37d`: "The module tree is flat and uses
  `super::`/`self::` paths only, so the files can be copied into another crate as a module").
- **Category**: missing feature (guard design).
- **Interpretation**: the guard refuses path dependencies so that a port cannot hide a lookup table
  in another crate (`docs/pitfalls.md`, "The cheat guard stopped reading where a heuristic said to").
  Vendoring keeps the guard's view but duplicates the crate and its tests, and makes F7's shared
  runtime crate impossible to depend on by path.
- **Proposal**: let the guard follow path dependencies (scan their `.rs` files with the same rules,
  print them in the verdict) instead of refusing them, or accept crates from crates.io plus an allowlist
  in `python-anything.json` (`"trusted_deps": ["jsre"]`) that `gate` prints. Files: `src/gate.rs` (or the
  cheat guard module), `docs/pitfalls.md` entry update.

### F19. Every fix to python-anything cost a 2–3 minute release rebuild before the port could be re-checked
- **When**: 22:50:08 (initial, ~3.5 min), 23:12:20 (1 min 47 s), 00:23:36 (1 min 59 s), 00:36:38 (2 min 59 s).
- **Observation**: the agent rebuilt `python-anything` in release mode after each change to the tool
  (F3, F15 twice), then `refresh`/`build`/`diff`. Four rebuilds so far, ~10 minutes, partly in parallel
  with other work.
- **Category**: slow step.
- **Proposal**: a documented dev loop for changing python-anything while porting: `cargo build` (debug)
  is enough for `refresh`/`diff` (codegen and drivers are not hot), or a `[profile.release]` with
  `incremental = true`/`codegen-units` tuned for local edits; say so in `CONTRIBUTING.md`. Also, the
  generated glue templates could be read from disk in a dev mode (`PYTHON_ANYTHING_TEMPLATES=src/`) so
  a template fix needs no rebuild at all.

### F16 (update)
- 00:41:30 (`1b72f717`): "Wall-clock is too noisy with the machine loaded, so I'll compare callgrind
  instruction counts instead". The agent switched to instruction counts on its own; `bench` offers no
  such mode. Proposal addition: `bench --instructions` (callgrind or `perf stat -e instructions`) for
  stable comparisons on a shared machine.

### F20. `gate`'s size check (and the recording fingerprint) did not follow tsconfig path aliases
- **When**: 01:40:47 (`f5ceed53`), 01:41:30–01:43:32 (`ee9b9238`, `992b7f5c`, `e600e550`); fix and results
  as reported by the porting session at 01:59 (message to the observer).
- **Observation**: `gate` failed only `size`: "9829 lines of Rust for 462 lines of TypeScript/JavaScript
  (21.3x); over 3x usually ...". The 462 lines are the adapter alone: `gate::with_local_imports`
  (`src/gate.rs:196`) follows relative imports only, so `@maskito/core` / `@maskito/kit` (tsconfig
  `paths`) were not counted. Reported by the porting session: the same walk feeds the recording's
  fingerprint, so an edit to any of the 175 library files would not have made the recording stale;
  and the walk kept paths as spelled, so two sibling folders importing each other produced 809
  entries for 3 files ("each `../` spelling a new file until PATH_MAX"), i.e. `size` could be passed by
  counting one file hundreds of times. `docs/pitfalls.md` already had "Coverage listed one file three
  times" fixed in the coverage report only.
- **Resolution (verified 01:55–01:58, `0f6fe08c`, `518c8d46`, `5ea54176`, `c2efb2cd`)**: the walk lists each file once by canonical path and resolves tsconfig
  `paths` and workspace packages as `record`'s resolve hook does; `recorded-from.json` gains
  `closure: 2`, and an older recording is checked with the old walk and asked to re-record naming the
  files it never covered; "tests go red on three planted mutants". On maskito: 9829 Rust / 5857 TS
  (1.7x), re-record 1.9 s with byte-identical `cases.jsonl`, `gate` passes all checks. Fifth
  python-anything change on the porting branch.
- **Category**: tool bug (a check that measured the wrong thing; also a stale-recording hole).
- **Interpretation (the porting agent's, endorsed)**: "an agent cannot tell from the size failure that
  the source count is wrong; the only documented way out (`[[size]]` decision) is reserved for a
  person, so the natural move would have been to ask the user for a waiver of a miscount." A check
  whose failure text does not show its inputs invites waivers of its own bugs.
- **Proposals**: (1) the `size` line names how many source files and lines it counted and the first few
  files, and says when an import was not followed ("12 imports via tsconfig paths not followed");
  (2) one import walker shared by `record` (resolve hook), `gate` (size), the fingerprint and
  `analyze` (`src/gate.rs`, `src/recording.rs`, `src/ts/tsconfig.rs`), in line with the pitfall
  "`analyze` suggested a unit `bridge` refused" (one definition per question); (3) a test with a
  tsconfig alias import and an import cycle through `../` for both size and fingerprint.

### F21. A full `cargo test` of python-anything is slow and has failures unrelated to the change
- **When**: 01:12:11–01:41:32 (`828f6032`, `cc4f2dc2`, `30add786`, `ca15818d`, `df16e7d8`, `b7ce2cc9`).
- **Observation**: the first full run stopped at the first failing binary; the agent reran with
  `--no-fail-fast` (~20 minutes, `selftest_catches_what_it_claims...` "running for over 60 seconds",
  `tests/app.rs` 228.70 s). Four failures (`a_failed_write_puts_back_the_files_already_written`,
  `a_failed_put_back_names_where_each_recording_is`, `java_cli_records_and_replays`,
  `java_cli_lifts_to_pure_rust`) also fail on the base commit; the agent built a git worktree of `HEAD`
  with its own target folder to prove that (as `docs/pitfalls.md` advises for copies). The first two
  look permission-based (the session runs as root, `id -u` was checked at 01:14:03).
  The run did catch two real regressions from the agent's change (Go/Java `wire.rs`, CLI help snapshot).
- **Category**: environment + slow step.
- **Resolution (reported 02:21)**: the three tests that need a write to fail now probe whether a
  read-only file or folder refuses writes and skip with a message when it does not (root). The two Java
  CLI tests fail because the container sets `JAVA_TOOL_OPTIONS` and `_JAVA_OPTIONS` (the JVM prints
  "Picked up ..." on stderr, which the replay compares) and the locale is POSIX; with both unset and
  `LANG=C.UTF-8` they pass, now written in `docs/STATUS.md` ("Where the tests run"). One more
  pre-existing failure (`tests/missing_crate.rs`
  `app_wire_and_lift_name_a_folder_with_no_front_door_once`) was an upstream inconsistency with a unit
  test changed in a review; the test was given a recording so it checks the message where it applies.
- **Proposals**: tests that rely on a write failing skip (with a message) when running as root;
  a `scripts/test-affected.sh` or documented subset (`--test native --test loop --test app` for codegen
  changes); a known-failures list for the cloud image in `docs/STATUS.md`, so an agent does not have to
  rebuild the base commit to tell its regressions from the environment's.

### F22. The `recorded-literal` mark must sit on the flagged line
- **When**: 01:41:08–01:41:25 (`235dd9b4`, `7f6f3d41`, `5a9c807d`, `528c6ae7`, `aa98e275`).
- **Observation**: the agent wrote the escape-hatch comment above the literal (`// recorded-literal: the
  codec's spelling of JS's infinities`) and `gate` still flagged the line; it read the scanner in
  `src/gate.rs` (~550–590) and moved each comment to the end of the same line, restructuring one `if`
  to make it fit.
- **Category**: unclear error message.
- **Proposal**: when a flagged line has a `recorded-literal:` comment on the line above, say so ("the
  mark must be on the same line"), in `src/gate.rs` where literals are reported.
- **Resolution (reported 02:21)**: `gate`'s literals line now names each `// recorded-literal:` comment
  on a line with no code ("2 `// recorded-literal:` comments sit on lines with no code and exempt
  nothing, as a marker exempts only the line it is on: src/port.rs:1, src/port.rs:5"), with a test that
  goes red without it.

### F18 (update)
- 01:39:43 (`cefa8fe2`): the vendored engine needed `#[allow(dead_code, clippy::enum_variant_names)]`
  on its `mod` so `gate`'s clippy check passes, because its API is wider than the port uses; the comment
  the agent wrote says why: "vendored as a module (`gate` refuses path dependencies)".

### F1 / F16 (update)
- 01:36:22 (`05c0d72e`): the agent's own bench for the docs printed "Node v22.23.5, load 14.18 8.29 6.49":
  the original ran on Node 22 (maskito requires Node 24) on a machine with load 3.5x its core count.
  Its numbers (number `transform` 8.09x, date `transform` 1.25x) are therefore provisional; this is
  exactly what `docs/pitfalls.md` ("Benchmarks taken while other builds ran...") warns about, and
  nothing in the tooling stopped it.

## 3. What worked well
- `SKILL.md` and `languages/typescript.md` gave the agent a plan in two reads (22:48:41–22:49:16); its
  task list (analyze → adapter/bridge/record → port → gate/bench → docs) follows the skill's order.
- `docs/real-world.md` served as a worked example (vercel/ms, Fuse.js) for a library port with an
  adapter.
- `analyze` ran in 0.09 s on 298 files and grouped them into 106 units with a status each (22:53:33).
- `bridge` on the adapter produced a clean scaffold in about a second: 12 exports, none kept in TS,
  `--batch transform:value` accepted (23:04:31). The agent's note: "The scaffold came out clean".
- `record` generated 2,630 cases over 12 functions once the surrogate bug was fixed, with
  `dropped.json` showing nothing dropped and `timed-out.json` empty: the files the agent needed to
  rule things out were there.
- Speed of the loop once the port existed: `record --inputs` of 13,626 curated inputs took 1.9 s
  (16,256 cases), and `diff` of all of them 0.6 s (00:18:19, 00:18:23). That makes re-record/diff
  iterations essentially free.
- `diff`'s grouped output (`comparison: exact`, `N distinct differences`, a count, a group id and a
  path per group, e.g. `739 a81456ef parseNumberBigint: return $.$bigint`) told the agent at once
  that 3 new groups were not regex wording (00:18:26: "two new groups appeared: bigint results and
  date results"). The `⟨o⟩`/`⟨v⟩` markers showing the first differing character in a message were clear.
- `refresh` regenerated `lib.rs`, `index.cjs`, `js.rs`, `wire.rs`, `Cargo.toml` from the new signatures
  in one call once the batch was out of the way.
- `--inputs` with a generator script is the documented route for realistic cases, and the agent used it.
- `bench` refused to count functions whose cases do not match ("their time is the cost of failing,
  not of the work"), which kept a misleading number out of the overall.
- The red-without-fix habit held for the second tool fix too (F15).
- The regex sub-agent's oracle approach (V8 as the oracle, generators for random/dense/maskito-derived/
  string/class/full-BMP cases, a `diff.js` that names the first differing field) mirrors
  python-anything's own record/diff discipline at a lower level, and reached 0 differences on
  200,000+ random cases and all 65,536 BMP code units.
- From first `diff` (00:16, 2,537/2,630) to 16,256/16,256 took ~27 minutes, with every step
  measured by `diff`'s grouped output; the remaining groups were always named precisely (regex
  wording, `$bigint`, `$date`).
- The agent separated its regressions from pre-existing failures with a worktree of the base commit
  and its own target folder, as `docs/pitfalls.md` advises, rather than guessing.
- `gate`'s other checks (fmt, clippy, tests, unsafe with SAFETY comments, lockfile, ported) passed on
  the first run once clippy was clean, and its verdict named the one failing check with numbers.
- Re-recording after the fix was one command and 1 s: `Recorded 2630 cases (946 threw)` with a per-function count.
- The repository's pitfall discipline transferred: the agent mirrored the Java driver's existing fix
  and proved its regression test fails without the fix, as `docs/pitfalls.md` asks.

## 4. Final summary

### The port in numbers (observed unless marked)
- maskito `@maskito/core` + `@maskito/kit` 5.6.1 behind a 589-line plain-data adapter, bridged as one
  napi unit with 12 exports; port ~9,800 lines of Rust (of which ~5,500 the port proper, the rest a
  vendored V8-compatible regex engine written by a sub-agent).
- Recording: 16,256 cases (2,630 generated + 13,626 curated from maskito's documented masks),
  1.9 s to record, 0.6 s to diff. `diff`: 16,256/16,256 exact, regex error messages included.
  `gate`: every check passes, including the held-out step (reported: 526 fresh + 450 perturbed inputs)
  and the batch (80/80).
- Speed: provisional only (the agent's own bench at 01:36 ran on Node 22 at load 14 on 4 cores):
  number `transform` 120.0 µs → 14.8 µs (8.1x), date `transform` 9.4 → 7.5 µs (1.25x); small parse
  calls were slower than JS at the first `bench` (00:25). A quiet-machine bench with Node 24 was still
  to come at the time of the last observed event.
- Time: about 3 h 15 min from the task (22:48) to a passing `gate` (01:58), with six or more context
  compactions of the main agent.

### What the port changed in python-anything (on the porting branch, each with a test that fails without it)
1. TS recorder and shadow: lone surrogates in thrown messages become U+FFFD instead of breaking every
   reader of the recording (F3).
2. Binary wire: `$bigint`/`$date`/`$map`/`$set`/bytes markers cross both ways (F15); the shared
   template stayed correct for Go/Java after the full suite caught a regression.
3. Batches: `Vec<u16>` results, JSON-marked structured parameters, lone-surrogate items refused instead
   of silently replaced (F11/F17).
4. `diff`: per-case watchdog that stops a looping port and names the case (F12).
5. `gate` size, the fingerprint and coverage: one import walk that follows tsconfig `paths` and
   workspace packages and counts each file once (F20); `recorded-literal` placement message (F22);
   root-safe tests and documented container quirks (F21).

### Final top 10 (impact x frequency across real ports, observed cost in brackets)
1. **A shared JS-semantics runtime crate for TS ports** (F7). UTF-16 strings with `String.prototype`,
   `GetSubstitution`, Number/BigInt printing and parsing, `Date` math, JS error kinds. [~1,500 lines
   written by hand before the first maskito function, and later the profile's hot spots.] Every TS
   port of string-heavy code needs a subset; Prettier, Fuse.js and vercel/ms each rebuilt parts.
   Needs item 5 to be usable as a dependency.
2. **First-class `RegExp`: cross the bridge as data, and a V8-compatible engine** (F6). [A sub-agent
   spent over 2.5 hours (23:15 to past 02:00) re-implementing V8's regex parser, compiler and matcher from V8 sources.] `jsre`
   and its oracle (random, dense, maskito-derived, full-BMP case folding; 0 differences on 200,000+
   cases) are a ready candidate. Any library that builds regexes from user data hits this.
3. **Merge the five tool fixes above** with their tests. Three were generated-glue bugs that any TS
   unit with emoji, BigInt/Date results or UTF-16 batches would hit; the other two were checks that
   measured the wrong thing (a hang with no output; a size count and fingerprint that missed 175
   files).
4. **One import walker for every question about "the original's files"** (F20, with F4): `record`'s
   resolve hook, `gate` size, the fingerprint, coverage and `analyze`. A miscount almost became a
   waiver request to the user; a check's failure line should show what it counted.
5. **Let the cheat guard scan path dependencies instead of refusing them** (F18). [Vendoring plus
   `#[allow(dead_code, ...)]` to pass clippy.] Blocks items 1 and 2 as shared crates.
6. **Input shaping and insight into the recording** (F8, F10, F14). One generator configured for
   `record`, `fuzz` and held-out; a post-record summary (throw share, top errors per function);
   `cases --stats`; examples per difference group and `diff --group`. [Hand-written Python over
   `cases.jsonl` four times; a custom replay script because `last-diff.json` keeps 20 mismatches.]
7. **`bench` that cannot mislead** (F16, F1). Check the load average and the Node version against
   the project's `engines.node`, name both in the output, add a port-only column and an
   instruction-count mode. [The first advice blamed the crossing when the port itself was slow; the
   agent's own numbers were taken on the wrong Node at load 14.]
8. **Remember how a recording was made** (F13, F1, F5): save the `record` command, Node version, TZ
   and locale in `recorded-from.json`, add `record --again`. [The agent twice grepped its own session
   log after a compaction to recover flags.]
9. **Keep adapter validation in the JS glue** (F9). [The agent ported its own adapter's 600 lines of
   input checks and messages.] A documented adapter shape with a guard section the glue runs before
   calling Rust would shrink the port to the library.
10. **An agent-friendly dev loop for python-anything itself** (F19, F21, F5): debug-build loop or
    templates read from disk, a test subset per area, root-safe tests and a known-environment list,
    and short docs in place of reading `src/harness.rs`/`src/fuzz.rs` (46 KB `docs/STATUS.md` read at
    the start). [~10 min of release rebuilds, ~20 min full test runs, six or more compactions.]

Also worth doing, smaller: `refresh --no-batch` and an error that says how to drop a batch (F11);
mimalloc not tied to batches (F17); say in the TS guide that tsconfig aliases are resolved (F4);
make the MCP server available in cloud sessions (F2).

### What worked well, in one paragraph
`analyze` (0.09 s on 298 files) and `bridge` (a clean 12-export scaffold in a second) needed no
correction; `record` and `diff` were fast enough (1.9 s and 0.6 s for 16,256 cases) that the agent
iterated freely; `diff`'s grouped output named every remaining difference precisely, from the first
run at 2,537/2,630 to 16,256/16,256; `bench` refused to count functions whose cases did not match;
and the repository's own discipline (pitfalls, red-without-fix tests, decisions checked before
changing a pinned test, base-commit worktrees to separate regressions from the environment) carried
over to an agent working under time pressure.

## 5. Afterword by the porting session

Written by the session the log observes, after the observer's last event; the observer did not see
any of this. The numbers in section 4 that changed since:

- **The batch's "80/80" was a check measuring the wrong thing.** The generated batch check left out
  every recorded case whose result it could not write as the batch's `Vec<u16>`, and compared only
  the 80 of 3,347 cases that throw. Found while checking the published numbers; the check now reads
  those strings as code units, names what it leaves out and fails when that is more than a tenth:
  3,347/3,347. A sixth item for "What the port changed in python-anything", and one more of the
  checks top-10 item 3 calls "checks that measured the wrong thing".
- **A review of the five fixes found seven places where they stopped short** (the MCP server's
  reading of `diff`'s stop, the codec missing from `index.cjs`, printed text keeping lone
  surrogates, the batch's other string parameters, marker-shaped typed results on the wire,
  `Vec<u16>` accepted by Ruby, Go and Java batches, the import walk's candidates). Each is fixed
  with a test; `docs/real-world.md` lists them.
- **Final size:** 4,716 lines of Rust for the port and 8,769 for the regex engine (3,832 of them
  Unicode tables): 13,485 as `gate` counts, 2.3x the 5,857 lines of TypeScript. `gate` passed in
  three runs with three held-out seeds, one in a fresh checkout.
- **Speed, quiet machine, Node 24.22.3, two runs:** the number mask's `transform` 8.0x and 9.2x per
  call, batches of 1,000 to 10,000 numbers 30x to 34x on 4 cores and 9x to 13x on one; a phone
  pattern (0.54x) and `parseDate` (0.59x to 0.61x) are slower per call. A `Date` costs about 1.5 µs
  to cross the bridge (measured by adding `min` and `max`), which is most of the `parseDate` gap and
  is not fixed. F16 still holds for `python-anything bench`, which prints neither load nor Node
  version; the demo's `bench/bench.mjs` prints both.
- **The regex oracle is kept** as `demo/real-world/maskito-rs-regex-oracle`, a crate whose library
  is the port's copy of the engine, with the published run: 657,180 cases and 1,226,302 inputs, 0
  differences; 29 of the 73,838 modifier-group cases are V8 disagreeing with itself.
