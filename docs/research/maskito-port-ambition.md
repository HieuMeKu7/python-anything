# Ambition log: how python-anything could make the maskito port 10x–1000x better

An independent observer reads the transcript of the porting session ("Maskito port to Rust") and
asks, for every step, including the ones that went smoothly, what would make it one call instead
of many, automatic instead of manual, more trustworthy, or faster at run time. The struggle log is
kept separately in [`maskito-port-observer.md`](maskito-port-observer.md); its
entries are cited as F1, F2, ... and not repeated here.

Target: maskito (`taiga-family/maskito`, commit `5bb93e4`, v5.6.1): `@maskito/core`,
`@maskito/kit`, `@maskito/phone`. Task given to the porting agent: port with python-anything, make
performance significantly better, keep behaviour 100% identical.

Times are UTC on 2026-12-06. Event ids are the first 8 characters of the transcript event uuid.
**Observed** = what the transcript shows. **Proposal**/**Expected** = this observer's speculation.

Coverage: the whole session, from the first event (22:48:27, `d6ab6945`) to the last (04:34:01 on
2026-12-07, `b3f729f8`); the session is completed. **This file is final.**

**Outcome in one paragraph.** In 5 h 45 min the porting agent ported `@maskito/core` and `@maskito/kit`
through a hand-written adapter: 16,256/16,256 recorded cases identical (error messages included), the
batch class 3,347/3,347, `gate` passing three times with three held-out seeds, and a V8-exact regex engine
written by a subagent (0 differences on 657,180 generated cases). Speed on a quiet 4-core VM: number mask
8.0–9.2x per call, batches 30–34x, but phone mask 0.54x and `parseDate` 0.59–0.61x per call. It is
identical only under `TZ=UTC`. Along the way it fixed python-anything in seven places, each found by the
port, and seven more found by an independent review of those fixes. The session compacted its context
sixteen times (three agents together) and used about 2.5 million output tokens; a large share of its
wall-clock time went to things other than the port itself: the V8 regex engine, fixing python-anything,
separating environment test failures, and documentation.

## 1. Step ledger

| Time | Event(s) | Step | Calls | Wall time | Smooth? |
|---|---|---|---:|---:|---|
| 22:48:27 | `d6ab6945` | Task given | – | – | – |
| 22:48:31–22:49:16 | `723c4293`…`1d564f58` | Orientation: README, `docs/STATUS.md` (46.1 KB, only a 2 KB preview reached the agent), repo listing, `SKILL.md`, `languages/typescript.md` | 7 | 0:45 | yes, but STATUS was never read past its preview |
| 22:49:21–22:50:22 | `b6d47df6`…`1e1e7985` | Clone maskito, size it (≈7.5k lines, 66 spec files), read core entry and `mask.ts` | 5 | 1:00 | yes |
| 22:50:08–22:53:30 | `db65f0bb`, `3d247a91`, `f1d9a92f`, `830c39bd` | `cargo build --release` of python-anything itself, in background, polled 3 times | 4 | 3:22 | yes, but pure overhead (F2) |
| 22:50:45–22:52:04 | `8a64db56`…`c84dd531` | `npm ci` refused Node 22, redone with `/opt/node24` | 6 | 1:19 | no (F1) |
| 22:50:48–22:50:55 | `2876c8f4`…`04a16de8` | Plan: 6 tasks (observer, analyze, adapter+bridge+record, port, gate+bench, docs) | 6 | 0:07 | yes |
| 22:51:07–22:51:47 | `e779132b`, `16c2c625` | Start the struggle observer session | 3 | 0:40 | yes |
| 22:51:50–22:52:02 | `14192948`, `d0f68ea0` | Read core `MaskModel` utils and kit number mask by hand | 2 | 0:12 | manual |
| 22:52:06–22:52:28 | `90e9ad71`, `be7c218d` | Run maskito's Jest: core 60, kit 1,275, phone 36 tests green | 2 | 0:22 | yes |
| 22:53:33 | `ed188657` | `python-anything analyze .` | 1 | **0.093 s** | yes (fast) |
| 22:53:35–22:53:40 | `0dfe2e1a`, `1a68a98e` | Read the 286-line plan in two pieces | 2 | 0:05 | partly: see I1–I3 |
| 22:54:16–22:54:18 | `1afd7796`, `0421c893` | Find TS tooling (esbuild, ts-node, jsdom), tsconfig path aliases | 2 | 0:02 | manual |
| 22:54:28–22:55:18 | `735fc8be` | Hand-written baseline: esbuild bundle of core+kit + a JS micro-bench | 1 (large) | 0:50 | manual (I5) |
| 22:52:37–22:58:43 | `748d970c`, `b6e0aa35`, `77a22abe`, `94243bec`, `bb47f42c`, `61029d1d`, `62e0bf0d`, `c276f977`, `09086f4f`, `2d010a2b`, `5049a6f7`, `1ba938ac`, `f778f1e5` | Read kit number/date/time/date-time/date-range processors, plugins, phone, core spec by hand (one output 34.7 KB, persisted) | 13 | ≈5:30 (with gaps) | manual (I6) |
| 22:58:12–22:58:21 | `b3dbc66e`, `0d72c3a2`, `81821894`, `1f26686b` | Read python-anything's own source: Fuse adapter layout, `src/ts/shape.rs`, `src/fuzz.rs` 700–1000 (how held-out inputs are made from TS types) | 4 | 0:09 | discoverability gap (I7) |

| 22:59:18–23:01:11 | `0370fd09`…`3206f581` | Read python-anything internals: `$date`/`$bigint` markers, `harness.rs` string pool and value generator, Fuse's `js.rs`, `js::sort` | 7 | 1:53 | discoverability (I7) |
| 23:02:27–23:02:46 | `99ca1bad`, `0df76c8b` | Probe V8 by hand: `Intl.DateTimeFormat.formatToParts` for years 0–275760, number printing, regex Annex B edge cases | 2 | 0:19 | manual (I12) |
| 23:02:49–23:04:20 | `36999016`, `02f5754a` | Write the adapter `projects/rust-adapter/src/maskito.ts` by hand: `MaskSpec` union over 6 mask kinds, 12 exports, validation of the domain | 2 | 1:31 | manual, but well done (I3) |
| 23:04:29–23:04:32 | `1ed226a6`, `74e62de3` | `bridge --help`, then `bridge . projects/rust-adapter/src/maskito.ts --kind napi --name maskito-rs --end-state bindings --batch transform:value`: "12 exports, all bridged, none kept in TS" | 2 | 0:03 | **yes** |
| 23:04:37–23:04:49 | `3b1ada10`, `a24111a2` | `record --help`; esbuild-bundle the adapter because Node cannot resolve the tsconfig path aliases | 2 | 0:12 | workaround (I20) |
| 23:04:52 | `fec208fe` | `record --module ...maskito.mjs --messages` → `error: unexpected end of hex escape at line 1 column 482` (0.72 s) | 1 | 0:01 | no |
| 23:04:56–23:12:14 | `545f81e9`…`235b6210` | Locate the cause (lone surrogate in a V8 error message quoting a regex built from split emoji), fix `src/harness.rs` and `src/shadow.rs`, write a regression test in `tests/loop.rs`, check it fails without the fix | ≈30 | 7:18 | recovered well; cost in I17 |
| 23:07:14 | `6f7e951d` | **Context compaction**: "This session is being continued from a previous conversation that ran out of context" — 19 minutes after the task started | – | – | no (I18) |
| 23:12:20–23:15:49 | `b4cad3b1`, `3ab12506` | Rebuild python-anything (1:47) | 2 | 3:29 (background) | overhead (I9) |
| 23:13:04–23:13:56 | `0d1bf287`…`ce589713` | Evaluate the `regress` crate vs V8 with a hand-made probe: "82/86 agree" | 5 | 0:52 | manual (I12) |
| 23:15:41 | `4ff32b02` | Start a background subagent: "Build V8-exact JS regex engine" | 1 | – | I12 |
| 23:16:03 | `8b532d5c`, `5c9ef4e4` | Re-record: "Recorded 2630 cases (946 threw)" in about 1 s | 1 | 0:01 | **yes (fast)**; case quality in I15 |
| 23:16:07–23:21:38 | `b914d623`, `511050da`, `1f92dee8`…`f38023c7` | Download V8 sources from Node v24.22.3 (`regexp-compiler.cc` 163 KB, `regexp-parser.cc` 112 KB, ...) and read them in 300–400-line slices | ≈25 | ≈5:30 | manual (I12) |
| 23:16:08–23:18:38 | `bc01cff6`…`ecf6f9ed` | Re-read maskito core/kit and the adapter, with a home-made `strip()` shell function to drop imports and comments | ≈12 | ≈2:30 | manual, second pass after compaction (I6, I18) |
| 23:18:52–23:20:09 | `9f16ef67`…`ff387deb` | Read python-anything internals again: held-out string pool, `change_char`, napi `Utf16String`, batch codegen, generated `js.rs` | ≈9 | 1:17 | discoverability (I7, I20) |
| 23:20:59 | `3d57661f` | Pin environment facts by hand: "en-US UTC", number printing above 1e21 | 1 | – | manual (I14) |
| 23:21:45–23:23:53 | `fc2d6e2a`, `92f8b324`, `8ce2923e`, `9137bbac` | Write the port's JS layer: `port/jstr.rs` (UTF-16 strings), `port/err.rs`, `port/jnum.rs` (Number/BigInt, adds `num-bigint`), `port/jdate.rs` (ECMAScript Date in UTC) | 5 | 2:08 | manual (I12) |
| 23:24:49–23:26:44 | `54fbd258`, `1f7c5981` | Write `port/core.rs` (`maskitoTransform`, pipes, mask model) and `port/kutil.rs` | 2 | 2:00 | porting |
| 23:25:30–23:31:31 | `e396dbe2`, `5ed90baf`, `52688f77`, `2a64497a`, `2bada3c9`, `c31eec4a` | Probe V8's limits by hand: "65535 captures => THROW SyntaxError ... Too many captures", "cap 20000 exec => THROW SyntaxError ... Stack overflow", "a?{4000000} => THROW RangeError Maximum call stack size exceeded"; one probe ran past its 2-minute limit and was killed | 6 | ≈6 | scope (I21) |
| 23:30:06–23:30:33 | `8cc7c3c0`, `7d0cea47` | Check Rust's Unicode tables against V8 (Unicode 17, 0 diffs) and generate identifier tables from V8 (9.6 s) | 2 | 0:27 | manual (I12) |
| 23:30:46 | `4ee94d39` | **Second compaction**, 23 minutes after the first | – | – | I18 |
| 23:30:50–23:34:11 | `80024023`…`0cf4ef44` | Re-read plugins, the scratch notes (`masks-dt.txt` in 3 slices), the adapter (4 slices), `MaskModel` | ≈15 | ≈3:20 | re-reading (I18) |
| 23:32:43–23:32:58 | `c67c315e`…`68d263f3` | Read the generated `index.cjs` and `js.rs` to decode `$date`/`$bigint`/`$num`/`$utf16` markers by hand in the port (`port/jsv.rs`, 23:40) | 4 | 0:15 | codegen gap (I23) |
| 23:34:58–23:36:25 | `77acd650`…`21c595d8` | Read `src/fuzz.rs` and `src/harness.rs` (third time) to learn how held-out inputs are drawn; conclusion (`6d68be7d`): "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex sources, so the port must match V8 on all of those" | 7 | 1:30 | I21, I7 |
| 23:38:38–23:39:35 | `0d7cd8dd`…`3456615e` | Read `regress`'s API; write `port/rx.rs` ("the JS `RegExp` facade with `lastIndex` semantics and a compile cache, temporarily backed by `regress`") | 4 | 0:57 | I12 |
| 23:39:23–23:43:17 | `59b4e801`…`59cac78f` | (subagent) create `/home/user/work/jsre`, generate tables from V8, write a "faithful port of V8's `RegExpParserImpl`" (`src/parser.rs`) | ≈6 | 4:00 | I12 |
| 23:44:41–23:47:31 | `65679f08`, `2749fb97`, `4541214b` | Write `port/kproc.rs`, `port/ktime.rs`, `port/kdate.rs` | 3 | 2:50 | porting |
| 23:45:07 | `dd5586d4` | **Third compaction** (the transcript does not say whether it is the main agent or the regex subagent) | – | – | I18 |
| 23:45:15–23:49:17 | `96bffaeb`…`ccdc1554` | Read V8's parser again in 70–340-line slices (`ParseDisjunction`, captures, `GetSubstitution`, `ParseIntervalQuantifier`, ...) | ≈20 | 4:00 | I12 |
| 23:51:03 | `bf781be1` | Write `port/knum.rs` (`maskitoNumber`, parse/stringify) | 1 | – | porting |
| 23:52:49 | `681a4c8b` | **Fourth compaction** | – | – | I18 |
| 23:52:54–23:54:38 | `8c90e953`…`780bb560` | Re-read own port modules, the adapter, the number-mask dump (3 slices) | ≈10 | 1:45 | re-reading (I18) |
| 23:57:33–23:58:29 | `060262e9`…`97134915` | Read `codegen.rs`/`wire.rs`/`fuzz.rs` again and scan `cases.jsonl` with ad-hoc Python for `$utf16`, `$undefined`, per-type counts, to choose string parameter types | ≈9 | 1:00 | I19, I15 |
| 00:01:21–00:01:52 | `8e61738f`, `5eca9dc7` | Write `port/adapter.rs` ("the checks at the top of each function, with the adapter's messages and in its order") and the new `port.rs` | 2 | 0:31 | I23 |
| 00:02:11–00:03:13 | `813a45ab`…`151a5b58` | First `cargo build`: 14 errors in the generated bindings after the signatures changed → `refresh` → "error: batch results must be numbers, booleans or strings; `transform` returns `Vec<u16>`" → read `codegen_batch.rs` (829 + 1,510 lines) → remove the batch by editing `python-anything.json` with Python → `refresh` again: compiles | 7 | 1:02 | no (I19) |
| 00:03:18 | `b1919f78` | `python-anything build . && python-anything diff .` (result pending at 00:10) | 1 | >7 min | – |
| 00:03:19–00:10:20 | `420e25bc`…`b33ae96e` | (subagent) `jsre` builds and passes its unit tests; writes its own differential harness (`oracle/gen.js`, `oracle/node_eval.js`, `oracle/diff.js`, `examples/oracle.rs`); extracts maskito's regex corpus ("254 files, 129 regex occurrences, 482 distinct patterns (with 39 dynamic constructors filled in)"); 9,640 maskito cases: "0 differ"; 20,000 random cases: "45 differ" | ≈20 | 7:00 | I24, I25 |
| 00:12:18 | `a871a6d2` | **Fifth compaction** (the regex subagent's, judging by its summary) | – | – | I18 |
| 00:03:18–00:13:44 | `b1919f78`, `32272205`, `9957402a` | First `build` + `diff`: the build finished ("Built .../maskito_rs.node"), the diff then ran into the 600 s tool limit. Agent: "The diff hangs: one case loops forever inside the native call (a python-anything gap too: `diff` has no per-case timeout or progress for in-process calls)" | 3 | 10:26 | no (I26) |
| 00:13:43–00:16:00 | `c7add7b7`…`3ee82ff9` | Write `findhang.cjs` (runs cases one by one, printing the index first); case 10 is a `transform` whose original threw `"Maximum call stack size exceeded"` (endless recursion in `padWithZeroesUntilValid` for a negative maximum); fix the port to detect the cycle; rebuild | 9 | 2:17 | manual (I26, I21) |
| 00:16:03–00:16:05 | `813a4dce`, `8c9a7233` | **First diff result**: "comparison: exact / 2537/2630 cases match / 6 distinct differences in 93 cases", all `throw $ (value)`: V8's "Range out of order in character class" vs `regress`'s "Range values reversed" | 2 | 0:02 | **yes**: fast, grouped, exact (I16) |
| 00:16:21–00:16:46 | `420ee0f1`…`430ba0a4` | Find how `--inputs` works (grep of translated READMEs, `src/main.rs`) and grep **its own transcript file** for the `record` command lines it ran before the compactions | 4 | 0:25 | I27, I18 |
| 00:18:05–00:18:19 | `3127137f`, `bf42704e`, `12a216f6` | Write `curated-inputs.mjs` ("the masks Maskito's documentation shows, with the values a person types into them and the carets and selections a text field has"): 13,626 inputs; re-record: "Recorded 16256 cases (1268 threw)" in 1.9 s | 3 | 0:14 | manual but quick (I15) |
| 00:18:22–00:18:49 | `56d0e49e`…`db8ec158` | Diff in 0.6 s: "15319/16256 cases match / 9 distinct differences in 937 cases": 739 `parseNumberBigint: return $.$bigint (missing key)`, 99 `parseDate: return $.$date (missing key)`; a hand-written per-function comparer (`cmp.cjs`) shows `want 0n / got {"$bigint":"0"}` | 6 | 0:27 | found a glue bug (I28) |
| 00:19:08–00:19:16 | `f99fad4e`…`b930dba0` | Fix a `-0` from `rem_euclid` in `jdate.rs`; start reading the generated binary wire for the `$bigint` result bug | 4 | 0:08 | – |
| 00:19:25–00:22:37 | `700faebd`…`b1bede9c` | Locate and fix the glue bug in python-anything itself: `write_dyn` in `src/wire.rs` sends markers that the JS reader (`rDyn`, tag 7 in `src/codegen_tswire.rs`) never revives; edits both, then looks for a test to extend (`tests/native.rs` `napi_carries_bytes_maps_sets_dates_and_bigints`) | ≈18 | 3:12 | recovered well (I28) |
| 00:21:16 | `a912206c` | **Sixth compaction** | – | – | I18 |
| 00:19:59–00:22:20 | `b2e2dd06`…`35699640` | (subagent) "twin" check: each pattern with a modifier group is also run in a desugared form; 20,000 dense cases → `"diff":0, ... "twins":6116, "v8ModifierBug":2`, i.e. two cases where V8 disagrees with its own desugaring; random sets at several seeds: 0 differ | ≈8 | 2:21 | I25; see the note in I12 |
| 00:22:48–00:25:46 | `583e2bf5`…`ef0e65fd` | Regression test for the wire fix (`napi_wire_revives_markers_and_keeps_marker_shaped_objects` in `tests/native.rs`), checked red without the fix; rebuild python-anything (1:59), `refresh`, `build`, `diff` (0.8 s): "16163/16256 cases match / 6 distinct differences in 93 cases" | 8 | 2:58 | **yes** |
| 00:25:57–00:26:07 | `9a0cf95d`, `6fb9d14e` | First `bench` (8 s), with the regex subagent's 200k-case fuzz running on the same 4 cores ("load average: 4.77"): `transform` 51,611 → 17,642 ns ("2.9x faster"), `parseDate` 1,050 → 4,793 ns ("4.6x slower"), … "Overall 2.4x slower (geometric mean)" and "Do not ship this unit for speed: calling across costs more than the work these functions do. Port a bigger unit" | 2 | 0:10 | output clear; machine not quiet (I30) |
| 00:26:56–00:27:46 | `5368ee91`, `e2407682` | Hand-written `micro.mjs` timing single call shapes: "parseDate no dates 2149 4359 0.49x", "parseDate with min/max 2322 8460 0.27x" | 2 | 0:50 | manual (I29) |
| 00:28:00–00:28:51 | `c98c6ea5`, `2d5f7cae` | Hand-written `examples/prof.rs` timing the port **without** the crossing: "parseDate 1855 ns", "transformNumber 21125 ns": "The port itself is slow before any crossing" | 2 | 0:51 | manual (I29) |
| 00:28:57–00:30:22 | `105c2eac`, `1a87e105`, `52b1ad13` | `valgrind --tool=callgrind` on the example: `_int_free` 13.85%, `malloc` 9.99% → "malloc and free are 37% of the time by themselves" | 3 | 1:25 | manual (I29) |
| 00:30:23–00:30:35 | `d8121ad6`…`428e1988` | Finds that mimalloc is installed only for crates with batches (DECISIONS S12), and the batch was dropped because batches cannot return `Vec<u16>`: "Adding `Vec<u16>` results to batches fixes both"; reads `codegen_batch.rs` (829 lines) | 6 | 0:12 | I19, I30 |
| 00:31:35–00:32:05 | `f709863d`, `7446084d`, `73a64144` | Patches mimalloc into the example by hand: "mimalloc buys only 15–20%" (`transformNumber` 21,125 → 17,685 ns) | 2 | 0:30 | – |
| 00:32:07–00:32:49 | `da04a314`…`2389dd4a` | Inclusive callgrind of `parseDate`: "26% goes to formatting the ISO date with `format!`, 15% to validating params, 13% to number parsing, and allocations everywhere"; then `transformDate` | 4 | 0:42 | manual (I29, I8) |
| 00:33:13–00:34:30 | `db1d74dc`…`e3258b23` | jsre: "passed 200,000 random cases against V8 with zero differences"; the agent drafts `rx.rs` on jsre's API. Decision (`b10623bb`): "jsre is self-contained with flat `super::` paths, so it can be vendored as a module (a path dependency would be refused by the cheat guard)" | 6 | 1:17 | I31 |
| 00:35:01–00:36:38 | `10b76d44`…`1c2cd32d` | Second half of the wire fix (JS → Rust direction, tag 8), test red without each half, rebuild CLI (2:59) | ≈10 | 1:37 | **yes** |
| 00:39:51–00:42:37 | `f444dc2c`…`6cf6c6e2` | Callgrind on helpers: "A third of `parseTime` goes to re-encoding `&str` literals into UTF-16 vectors, and another third to param validation"; a `w!` macro for literals and allocation-free checks: `parseTime` 105.0M → 77.8M instructions; "Wall-clock is too noisy with the machine loaded, so I'll compare callgrind instruction counts" | ≈14 | 2:46 | manual (I29, I30) |
| 00:43:14–00:43:44 | `af379a10`…`c053f30f` | Vendor `jsre` as `src/port/jsre/`, drop `regress`: **"16256/16256 cases match"** | 3 | 0:30 | **milestone** |
| 00:43:46–00:45:23 | `dcddd592`…`03997b5d` | Profile the number transform on jsre (842.5M → 595.5M instructions): "`to_number_parts` is 38% … six regex execs per call, plus recompiling … for every call since `NumParams` is rebuilt per call"; instrument `rx.rs`: "transformNumber: 69001 regex calls over 1000 warmup calls"; send the real workload to the subagent | ≈8 | 1:37 | I8, I32 |
| 00:45:49–00:46:44 | `1061181a`, `30f804d3` | Per-thread cache of compiled pattern sets keyed by the params: `parseNumber` 160.7M → 114.4M (−29%); still 16256/16256 | 3 | 0:55 | I8 |
| 00:46:11 | `8a5573fd` | **Seventh compaction** | – | – | I18 |
| 00:47:39–00:51:01 | `f79745b0`…`edee749e` | Extend python-anything's batch generator to `Vec<u16>` results (joined `Utf16String`), restore the `transform:value` batch, check 50 items and a lone-surrogate result against per-item calls; mimalloc comes back with the batch | ≈10 | 3:22 | fixes I19 by hand |
| 00:51:12–00:56:04 | `aed4f089`…`5c25ab5c` | Tests for the batch change: an existing test pinned the old behaviour ("a lone-surrogate item silently became U+FFFD"), checked against DECISIONS first; three integration tests and a generator unit test, each checked red; batch docs and `--batch` help text updated | ≈20 | 4:52 | **yes** (what I19 asked for, done by the agent) |
| 00:55:34 | `bb043b18` | **Eighth compaction** | – | – | I18 |
| 00:56:29–01:08:15 | `70b99a88`…`3ebe83b1` | Add a per-case watchdog to `diff` in python-anything ("a looping port currently hangs it with no hint of which case") and a test that plants a port looping on one input: `diff_stops_a_port_that_loops_on_one_case_and_names_it`, red then green | ≈25 | 11:46 | **yes** (I26, done by the agent) |
| 00:59:20–01:03:40 | `788447fa`…`38d8a13f` | (subagent) per-pattern cost table on the real maskito workload: compile 165 instructions per call, exec ≈9,600 instructions for `/^[\,\б\ю\.]/` on an empty string; compile down to 76 after caching, exec unchanged | ≈6 | – | I32 |
| 01:08:15–01:11:15 | `3ebe83b1`…`f9af91eb` | Pitfall entries for what maskito surfaced; clean clippy findings in the port "so `gate` can pass"; `diff`: "16256/16256 cases match" in 0.585 s | ≈12 | 3:00 | **yes** |
| 01:12:13–01:13:59 | `7f2d22b0`, `43c48b95` | Full python-anything test suite in the background while updating `docs/STATUS.md`: "1822 passed; 2 failed" (`enable::tests::a_failed_write_puts_back_the_files_already_written`, `app::tests::a_failed_put_back_names_where_each_recording_is`) | 3 | 1:46 | to be seen (struggle side) |
| 01:14:34 | `2bf18245` | **Ninth compaction** (the regex subagent's) | – | – | I18 |
| 01:15:06–01:15:08 | `c9e846c3`, `3ba82370` | Node CPU profile of one `parseDate` call through the generated glue: "7228 ns … 52.6 wireCall index.cjs:166, 17.1 enc index.cjs:13, 8.3 wDyn, 3.4 wJson, 2.9 rDyn, 2.5 revive": the JS side of the crossing, with its JSON codec, is a large share of the call | 2 | 0:02 | I8, I29 |
| 01:15:24–01:25:16 | `1ebf17fb`…`d0916cce` | (subagent) speeds up `jsre`: a `search_simple` fast path, a hand-written `hot.py` over `callgrind --dump-instr=yes` to read per-instruction costs of `jsre::vm::search_vm`; the main agent reads maskito's `generate-mask-expression.ts` again | ≈25 | ≈10 | I32 |
| 01:25:52–01:33:36 | `aa2c2c1e`…`a8196f5f` | Full python-anything suite: "My `wire.rs` template change broke Go/Java crates (they lack serde_json's `unbounded_depth` feature, and their wire readers don't know the new tag)"; fix plus a unit test `only_js_crates_get_the_js…`; maskito still "16256/16256", batch "80/80" | ≈15 | 7:44 | recovered (I33) |
| 01:34:14–01:41:30 | `b96fc3a1`…`69ea75c1` | The remaining failures (`java_cli_records_and_replays`, `java_cli_lifts_to_pure_rust`, `a_failed_put_back…`, `a_failed_write_puts_back…`, `a_publish_that_fails…`) rerun **on the base commit in a separate worktree**: they fail there too, so they are the environment, not this change | ≈8 | 7:16 | **yes** (good practice; costs 228 s per `tests/app.rs` run) |
| 01:39:56–01:40:47 | `639e318c`, `f5ceed53` | **First `gate`**: 17 checks pass, incl. "behavior 16256/16256", "batch 80/80", "held-out 532 fresh and 450 perturbed inputs match the original (seed 72744046, 3.6s); 66 generated inputs outside the declared parameter types left out"; FAIL `size` "9829 lines of Rust for 462 lines … (21.3x)", FAIL `panics` "`src/port/jsv.rs:38` `.expect(`" | 2 | 0:51 | verdict clear; `size` wrong (I34) |
| 01:40:22, 01:43:19 | `2755d889`, `a87e2c1a` | **Tenth and eleventh compactions** (subagent, then main agent) | – | – | I18 |
| 01:44:04–01:47:14 | `10fc1744`…`a19f780e` | Fix gate's `size`: "It undercounts the TypeScript a port stands for when the adapter imports through tsconfig path aliases"; finds that `gate::with_local_imports` is also what `recording.rs` fingerprints (`src/recording.rs:272`), and (task note) "follows only relative specifiers and keeps `..` spellings: a cross-folder import cycle yields ~400 copies of each file (size inflated), and @maskito/* alias imports are not counted (size fails, fingerprint misses them)" | ≈15 | 3:10 | gap in a trust check (I34) |
| 01:44:16–01:48:01 | `09cc23ef`…`268c078f` | (subagent) static case-folding tables and a one-pass interpreter for `jsre` | ≈10 | – | I32 |
| 01:48:41–01:55:06 | `1dbf0b4f`…`0f6fe08c` | New import walk in `src/gate.rs`: "count each file once, by its real path, and follow tsconfig aliases and workspace packages the way `record` does"; tests (`the_import_walk_lists_each_file_once_by_its_real_path`, `…follows_tsconfig_paths_and_workspace_packages`, `a_recording_of_the_old_import_walk_does_not_stand_for_files_it_never_covered`); "Each planted mutant fails the test meant to catch it" | ≈15 | 6:25 | **yes** (I34's walker half, done by the agent) |
| 01:57:43 | `518c8d46` | `gate` with the new walk: "size 9829 lines of Rust for 5857 lines of TypeScript/JavaScript (1.7x)"; FAIL recording: "maskito.ts imports 175 files … that the recording's fingerprint does not cover" | 1 | – | the trust check now sees maskito |
| 01:58:11–01:58:31 | `a213e001`, `c2efb2cd` | Re-record: "the fingerprint now covers 176 files, and the 16,256 cases are byte-identical to before"; **`gate` passes every check** | 2 | 0:20 | **milestone** |
| 01:59:31 | `f67b9a9f` | Sends the struggle observer a summary, incl.: "an agent cannot tell from the size failure that the source count is wrong; the only documented way out (`[[size]]` decision) is reserved for a person, so the natural move would have been to ask the user for a waiver of a miscount" | 1 | – | I34 |
| 02:02:34–02:05:53 | `bab6390c`…`48199197` | Full suite (1,827 passed, 2 root-only failures); `scripts/prepare.sh` to rebuild the recorded tree from a clean clone; "recording from source gives byte-for-byte the same 16,256 cases" and "Node 24's recording is byte-identical to Node 22's" | ≈8 | 3:19 | **yes** (I27, I13 by hand) |
| 02:07:16–02:09:40 | `02e8d79d`…`f96402f8` | Root-sensitive tests skip with a message as root; a hint for a misplaced `// recorded-literal:` mark in gate, test red without it | ≈8 | 2:24 | **yes** |
| 02:10:49–02:18:11 | `8516f0e6`…`fee81f7e` | Third and fourth rounds of separating environment failures from its own: the Java CLI tests pass alone ("finished in 60.76s"), `app_wire_and_lift_name_a_folder_with_no_front_door_once` is checked "pre-existing and not mine" against a base-commit worktree again; a fix to its own walk ("scans the whole repository for workspace packages even when a tsconfig alias already resolved the import") | ≈15 | 7:22 | costly (I35) |
| 02:12:16 | `b73d5169` | "`spawn_task` timed out again (an environment problem the observer also logged), so I'll list the Java follow-up in the final summary instead" | – | – | I33 |
| 02:14:29–02:21:07 | `076161d5`…`338855a0` | Drafts the Maskito section of `docs/real-world.md` with placeholders (`⟨TIMES⟩`, `⟨ORACLE⟩`) for numbers from a quiet benchmark; runs `prepare.sh` end to end in a scratch folder (passes); starts adding Maskito to the verified-projects list "in all 27 READMEs" | ≈12 | 6:38 | I36 |
| 02:17:30, 02:21:16 | `8fd25717`, `dcf5ff57` | **Twelfth and thirteenth compactions** | – | – | I18 |
| 02:22:47–02:24:56 | `fb56821a`…`75c2c151` | A stop hook asks for the uncommitted changes to be pushed; the agent commits in three parts after checking staged files for local paths: `4eaac95` "fix: what a Maskito port found in record, the wire, batches, diff and gate" (52 files, +1,644/−134), `a544c17` the demo (WIP), `d2eeb5b` the struggle log; full suite "2,852 passing and 6 failing", the 6 traced to root and the container's JVM/locale variables | ≈10 | 2:09 | **yes** |
| 02:22:39–02:42:36 | `271362f2`…`18b034af` | A read-only review agent works through the `src/` diff for correctness bugs (in parallel with the rest) | – | ≈20 | – |
| 02:36:33–02:38:07 | `6f90c6b7`…`3f55d7d2` | The regex subagent hands back: "657,180 generated cases with no difference from Node 24 outside the classes it documents, and the hot calls are 1.3–9x cheaper than before"; vendored again: "16,256/16,256 still match … batch 80/80"; **`gate` passes** with "held-out 513 fresh + 450 perturbed inputs" | 4 | 1:34 | **yes** |
| 02:38:24–02:40:10 | `4bca0a90`, `b3caf3f9`, `7bdea74c` | Checks the load first ("Load is 0.49, so the machine is quiet"), then the demo's own benchmark of bundle vs port (1:35): number `transform` 97.03 → 12.21 µs (7.95x), `stringifyNumber` 94.65 → 12.47 µs (7.59x), time 2.77x, dateTime 2.19x, date 1.61x, `parseNumber` 2.21x, `parseTime` 1.63x, `stringifyTime` 2.07x, `stringifyDate` 1.40x, **`parseDate` 0.61x, phone mask 0.46x**; "1,000 numbers: loop vs TransformBatch 91.82 ms → 2.84 ms (32.36x)", 10,000: 28.12x, `transformEach` 9.2–11.7x | 3 | 1:46 | numbers published with hardware (I29, I30, I32) |
| 02:41:11–02:41:23 | `c5b29b90`, `fe044417` | "Without the crossing, the port's phone transform takes 6.6 µs against 4.5 µs for Maskito end to end, so the port itself is slower here"; "Allocation is about a quarter of the phone mask's time (mimalloc malloc/free), and regex `match` calls about 13%" | 3 | 0:12 | I32 |
| 02:42:36 | `18b034af` | **Fourteenth compaction** (the review agent's) | – | – | I18 |
| 02:44:41–02:45:41 | `91f55ac1`…`21d7bbfe` | Guided speed pass on the slow rows: a `match` without `g` reduced to one `try_exec` ("phone and date transforms are 19% faster without the crossing"); "The one-core phone batch is now 1.30x faster than Maskito (it was 0.78x), with all 16,256 cases still matching"; then "about 22% is allocation and 12.5% is `jstr::cat` … where V8 uses ropes" | ≈8 | 1:00 | I32 in practice |
| 02:49:26 | `03370804` | Review agent's report: "**High**: the batch check skips every case that has a result when the batch returns `Vec<u16>` … only cases that throw are compared, and the report still says "N/N cases matched" … for `TransformIndex::run` 3,267 of the 3,347 `transform` cases are dropped … The 80 error cases are the whole check"; plus a medium finding on the import walk vs `record`'s resolve hook | – | ≈27 (review) | I37 |
| 02:51:56–02:57:36 | `7f9f3780`…`345a4e17` | Fix in `src/batch_check.rs` with an end-to-end test modelled on `TransformIndex` (`a_batch_index_that_returns_code_units_is_checked_on_every_recorded_result`) and a unit test `cases_the_batch_types_cannot_hold_are_counted_and_named`, each checked red ("left: 1 right: 5") | ≈15 | 5:40 | **yes** |
| 02:56:55 | `4ecc9917` | **Fifteenth compaction** | – | – | I18 |
| 02:59:56–03:00:57 | `08614099`…`73f0c9b7` | With the fixed check: "16256/16256 cases match / Batch TransformIndex (transform): 3347/3347 cases match across 231 groups"; `gate` passes; clippy clean; the batch-check fix committed on its own with CHANGELOG and pitfall | 6 | 1:01 | **yes** |
| 03:00:32–03:05:59 | `c9db7b09`…`7b85e845` | Review findings, one per few minutes, each with a test seen red first: #3 the MCP server called the `diff` watchdog's stop a retryable timeout (`diff_stopped_on_one_case_is_not_a_retryable_timeout`); #4 `index.cjs` called `enc` without defining it when no export needs the JSON path; #5a printed text with a lone surrogate broke `cases.jsonl` ("unexpected end of hex escape", the same error as at 23:04, now for stdout); #5b batch `String` parameters other than the items were not checked for lone surrogates | ≈25 | 5:27 | **yes** (review → I37) |
| 03:06:21–03:15:42 | `0c1b7b62`…`ab254ed8` | Review findings continued, each red without the fix and green with it: #5b (`string_parameters_of_a_batch_refuse_a_lone_surrogate`), #8 `Vec<u16>` batch results generated for Ruby, Go and Java where only napi can carry them (`a_code_unit_result_is_refused_outside_napi`, checked per language), #6 batch parameters read with `from_json` where the plain call uses `from_plain_json`, #7 the wire reviving a marker-shaped typed result that the JSON path escapes; `loop` 66/66 between edits; on the way: "`harness::build` doesn't regenerate bindings from an edited `port.rs`" | ≈30 | 9:21 | **yes**; one more tool gap noted |
| 03:16:24–03:17:41 | `6498ae2f`…`0f3d8e2a` | After the `WIRE_RS` change, runs the Go and Java tests that build wire crates, as the pitfalls ask ("Kotlin needs `kotlinc`, which isn't here"); commits #3–#8 | 4 | 1:17 | **yes** |
| 03:17:50–03:26:15 | `43a9a5f2`…`fa0577f7` | #2 (walk vs `record`'s resolve hook: exact file first, `.mjs`→`.mts`, aliases from the nearest tsconfig, outside-root and `node_modules` checks) and #9 (tests for the walk's guards), with mutants for each rule; "Maskito's recording still verifies under the corrected walk (same file set)" | ≈20 | 8:25 | **yes** |
| 03:26:35–03:27:20 | `f5f354a9`…`2b130c52` | Sync the demo copy; final `gate`: "16256/16256, batch 3347/3347, held-out 526 fresh + 450 perturbed inputs" | 6 | 0:45 | **yes** |
| 03:27:25–03:30:52 | `a8452212`, `242ac242` | Final benchmark, twice: number mask 94.32 → 11.80 µs (8.00x) and 104.90 → 11.37 µs (9.23x); date 2.00x, time 3.67x, dateTime 2.83x, `parseNumber` 2.32x, `stringifyNumber` 6.92x, `stringifyDate` 1.49x, `parseTime` 1.50x, `stringifyTime` 1.67x; **phone 0.55x, `parseDate` 0.59x**; batches: numbers 31.64x (1,000) and 31.29x (10,000), dates 9.17x, phone numbers 6.75x; `transformEach` 2.5–11.8x | 2 | 3:27 | **yes**, measured as the pitfalls ask |
| 03:31:43–03:31:56 | `e43ea9e6`…`21e9282c` | Docs: "The table's line counts are stale. Checking how `gate`'s `size` counts, so the doc's numbers use one rule" | 3 | – | I36 |
| 03:32:07–03:33:50 | `f834557b`…`ea4084a8` | Recounts lines with `size`'s own rule for the docs; confirms the vendored engine is the one the regex agent's final report describes; fresh-tree check: "build, 16,256/16,256, batch 3,347/3,347, gate green with a new held-out seed" | ≈6 | 1:43 | **yes** |
| 03:33:46 | `bd7a44a8` | **Sixteenth compaction** | – | – | I18 |
| 03:34:44–03:42:45 | `97ac2d3a`…`8e7351c4` | Measures the causes of the two slow rows before writing them down (see I8 below): the phone mask spends most of a call "building the mask from its 17-element spec, which a batch does once"; "A `Date` crosses the bridge as JSON text with a marker, and each one costs the port about 1.5 µs" | ≈12 | 8:01 | **yes** (I8, I23) |
| 03:44:32–03:57:46 | `a2dce4ed`…`794c39a4` | Packages the regex engine's differential harness with the demo (an oracle crate, `oracle/run-all.sh`, the Maskito checkout from `MASKITO`), reruns `fixed`, `maskito`, a random seed and the code-unit folding check against the vendored engine; settles a count from the subagent's saved summaries ("29 of 73,838 modifier-group cases"); last `gate`: passes | ≈20 | 13:14 | I25 by hand |
| 03:57:33–04:01:39 | `978f6084`…`1b7de6f9` | README Results row (English only: "The translated READMEs don't carry the Results table"), STATUS (the cheat-guard row said "no real port has passed it"), CHANGELOG; secrets check; tries to queue the `Date` crossing as a follow-up task ("The suggestion card timed out"); last full `cargo test` running | ≈15 | 4:06 | wrap-up |
| 04:01:45–04:17:39 | `69e74c2e`…`62a40265` | Commits and pushes the docs and demo (`f95b7ad`, `9abba32`); the last full suite: "`cargo test` stops at the first failing test binary, so the binaries after `tests/app.rs` never ran"; reruns the remaining 82 binaries without stopping: all pass; the two Java CLI failures match the base commit's ("same `len` mismatch, same JVM banner") | ≈12 | 15:54 | I35 |
| 04:18:23 | `add19d88` | **Final report**: 16,256/16,256; `gate` passes three times; "2,870 tests pass and 2 fail" (environment); speed table; "It is not identical everywhere: dates only match under `TZ=UTC`"; open items: `Date` as milliseconds on the wire, other languages' `diff` without a per-case limit, the website, no PR yet | 1 | – | – |
| 04:32:06–04:34:01 | `d419576a`…`b3f729f8` | Two monitor time-outs acknowledged; turn ends | 2 | – | – |

In the first ten minutes (to 22:58): 0 of the 10 minutes went to porting, ≈1 s to python-anything commands, ≈3.5 min to
building python-anything, ≈7 min to reading maskito and python-anything source by hand.

## 2. Ideas

### I1. `analyze` should plan the published library, not the whole workspace
- **Observed** (22:53:35, `0dfe2e1a`): "10 packages, 298 source files (9476 lines), 198 test files,
  4 UI files, grouped into 106 units." The "Start here" top 10 includes
  `projects/demo/src/app/` (#5), `projects/demo/src/app/utils/add-default-tabs-processor/` (#7),
  `projects/demo-integrations/src/support/assertions/` (#8, Cypress support code) and
  `projects/demo/src/app/modules/example-primary-tabs-icons/` (#9); the package table starts with
  `jest.preset.js` as a "ready" unit. The demo packages are `"private": true` (the agent found that
  itself at 22:54:16, `1afd7796`: `projects/demo-integrations/package.json:3: "private": true`).
- **Cost**: 4 of the 10 recommendations are noise; the agent read the full plan (2 calls) and then
  ignored its ranking, choosing scope by reading source.
- **Proposal**: in a monorepo, default the plan to published packages (`private` false, listed in
  tsconfig `paths` / an `exports` map), drop config files (`jest.preset.js`, `*.config.ts`) from
  units, and show private ones in one folded line. Add `analyze --package @maskito/kit` (and
  `--include/--exclude` globs; `src/main.rs` `Analyze` has only `--json`, `--out`, `--lang`,
  `--whole-app` today).
- **Where**: `src/analyze.rs`, `src/ts/discover.rs` (already reads `package.json`), `src/main.rs`.
- **Effort**: S. **Expected**: plan from 286 lines to ≈80 for this repo; top 10 all relevant.
  Multiplier ≈3x on the planning step, and it applies to every monorepo (most JS libraries).

### I2. `analyze` should find the seam (public API), not rank folders
- **Observed**: units are folders (106 of them). The top unit `masks/time/utils/` comes with
  "Import cycle with ... 11 folders ...: port them together" (`34fc2763`), i.e. the real unit is
  the whole kit. Meanwhile the functions users call, `maskitoTransform(value, options)` and the
  option factories `maskitoNumber(params)` / `maskitoDateOptionsGenerator(params)`, appear
  nowhere in "Start here". The agent's own plan (`0fcb5549`) already says "TS adapter exposing
  serializable maskito operations (transform/insert/delete per mask kind ...)".
- **Cost**: the agent has to discover the seam by reading ≈30 files (I6) and hand-write the
  adapter, as for Fuse.js (54-line `adapter/relevance.ts`, `docs/real-world.md:87`) and json-server
  ("two small adapters", `docs/real-world.md:143`). Every real-world TS library port so far has
  needed one.
- **Proposal**: (a) merge each import cycle (SCC) into one unit instead of reporting the cycle on
  every member; (b) a "Seams" section: exported functions reachable from the package entry
  (`index.ts`), with their parameter types judged by `bridge::ts_functions`, and for each refused
  one (`RegExp`, closures: `docs/types.md:39`, `:391`) the nearest *composition* that is
  serialisable: here `factory(params: plain data) -> options` followed by
  `consumer(value: string, options)` gives `transform(value: string, params: MaskitoNumberParams)`.
- **Where**: `src/analyze.rs`, `src/bridge.rs` (`ts_functions`, `class_reason`), `src/ts/exports.rs`.
- **Effort**: M. **Expected**: removes the "read source to find the seam" step (≈10–15 calls,
  ≈5 min, ≈100 KB of context here). Multiplier ≈5–10x on planning for options-object libraries.

### I3. Generate the adapter (`bridge --compose factory,consumer`)
- **Observed**: the plan line `0fcb5549` (adapter for transform per mask kind), and the agent
  reading `demo/real-world/fuse-rs/adapter` (`b3dbc66e`) to copy its layout.
- **Proposal**: `python-anything bridge <repo> --compose maskitoNumber+maskitoTransform` writes
  `adapter/<name>.ts` exporting `fn(value, params)`, with the parameter types copied from the
  factory's declared type (`MaskitoNumberParams`), so `record`, held-out generation (`conforms`)
  and `diff` work on it unchanged. A check like Fuse's ("the adapter's ranking equals
  `new Fuse(list).search(q)` on 81 queries", `docs/real-world.md:95`) is generated too: the adapter
  must equal the composition on the recorded inputs.
- **Where**: new `src/adapter.rs`, called from `src/bridge.rs`; doc in
  `skills/python-anything/languages/typescript.md` (which does not mention adapters at all today:
  `grep -n adapter` finds nothing in SKILL.md or typescript.md).
- **Effort**: M. **Expected**: adapter writing from tens of minutes and several calls to 1 call;
  frequency high (Fuse, json-server, maskito: 3 of the TS libraries ported so far).

### I4. `record --from-tests` through the seam (capture calls to what the tests call)
- **Observed**: maskito has 1,371 Jest tests (`a39cdc56`). `record --from-tests` wraps "each
  exported function declaration" of the unit's files (`src/from_tests.rs` header). Through an
  adapter (I3), Jest never calls the adapter, so *(prediction, to verify when the agent records)*
  `--from-tests` would capture nothing from those 1,371 tests unless the agent also instruments
  `maskitoTransform`.
- **Proposal**: `record --from-tests --through maskitoTransform` wraps the seam function in the
  library and maps each call (value + options object) back to adapter inputs, when the options were
  built by a known factory (tag the factory's return value with its params via a WeakMap during
  the run). Calls whose options cannot be traced back are counted and printed, not dropped
  silently.
- **Where**: `src/from_tests.rs`, `src/codegen_tswire.rs`.
- **Effort**: M–L. **Expected**: cases from the project's own tests for every seam, the strongest
  "100% identical" evidence available; turns 1,371 hand-written expectations into recorded cases
  without the agent writing an input list. Multiplier on correctness evidence: large (from ≈0
  test-derived cases to hundreds).

### I5. A baseline bench of the original before any port
- **Observed** (22:54:28, `735fc8be`): the agent bundled core+kit with esbuild and wrote a JS
  micro-bench by hand. Result: "number transform 107763 ns/call, date transform 9593, time transform
  7388, datetime transform 18681, parseNumber 4658, stringifyNumber 75769".
- **Cost**: 1 large call, ≈50 s, a 30-line script; it is not reusable by `bench` later.
- **Proposal**: `python-anything bench --original-only <repo> --call 'maskitoTransform(...)'`, or have
  `analyze` emit a bench skeleton for each seam (I2) that `bench` reuses after the port so the
  before/after numbers come from the same harness. `profile` exists but needs a workload; the
  Jest suite *is* a workload (`profile -- npx jest`) — the skill could say so.
- **Where**: `src/main.rs` (`Bench`), bench code, `skills/python-anything/SKILL.md` §0.
- **Effort**: S–M. **Expected**: 1 call instead of a hand script; same harness before and after
  removes a class of unfair comparisons.
- **Performance note (observed numbers)**: 107 µs per keystroke for the number mask is far above
  what the string work needs; a Rust port could plausibly run it in ≈1–3 µs, but only if the
  options are not re-serialised on each call (I8).

### I6. A compact unit brief instead of `cat`-ing the source
- **Observed**: 13+ calls between 22:52:37 and 22:58:43 cat whole folders, filtering imports with
  ad-hoc `grep -v "^import\|^export \* from\|^} from\|^    [A-Za-z_]*,$"` (`94243bec`,
  `bb47f42c`) to save context; one output was still 34.7 KB and persisted (`286e162a`).
- **Proposal**: `python-anything brief <repo> <unit|seam>`: the call graph from the seam, each
  function's signature and body with imports stripped, type definitions inlined once, constants
  resolved, risk lines (from `risks.rs`) next to the code they flag, in reading order (leaves
  first). oxc already parses all of it (`src/ts/`).
- **Effort**: M. **Expected**: same understanding in 1–3 calls and roughly half the bytes.
  Multiplier ≈5x on the reading phase, which is the longest phase so far.

### I7. Document how inputs are generated from types (held-out, fuzz)
- **Observed** (22:58:16–22:58:21): the agent grepped `fn conforms`, then read
  `src/ts/shape.rs` and 300 lines of `src/fuzz.rs` to learn how held-out inputs follow TS types —
  needed to design the adapter's parameter types.
- **Proposal**: a section in `languages/typescript.md`: which TS types become which generators
  (`Shape`), how string-literal unions, optional fields and `readonly` arrays are drawn, and how to
  narrow a generator (e.g. use a literal union for `mode: 'dd/mm/yyyy' | ...`). Then, as a feature,
  JSDoc hints (`@pattern`, `@example`) that steer generation.
- **Where**: `skills/python-anything/languages/typescript.md`, `src/fuzz.rs`, `src/ts/shape.rs`.
- **Effort**: S (doc), M (hints). **Expected**: 4 calls of source reading to 0; better held-out
  inputs (fewer "nothing new to try").

### I8. Compile-once handles for options-heavy APIs (performance)
- **Observed**: every maskito seam takes a large options object (mask, processors, params). The
  bench above calls `maskitoTransform(value, options)` with the same options 200,000 times.
- **Speculation**: a napi function taking `params` as `serde_json::Value` pays JSON conversion of
  the params on every keystroke, which can cost more than the transform itself. The port wants
  `compile(params) -> Handle` once and `transform(handle, value)` per call.
- **Proposal**: `bridge --compile-once <param>`: the generated JS wrapper caches the converted
  parameter per object identity (WeakMap) and passes a handle to Rust; the port gets
  `&Compiled` built by a `fn compile(params) -> Result<Compiled, String>` it writes. `diff` stays
  unchanged (cases still carry params).
- **Observed since (00:26–00:32)**: `bench`: `transform` 51.6 → 17.6 µs (2.9x faster) but
  `parseDate` 1.05 → 4.8 µs (4.6x slower), "Overall 2.4x slower". The adapter rebuilds the options
  on every call ("`maskitoTransform(value, options)` with fresh options for `spec`"), so the port
  validates and rebuilds them per call too: "15% to validating params" in the `parseDate` profile,
  and the regexes the options build are rebuilt each time. A compile-once handle removes exactly
  this per-call work on both sides.
- **Also observed (01:15:08, `3ba82370`)**: a Node CPU profile of one `parseDate` call through the
  glue: "7228 ns … 52.6 wireCall, 17.1 enc, 8.3 wDyn, 3.4 wJson, 2.9 rDyn, 2.5 revive": encoding the
  params object (with a `$date` marker) on every call is a visible share of the JS side.
- **Confirmed (observed 03:34–03:42, written into `docs/real-world.md`)**: the two rows where the
  final port is slower are exactly this cost. "A phone pattern is cheap in Maskito and costly to
  build … one `transform` of a full number takes 4.4 µs in Rust, and 1,000 numbers that share one mask
  (`transformEach`) take 0.63 µs each: most of a single call is building the mask from its 17-element
  spec, which a batch does once." And "A `Date` crosses the bridge as JSON text with a marker, and
  each one costs the port about 1.5 µs. `parseDate` returns one: without the crossing it takes 1.2 µs,
  with it 3.3 to 3.5 µs, against 2.0 µs for Maskito's whole call"; adding `min`/`max` dates to the
  params "took `stringifyDate` from 1.5x faster to 0.78x". The agent's proposed follow-up: a `Date`
  crosses the napi binary wire as a number of milliseconds instead of a marked JSON string.
- **Where**: `src/codegen.rs`, `src/codegen_tswire.rs`, `src/js.rs` helpers.
- **Effort**: M. **Expected**: per-call overhead from "parse params every call" to one map lookup;
  likely the difference between "slower than JS" and "10x faster" for maskito-like libraries.
  To confirm with `bench` once the port exists.

### I9. Make the python-anything binary instant (no 3.4-minute self-build)
- **Observed**: build 22:50:08 → 22:53:30 (3:22), polled 3 times (`3d247a91`, `f1d9a92f`,
  `830c39bd` with `sleep 5`). See F2 for the MCP side.
- **Proposal**: a prebuilt binary in the environment setup script or `npm i -g` of the published
  package; `doctor` says which binary/MCP is in use. Already in F2; listed here for ranking only.
- **Expected**: 3.4 min → 0 per fresh session; compared to `analyze` at 0.093 s, the build is
  2,000x the cost of the first command it enables.

### I10. Agent-sized status: `STATUS.md` by language
- **Observed** (22:48:32, `75037016`): "Output too large (46.1KB) ... Preview (first 2KB)"; the
  agent never opened the persisted file, so it planned without the TS rows (e.g. that `enable` is
  untested on wasm units, `docs/STATUS.md:65`, while `analyze` recommends wasm-bindgen for every
  maskito unit).
- **Proposal**: `python-anything status --lang ts` (or `doctor --status`) printing the rows for one
  language/kind in ≤3 KB, or split STATUS by language with an index.
- **Effort**: S. **Expected**: the facts that change a plan reach the agent at 1/15 of the bytes.

### I11. Bridge kind advice should follow the goal
- **Observed**: `analyze` recommends **wasm-bindgen** for every core/kit unit ("Portable code:
  wasm-bindgen keeps it running in browsers and Node"), while the agent's plan says
  "batch/native" for speed (`5bc3d922`). maskito runs in browsers, so wasm is the shipping target,
  but napi is what can be benchmarked in Node quickly.
- **Proposal**: say both in one line: "ship: wasm (browser package); measure: napi; the same
  `port.rs` serves both" and make `bridge --kind napi,wasm` scaffold both bindings from one crate.
- **Where**: `src/analyze.rs`, `src/bridge.rs`. **Effort**: M. **Expected**: avoids a second
  bridge/record cycle later; matters for every browser library.

### I12. A JS-semantics runtime crate shipped with python-anything (`js-compat`)
- **Observed**: in 9 minutes (23:13:04–23:23:53) the session evaluated `regress` (an ECMAScript
  regex crate: "82/86 agree", differences `["\\w","i","ſ"] V8: {"m":null} regress: {"m":[[0,1]]}`
  and `["ı","i","I"]`, `f18728ab`), started a subagent to "Build V8-exact JS regex engine"
  (`4ff32b02`), downloaded V8's regexp sources (`0de382af`: `regexp-compiler.cc 163208`,
  `regexp-parser.cc 111985`, `regexp.cc 62401` bytes) and read ≈3,000 lines of them, then wrote
  four substrate modules: `jstr.rs` ("JS strings as UTF-16 code units, with the `String.prototype`
  methods maskito calls"), `err.rs`, `jnum.rs` ("`String(n)`, `Number(s)`, `BigInt(s)`, mixed
  comparisons and the one `toLocaleString` maskito calls") and `jdate.rs` ("JS `Date` as its time
  value ... local time = UTC"). The compaction summary lists what it must emulate: "non-unicode JS,
  Annex B quirks ... GetSubstitution (`$1`, `$10`→`$1`+"0", `$&`); i-flag Canonicalize; g/y
  lastIndex; ... ECMAScript Date (... years 0–99 → 1900+ ...), en-US formatToParts era year".
- **What exists**: the generated `src/js.rs` already has `number_to_string`, `math_round`,
  `js::sort` (V8 TimSort), `utf16_string`/`string_units`; prettier-rs has its own `utf16.rs`.
  `src/crates.toml` has no row pointing JS `RegExp` at an ECMAScript engine (`regress` is not
  mentioned anywhere in `src/` or the skill), and `risks.rs` suggests `fancy-regex`, which is not
  ECMAScript.
- **Proposal**: one versioned crate in this repository (`crates/js-compat`): `JsString` (UTF-16,
  every `String.prototype` method incl. `replace` with `GetSubstitution`, `split`, `padStart`,
  `localeCompare` for the root locale), `JsRegExp` (non-unicode and `u`/`v` modes, Annex B, V8's
  `SyntaxError` texts, `lastIndex`; built on `regress` with the case-folding fixes, or its own),
  `JsNumber` (`ToString`, `Number()`, `toFixed`, `toLocaleString('en-US')`), `JsBigInt`, `JsDate`
  (UTC and a fixed TZ), and a minimal `Intl` for `en-US`. Each type is differential-tested against
  Node in CI (the probes the agent wrote at 23:02, 23:13 and 23:20 are exactly those tests).
  `bridge` adds it to `Cargo.toml` when the risks scan finds regexes/Date/Intl; the TypeScript
  guide maps each JS construct to its call.
- **Note (observed 00:20:47, `8a430ce6`)**: the subagent's differential runs flag
  `"v8ModifierBug":2`: cases where V8's result for a `(?i:...)` modifier group differs from the same
  pattern desugared by hand. "100% identical to the original" then means reproducing what may be an
  engine bug; a shared crate is where such a decision is made once, written down, and tested.
- **Outcome (observed 00:43:40)**: with `jsre` vendored in, the port went from 16,163 to
  "16256/16256 cases match", regex error messages included. A dedicated engine built in about
  1.5 hours by one subagent, with 200,000 random and 9,640 maskito-corpus cases at 0 differences,
  is exactly the asset this idea proposes to keep and share, instead of leaving it in a scratch folder.
- **Where**: new crate; `src/codegen.rs` (dependency), `src/risks.rs`, `src/crates.toml`,
  `skills/python-anything/languages/typescript.md`.
- **Effort**: L (once). **Expected**: this port: hours of agent work and ≈40 tool calls → 0, and
  the riskiest code (a hand-written regex engine) replaced by a tested one. Every TS port that
  touches strings, numbers, dates or regexes (Prettier, ESLint, vercel/ms, Fuse.js, maskito: all of
  them) re-derives part of this today. Multiplier ≥10x on the "port the semantics" phase.

### I13. Pin and record the environment the original ran in
- **Final outcome (04:18:23, `add19d88`)**: "It is not identical everywhere: dates only match under
  `TZ=UTC` … In any other time zone, the four date parse and stringify functions give different results
  than Maskito, and nothing refuses the call." The port's claim of 100% identity holds only for the
  environment the recording silently assumed; this idea, plus a generated runtime check (the port
  refuses or warns when the process TZ differs from the recorded one), would make that explicit.
- **Observed** (23:20:59, `3d57661f`): the agent probed by hand `Intl.NumberFormat().resolvedOptions().locale`
  and the time zone → "en-US UTC", and `jdate.rs` is written for "local time = UTC" because "the
  recordings were made" that way. `grep -n 'TZ\|timezone\|node_version\|LANG' src/recording.rs
  src/harness.rs` finds nothing: the recording does not say under which TZ, locale or Node/V8
  version it was made (F1 covers the Node version for `npm ci`).
- **Proposal**: `record` runs the driver with `TZ` and `LANG` pinned (default `UTC`, `en-US`,
  overridable), writes them and `process.versions.{node,v8,icu}` into `recorded-from.json`, and
  `diff`/`gate` refuse a run under a different setting.
- **Where**: `src/harness.rs`, `src/recording.rs`. **Effort**: S. **Expected**: removes a class of
  "passes here, fails on CI" for every Date/Intl port, and a probe step per port.

### I14. A port-time oracle: `python-anything probe 'expr' --over inputs`
- **Observed**: four hand-written probe scripts against Node in 20 minutes (`99ca1bad` Intl years,
  `0df76c8b` regex edge cases, `ce589713` regress vs V8 on 86 patterns, `3d57661f` locale/number
  facts), each a heredoc plus `node`.
- **Proposal**: `python-anything probe <crate> --js 'new RegExp(p, f).exec(s)' --inputs probes.jsonl`
  runs an expression in the same Node the recording used and prints a table; with `--rust` it runs
  the same inputs through a Rust closure in the crate and prints only disagreements. It is the
  differential loop the agent built three times, as a command.
- **Where**: `src/harness.rs` (driver), new `src/probe.rs`. **Effort**: M. **Expected**: each probe
  from a hand-written script to one call; the probe inputs become regression cases for free.

### I15. `record` should report how good its cases are, and mine the tests for values
- **Observed** (23:16:04, `5c9ef4e4`): "Recorded 2630 cases (946 threw)" (36% errors). A sample
  `transform` case (`412bbfac`): `"params":{"min":{"$num":"NaN"},"max":{"$bigint":"-9007199254740993"},
  "decimalSeparator":"abc", ... "thousandSeparator":"ΣΊΣΥΦΟΣ", "prefix":"a😀b😀c", ...}` with
  value `"HELLO"` → `"ok":""`. Many generated params are values no caller would pass, so the
  error paths (regex construction from separators) dominate and the main paths are thin. `record`
  already collects V8 coverage (`.python-anything/coverage/coverage-*.json`, 220–350 KB, `3b9ebc49`).
- **Proposal**: (a) after recording, print per function: % threw, % empty/identical outputs,
  distinct outputs, and line coverage of the original reached (from the coverage files it already
  writes), with the least-covered files named; (b) seed the generator's string/number pools with
  the literals found in the project's spec files (maskito's specs are full of `'1 234,56'`,
  `'dd/mm/yyyy'`, `'+7 (912)'`); (c) for a string-literal union like `DateMode` the generator already
  uses the literals (`string_literals` in `harness.rs`) — say so in the output.
- **Where**: `src/harness.rs`, `src/recording.rs`, `src/from_tests.rs` (spec parsing).
- **Effort**: S for (a), M for (b). **Expected**: the agent sees in one line that the recording is
  36% errors and where coverage is missing, instead of discovering it at `diff` time; mined literals
  turn "random" cases into realistic ones at no agent cost. Applies to every port.

### I16. Smooth steps worth keeping (and advertising)
- `record` of 16,256 cases in 1.9 s and `diff` of them in 0.6 s (`5997b9f0`, `e9c4a228`); the diff
  output groups mismatches by kind and hash ("9 distinct differences in 937 cases", one line each
  with a count) and marks the first differing character ("Range ⟨o⟩ut of order" vs "Range
  ⟨v⟩alues reversed"). This is the best part of the loop seen so far: the agent went from 2,630 to
  16,256 cases and read the result in one screen.
- `bridge` took 1 s and produced 12 bindings with nothing kept in TS (`efc9ced0`), including a
  batch class from `--batch transform:value`.
- `record` ran 2,630 cases in ≈0.7–1 s (`86fd39cb` timing, `5c9ef4e4`).
- The agent fixed a python-anything bug with a regression test it saw fail without the fix
  (`7a0b547b` → "FAILED" with the fix reverted). The repository's pitfall discipline transferred.
- **Idea**: put a "time per step on a real library" line in the skill (bridge ≈1 s, record ≈1 s per
  thousands of cases, analyze 0.1 s) so agents stop polling and parallelise around the slow steps
  (building python-anything, `cargo build` of the crate).

### I17. Errors that name what failed
- **Observed**: `record` printed only `error: unexpected end of hex escape at line 1 column 482`
  (`86fd39cb`); finding which file and which value cost ≈6 calls and 4 minutes (`545f81e9`,
  `9ceb78c8`, `8dacf074`, `0d9002c9`) before the fix itself.
- **Proposal**: every JSON read in the recorder wraps its error with the file, line and function
  (`anyhow::Context`), and for a driver line the case's function and argument preview. A cheap
  general rule: no serde error reaches the user without a path. Also a regression for this case is
  now in the agent's branch (struggle side: see the struggle log).
- **Where**: `src/harness.rs`, `src/recording.rs`. **Effort**: S. **Expected**: 4 minutes → seconds
  for the next encoding bug, in any language.

### I18. Context is the scarcest resource: the session compacted after 19 minutes
- **Observed**: compactions at 23:07:14 (`6f7e951d`), 23:30:46 (`4ee94d39`), 23:45:07
  (`dd5586d4`, possibly the subagent) 23:52:49 (`681a4c8b`), 00:12:18 (`a871a6d2`, the subagent's) and 00:21:16 (`a912206c`): six in
  93 minutes, some of them the regex subagent's. After the first one, afterwards
  the agent re-read maskito's core, kit and its own adapter (`bc01cff6`…`ecf6f9ed`, ≈12 calls) and
  again python-anything internals (`9f16ef67`…`ff387deb`). Before it, the context was filled by
  `cat` of source folders (I6), python-anything source (I7) and, after it, V8 sources (I12).
- **Proposal**: treat agent context as a budget in the product: `brief` (I6) for the original,
  `js-compat` (I12) so nobody reads V8, a `python-anything explain <topic>` (wire types, generators,
  markers) answering from the docs in ≤2 KB instead of the agent reading `src/codegen.rs`, and a
  per-crate `NOTES.md` the agent writes once (domain decisions, pinned facts) that survives a
  compaction — the compaction summary at 23:07 carried exactly that kind of list.
- **Effort**: M overall. **Expected**: fewer compactions per port (one per ≈20 min today), each of
  which costs a re-reading pass of ≈10–20 calls.

### I19. UTF-16 strings across the bridge as a mode
- **Status (observed 00:47–00:56)**: the porting agent extended the batch generator to `Vec<u16>`
  results itself, with tests and doc changes, which also brought mimalloc back. The general
  `--strings utf16` mode for parameters is still open.
- **Observed**: the agent checked whether napi's `Utf16String` can carry parameters (`60c8afc1`,
  `647f44f5`), how `Wire::Units` is used (`fda65969`: only a `Vec<u16>` *return* maps to it) and
  whether batches handle UTF-16 (`85f954c0`). maskito indexes everything in UTF-16 units and
  `jstr.rs` keeps every string as `Vec<u16>`.
- **Proposal**: `bridge --strings utf16` (or automatic when the risks scan finds offset/slice use,
  as here: "String offsets and slicing" was flagged in `analyze`): every `string` param and result
  crosses as `Utf16String` with no UTF-8 round trip and no `$utf16` marker, and `port.rs` signatures
  use `&[u16]`/`Vec<u16>` (or `JsString` from I12).
- **Also observed** (00:02:16, `730e5bac`): with `transform` returning `Vec<u16>`, `refresh` failed:
  "error: batch results must be numbers, booleans or strings; `transform` returns `Vec<u16>`"
  (`src/codegen_batch.rs:168`, `RESULTS = ["f64", "i64", "bool", "String"]`). The agent read the
  batch codegen and then removed the batch by editing `python-anything.json` with a Python snippet
  (`a2fef5b3`), keeping a copy "with-batch" to restore later. A UTF-16 port therefore loses the
  batch class, the one feature built for speed.
- **Proposal (addition)**: batch results of `Vec<u16>` (as one `Uint16Array` plus offsets, the way
  `JOINED_*` handles strings) and of JSON values; and `refresh --drop-batch <fn>` / `--batch` so
  nobody edits the manifest by hand.
- **Where**: `src/codegen.rs`, `src/codegen_batch.rs`. **Effort**: M. **Expected**: removes a
  transcoding per call and per string (relevant at µs-per-keystroke budgets) and a design decision
  from every UTF-16-sensitive port.

### I20. Record a TS unit that uses tsconfig path aliases without bundling by hand
- **Observed** (23:04:37, `6dc767f3`): "Node can't run the TS directly (path aliases), so I'll bundle
  the adapter with esbuild and record from the bundle" → `record --module .../dist/maskito.mjs`.
  `src/ts/tsconfig.rs` exists; the recorder's loader (`harness.rs`, `sourceCandidates`) resolves
  relative files.
- **Proposal**: the record/diff driver resolves `compilerOptions.paths` through `ts/tsconfig.rs`
  (or bundles with esbuild itself when it is in `node_modules`), and the bundle is rebuilt when
  the sources change so the recording's fingerprint follows the TS, not a stale `.mjs`.
- **Where**: `src/harness.rs` (loader), `src/ts/tsconfig.rs`. **Effort**: S–M. **Expected**: one
  manual step and one staleness risk fewer in every monorepo port (all Nx/Angular-style repos use
  path aliases).

### I21. Let the port's domain be declared, and show what each choice costs
- **Observed**: the adapter accepts `RegexSpec {source, flags}` from callers ("a pattern of fixed
  characters and regex sources"), and `gate`'s held-out step draws fresh values for every declared
  type. After reading the generator a third time (23:34:58–23:36:25) the agent concluded (`6d68be7d`):
  "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex
  sources, so the port must match V8 on all of those." From then on the session probes V8's limits
  ("65535 captures", "Stack overflow" at 20,000 nested groups, `a?{4000000}` → "Maximum call stack
  size exceeded") and ports V8's regex parser line by line. maskito's own kit builds its regexes
  from a handful of templates plus the user's separators; what its users write in a `mask` regex is
  a different, much larger domain.
- **What exists**: `fuzz --generator <command>` replaces the built-in generator
  (`src/main.rs:312`, `src/fuzz.rs:650`) — but `gate`'s held-out step has no such option
  (`grep generator src/gate.rs` finds nothing), and neither the skill nor `typescript.md` mentions
  `--generator`. The pitfall entry on held-out inputs says they are drawn by `conforms` against the
  declared TypeScript types, so the only lever today is the TS types of the adapter.
- **Proposal**: (a) a domain file next to the crate (`domain.ts` exporting `inDomain(...args)` or
  JSDoc constraints on the adapter's types: `@pattern`, `@maxLength`, `@enum`), honoured by
  `record`, `fuzz` and `gate`'s held-out step alike, with every rejected draw counted and printed so
  narrowing is never silent; (b) `bridge` prints a "domain cost" line per parameter from the risks
  scan: "`mask.source: string` reaches `new RegExp(...)`: the port must reproduce V8's RegExp parser
  and its errors for every string; narrow it or accept that". The choice stays the user's; the tool
  makes it visible before an hour is spent.
- **Where**: `src/fuzz.rs` (`conforms`), `src/gate.rs`, `src/harness.rs` (generation), `src/bridge.rs`,
  `src/risks.rs`. **Effort**: M.
- **Expected**: the single largest scope multiplier seen so far. With a domain of "regexes maskito
  itself builds plus a listed set of user masks" the regex work is `regress` plus a few traps; with
  "any string" it is a V8 parser port. Orders of magnitude in effort, decided in one line.

### I22. Diff one function at a time, from the first minute
- **Observed**: one hour in, ≈2,000+ lines of port written across `core.rs`, `kutil.rs`, `kproc.rs`,
  `ktime.rs`, `kdate.rs`, `jstr.rs`, `jnum.rs`, `jdate.rs`, `rx.rs`, `jsv.rs`, and not one `diff`
  run (`06de07b8`: "1983 total" at 23:31, before kproc/ktime/kdate). The CLI's `diff` has no option to
  pick functions (`src/main.rs` `Diff`: `--module`, `--ignore-key-order`, `--float-tolerance`,
  `--shapes`, `--json`, `--node-arg`), and a crate with `unimplemented!` in other functions still has
  to build.
- **Proposal**: `diff --fn parseNumber` (and `--fn 'transform:kind=number'` to filter cases by an
  argument path), printing "parseNumber 229/229, others not ported" — so the agent ports
  `parseNumber`/`stringifyNumber` first (small, no regex) and gets a green signal in minutes, then
  grows. The skill would say: port leaves first, diff each.
- **Also observed**: lacking it, the agent wrote `cmp.cjs` ("Runs the recorded cases of one function
  through the port and prints the first mismatches", `8d666a11`) with an env switch to skip regex
  message cases (`758686e4`).
- **Where**: `src/main.rs`, `src/harness.rs` (diff driver filters `cases.jsonl`). **Effort**: S.
- **Expected**: the first correctness signal moves from "after the whole port" to minutes after
  starting; bugs are found while the code is fresh, not after two compactions.

### I23. Decode the bridge's markers in generated code, not by hand
- **Observed** (23:32:43–23:40:03): the agent read `index.cjs` and `js.rs` to learn the markers and
  wrote `port/jsv.rs`: "decodes the bridge's JSON markers into JS values with key order kept, which
  the adapter's checks need" — because the adapter's parameters (`MaskSpec`, a union of six param
  objects with `bigint | number`, `Date`, optional fields) arrive as JSON with `$bigint`, `$date`,
  `$num`, `$undefined` markers.
- **Proposal**: `bridge` generates Rust types for the adapter's declared TS types (a `MaskSpec`
  enum tagged by `kind`, `NumberParams` with `Option<JsNumeric>`, `Option<JsDate>`) with serde
  impls that read the markers, and the validation the adapter does (`required`, `oneOf`) becomes
  serde errors with V8-identical messages where the adapter throws them. `port.rs` signatures then
  take `MaskSpec`, not `serde_json::Value`.
- **Where**: `src/codegen.rs`, `src/ts/shape.rs` (it already parses the shapes). **Effort**: M.
- **Expected**: removes a hand-written decoding layer in every port with structured parameters; one
  less place where port and recorder can disagree.

### I24. Census what the original really builds at run time (regexes, dates, number formats)
- **Observed** (00:09:11, `2385a532`, by the regex subagent): a hand-written extractor over maskito's
  sources: "maskito: 254 files, 129 regex occurrences, 482 distinct patterns (with 39 dynamic
  constructors filled in)", the dynamic ones listed with their template
  (`String.raw\`^(\\D+)?${escapeRegExp(decimalSeparator)}\``, ...). On that corpus the new engine
  gave "9640 cases, 0 differ"; on 20,000 random patterns "45 differ", e.g. a pattern with the `u`
  flag that maskito never builds. This is the measurement I21 asks the tool to make.
- **Proposal**: while `record` (and `record --from-tests`) runs the original, wrap `RegExp`,
  `Intl.*`, `Date` and `Number.prototype.toLocaleString` and write a census next to the cases:
  every distinct regex source+flags constructed, every `Intl` locale/options, every Date
  constructor form, with counts and the call site. `analyze`'s risk lines ("Regex features the
  `regex` crate lacks x8") then become facts ("482 patterns built; 0 use lookbehind; 2 use `i`").
  The census is also the test corpus for I12's crate.
- **Where**: `src/harness.rs` (driver prelude), `src/recording.rs`, `src/risks.rs`. **Effort**: M.
- **Expected**: the scope question "which regex features must the port support" answered by one
  `record` instead of an extractor script and an hour of V8 reading; the risk scan moves from
  "may" to "does".

### I25. python-anything's loop, for the port's own helpers
- **Observed** (00:06:06–00:10:20): the subagent rebuilt python-anything's core loop for a helper
  crate: a case generator with `random`, `fixed` and `maskito` modes (`oracle/gen.js`), a Node
  evaluator with UTF-16-safe strings (`oracle/node_eval.js`), a Rust runner (`examples/oracle.rs`)
  and a parallel chunked comparator that bisects timeouts (`oracle/diff.js`). It works well (30,000
  cases in ≈5 s), and it is a second, private copy of `record`/`diff`/`fuzz` without the
  recording, the gate, or the pitfalls this repository has collected.
- **Proposal**: `python-anything bridge --expr 'new RegExp(p, f).exec(s)' --name jsre-exec` (or a
  `helpers` section in `python-anything.json`): a JS *expression* with typed parameters becomes a
  recordable unit whose port is a Rust function in a library crate, so `record`, `fuzz`, `diff` and
  `gate` apply to a helper that is not an export of the original. Together with I14's `probe`
  this covers every differential test this session wrote by hand.
- **Where**: `src/bridge.rs`, `src/harness.rs`, `src/fuzz.rs`. **Effort**: M.
- **Expected**: the substrate (regex, numbers, dates) gets the same held-out and cheat-guard
  checks as the port; one harness instead of one per helper. Frequency: every port that writes a
  substrate (Prettier's printer, ESLint rules, maskito).
- **Performance note (observed)**: `jsre` measured "47.3 ns per exec" for `/^\d{2}\/\d{2}$/` and
  "790.7 ns per call" for the thousands-separator `replace` (`0a9c00a1`), against 7–108 µs per
  `maskitoTransform` call in JS (I5): the regex layer will not be the bottleneck; the binding
  crossing and option construction (I8) will.

### I26. `diff` with a per-case watchdog, and engine limits as their own category
- **Status (observed 00:56–01:08)**: the porting agent implemented the watchdog part in
  python-anything itself, with the test `diff_stops_a_port_that_loops_on_one_case_and_names_it`
  (`3ebe83b1`: "Red then green"). The engine-limit category is still open.
- **Observed**: the first `diff` (00:03:18) never returned; the tool call hit its 600 s limit
  (`32272205`) and the agent concluded (`9957402a`): "`diff` has no per-case timeout or progress for
  in-process calls". It then wrote `findhang.cjs` to find the case by running them one by one. The
  hanging case's recorded answer is `"error":"Maximum call stack size exceeded","error_type":"RangeError"`
  (`0b2a2ce2`): the original recursed without end on a generated `timeSegmentMaxValues.hours: -1`.
  `record` has a watchdog (`case_timeout`, `PYTHON_ANYTHING_CASE_TIMEOUT`, 10 s, used by
  `record_cases` in `src/harness.rs` and by `fuzz` at `src/fuzz.rs:470`); a grep finds no use of it
  on the diff path.
- **Proposal**: (a) `diff` runs the port under the same watchdog, writes progress, and on a timeout
  names the case (function, hash, arguments preview) and goes on with the rest, as `record` does;
  (b) `record` classifies "Maximum call stack size exceeded", "Invalid string length" and
  out-of-memory errors as **engine limits**, kept in the recording but reported in their own line,
  so the port decides deliberately whether to mimic them (here it did, by detecting the cycle),
  instead of meeting them as a hang.
- **Where**: `src/harness.rs` (diff driver), `src/recording.rs`. **Effort**: S–M.
- **Expected**: a 10-minute hang plus a hand-written bisect script becomes a one-line report;
  every port with recursion or loops over generated inputs benefits.

### I27. The recording should say how it was made, and `record` should be able to repeat it
- **Observed**: after several compactions the agent did not remember how it had recorded; it
  grepped its own transcript file for `python-anything record` command lines (`0fa2c18c`, `430ba0a4`).
  `recorded-from.json` holds the unit, fingerprint, `loosened` settings and counts (`2aad2766`), but
  not the `--module`, `--inputs` file, `--count` or environment the run used.
- **Proposal**: write the full invocation (arguments, inputs files with hashes, `TZ`, Node version:
  see I13) into `recorded-from.json`, and make `python-anything record <crate> --again` repeat it,
  regenerating the inputs file when it came from a command (`--inputs-from 'node curated-inputs.mjs'`).
- **Where**: `src/recording.rs`, `src/main.rs`. **Effort**: S.
- **Expected**: no transcript archaeology after a compaction; any later session or CI job can
  rebuild the recording exactly.

### I28. Glue that is proven before the port exists
- **Observed** (00:18:23–00:18:49): 739 of 1,439 `parseNumberBigint` cases and 99 `parseDate` cases
  failed with "`return $.$bigint (missing key)`"; the agent's own comparer printed
  `parseNumberBigint("0", {}) want 0n got {"$bigint":"0"}`: the generated binary wire returned the
  marker object instead of decoding it. That is a python-anything glue bug, found only because the port
  was finished enough to return bigints (the struggle log covers the bug itself).
- **Proposal**: `bridge` (and `refresh`) generate an **echo self-test**: for each export's declared
  return type, a throwaway port that returns values decoded from recorded results, built and diffed
  automatically (`python-anything build --echo`), so every glue path (JSON wire, binary wire, batch,
  each marker) is proven on the real recording before a line of the port is written.
- **Where**: `src/codegen.rs`, `src/harness.rs`, `src/selftest.rs`. **Effort**: M.
- **Expected**: glue bugs surface in the first minute instead of after an hour of porting, and are
  never mistaken for port bugs.

### I29. `bench` that explains itself: crossing vs port, allocations, hot spots
- **Observed**: `bench` gave one number per function "crossing included" and generic advice ("Port a
  bigger unit, … so one call does more work"). To learn *why* `parseDate` was 4.6x slower the agent
  wrote three tools by hand in seven minutes: `micro.mjs` (per call shape, both sides),
  `examples/prof.rs` (the port without the crossing: "parseDate 1855 ns"), and callgrind runs
  ("malloc and free are 37%"; for `parseDate` "26% … `format!`, 15% … validating params"). The
  conclusion contradicted the advice: "The crossing path is reasonable; the port's own work
  dominates."
- **Proposal**: `bench --explain` (or by default for a function that loses): (a) time the port alone
  through the crate's `rlib` on the recorded inputs (a generated example like the agent's), and print
  three columns: original, port alone, crossing = total − port; (b) count allocations per call with a
  counting global allocator in that example; (c) when `valgrind` or `perf` is present, the top 5
  self-cost frames. The advice then follows from the numbers ("port alone 1.9 µs vs original 1.05 µs:
  the port is slower than the JS; 37% of it is malloc/free" rather than "port a bigger unit").
- **Where**: the bench code (`src/harness.rs` bench driver), `src/profile.rs` (already wraps
  profilers for originals). **Effort**: M.
- **Expected**: the seven-minute manual investigation becomes one command whose advice is correct
  for this case; every "Rust is slower" result (the pitfalls already list several) gets explained
  the same way.

### I30. Fair and fast by default: quiet-machine check and an allocator for every port
- **Observed**: the first `bench` ran with "load average: 4.77" on 4 cores while the regex
  subagent's fuzz run was busy (`d8792284`); docs/pitfalls.md says "Run `bench` on a quiet machine,
  run it twice". And mimalloc comes only with batches (`src/bridge.rs` Allocator, DECISIONS S12), so
  the per-call port ran on the system allocator, 37% of its time in malloc/free; adding mimalloc by
  hand gave 15–20% (`73a64144`).
- **Proposal**: `bench` reads the load average (and CPU frequency governor where available), prints
  it with the result, and refuses to print a speedup headline above a threshold unless
  `--busy-ok`; it runs twice and reports the spread. Separately, `bridge` installs the chosen
  allocator for every napi/PyO3 crate (or `bench --explain` suggests it when allocation share is
  high), not only for crates with batches.
- **Where**: bench code, `src/bridge.rs`, `src/codegen.rs`. **Effort**: S.
- **Expected**: numbers that can be published without a second run; 15–20% per call for free on
  allocation-heavy ports.

### I31. Let a port depend on a verified helper crate instead of vendoring it
- **Observed** (00:33:58, `b10623bb`): "jsre is self-contained with flat `super::` paths, so it can be
  vendored as a module (a path dependency would be refused by the cheat guard)". The pitfall entry on
  the cheat guard lists "a path dependency" among what it refuses, for good reason: a port could hide
  the recorded table in another crate. The result is a copy of the whole engine inside the port's
  `src/port/jsre/`, out of sync with `/home/user/work/jsre` and its differential harness the moment
  either changes.
- **Proposal**: a path or git dependency is allowed when it is itself a python-anything crate with a
  passing gate (its own recording, held-out check and cheat guard, as I25 would give `jsre`) whose
  fingerprint is pinned in the port's manifest; anything else stays refused. `gate` then prints
  "depends on jsre (gated, 200,000 cases)" instead of scanning a vendored copy.
- **Where**: `src/gate.rs` (cheat guard), `src/bridge.rs` (manifest). **Effort**: M.
- **Expected**: reusable verified substrate (I12) becomes possible at all; today every port must
  copy it.

### I32. After "identical", a guided speed phase: count what the original's algorithm does per call
- **Observed**: once the port matched every case, the work became speed: 69 regex executions per
  number `transform` (`760eb482`: "transformNumber: 69001 regex calls over 1000 warmup calls", the
  most frequent being `exec /^[\,\б\ю\.]/` on an empty string, 522 times), many on empty or short
  strings, inherited from maskito's algorithm, which the port mirrors faithfully. The agent
  instrumented its regex wrapper by hand to get the count and used callgrind instruction counts
  because wall-clock was too noisy (`1b72f717`).
- **Proposal**: `python-anything bench --counts`: a generated build of the port with counters on the
  substrate calls (regex compile/exec, allocations, string conversions) per recorded call, printed
  next to the timing ("transform: 69 regex execs, 41 on inputs of at most 1 unit; 6 regex compiles").
  With the recording as the safety net, the skill can then say plainly: once `diff` is N/N, rewrite
  the hottest regex calls as scanners and keep `diff` green. The recording makes an algorithmic
  rewrite safe, which is the step that turns "2.9x" into "30x".
- **Outcome (observed 02:40)**: on a quiet machine the finished port runs the number mask 7.95x
  faster per call and 32x faster through the batch class, but the phone (pattern) mask at 0.46x and
  `parseDate` at 0.61x, where "the port itself is slower" (6.6 µs vs 4.5 µs end to end in JS) with a
  quarter of the time in malloc/free. The pattern of the whole port: where maskito's JS does much
  work per call, the faithful port wins; where JS does little, a faithful port of its algorithm
  over a UTF-16 substrate loses. That is the case for a guided algorithmic speed phase after N/N.
- **Where**: bench code, `src/codegen.rs` (counting feature), skill text. **Effort**: M.
- **Expected**: the speed phase starts from a ranked list instead of three hand-made profilers;
  instruction counts give stable numbers on a busy machine.

### I33. The improvements a port forces should flow back without stalling the port
- **Observed**: in this session the porting agent changed python-anything five times for what maskito
  exposed: the recorder's lone-surrogate messages (23:09), the wire's markers in both directions
  (00:22, 00:35), UTF-16 batch results (00:47–00:56), and the `diff` watchdog (00:56–01:08), each with
  a test checked red, plus pitfall and STATUS entries. That is the repository's discipline working,
  and it is also about 45 minutes of the session spent outside the port, with the CLI rebuilt in
  release mode five times (1:47 to 2:59 each).
- **Proposal**: (a) a faster CLI build for this loop (a `dev-opt` profile with `opt-level=1`, or the
  skill saying a debug build is enough for `refresh`/`diff`); (b) `python-anything report-gap`, which
  writes the minimal failing case (crate, case, command, output) as an issue draft, so a porting
  agent can hand the fix to a separate session instead of interrupting the port; (c) count such gaps
  per real-world port in `docs/real-world.md` as a quality metric of the tool.
- **Where**: `Cargo.toml` profiles, a small new command, docs. **Effort**: S–M.
- **Expected**: the port and the tool fix proceed in parallel; the 45 minutes stop blocking the
  port's own progress.

### I34. Fingerprint and size what the recording actually ran, not what an import walker finds
- **Observed**: the first `gate` (01:40:47, `f5ceed53`) failed `size` with "9829 lines of Rust for
  462 lines of TypeScript/JavaScript (21.3x)": 462 lines is the adapter alone; the maskito code it
  calls is reached through tsconfig path aliases (`@maskito/core`, `@maskito/kit`) that
  `gate::with_local_imports` does not follow. The same walker decides which files
  `recorded-from.json` fingerprints (`src/recording.rs:272`), so (agent's task note, `e607698e`)
  "@maskito/* alias imports are not counted (size fails, fingerprint misses them)": a change to
  maskito's own sources would not have made the recording stale. Pitfalls already record two
  earlier gaps of this check ("`gate` kept passing after the recording it checks was deleted", "A
  check that could not run counted as a pass").
- **Proposal**: `record` already collects V8 coverage of the original
  (`.python-anything/coverage/coverage-*.json`, seen at 23:05). Use it as the ground truth: the set of
  files with at least one executed function during `record` is what the fingerprint covers and what
  `size` compares against (lines reached, not lines imported). An import walker can then only add
  files, never be the only source. A file reached at run time but missing from the walker's list is
  printed as a warning, which would have caught the alias gap on the first `record`.
- **Status (observed 01:48–01:58)**: the agent rewrote the walker (canonical paths, tsconfig `paths`,
  workspace packages) with tests and planted mutants; the fingerprint went from 1 to 176 files and
  the recording stayed byte-identical. The coverage-as-ground-truth part is still open, and so is
  the message: the agent noted that "an agent cannot tell from the size failure that the source
  count is wrong", so `size` should print what it counted (files, lines, how each was reached).
- **Where**: `src/recording.rs` (fingerprint), `src/gate.rs` (`size_check`, `with_local_imports`),
  `src/harness.rs` (coverage). **Effort**: M.
- **Expected**: the staleness guarantee holds for monorepos, aliases, re-exports and bundlers
  alike, without per-resolver fixes; `size` becomes a meaningful ratio (Rust lines vs original lines
  actually exercised). Applies to every TS port with a tsconfig `paths` map or workspace packages.

### I35. Know which test failures are this machine's, once
- **Observed**: the agent separated environment failures from its own changes four times (01:34,
  01:40, 02:10, 02:17), each by rerunning tests on the base commit in a separate worktree and target
  folder: running as root makes read-only-folder tests pass writes (`a_failed_write_puts_back…`,
  `a_failed_put_back…`, `a_publish_that_fails…`), and the Java CLI tests fail under load but pass
  alone in 60 s. A full `cargo test` here takes many minutes (`tests/app.rs` alone "finished in
  228.70s"). It ended up making the root-sensitive tests skip with a message, which is the right
  fix for three of them.
- **Proposal**: `scripts/test-against-base.sh` (or an `xtask`): run the suite once on the merge base
  into a cached result file keyed by commit and machine, and print only failures that are new
  relative to it; plus a `doctor` line for environment traits tests depend on (running as root,
  `LANG` unset, core count, Java present). The skip-as-root pattern goes into CONTRIBUTING.
- **Where**: `scripts/`, `src/doctor.rs`, CONTRIBUTING.md. **Effort**: S.
- **Expected**: one base run per session instead of four ad-hoc comparisons; tens of minutes saved
  in every session that changes python-anything itself, which real-world ports keep doing (I33).

### I36. Generate the repeated docs from one source
- **Observed** (02:19:39, `d5940691`): "Checking the Languages table, which lists verified projects in
  all 27 READMEs, so Maskito can be added consistently"; the same row also lives in `docs/STATUS.md`
  and `docs/real-world.md`. Earlier pitfalls record the cost of this duplication ("A new translation
  was listed right after English", "docs: fix stale … lines in README translations" in the git log the
  agent read at 22:48).
- **Proposal**: a small data file (verified projects per language, with date and result) from which
  the Languages table of every README, the STATUS rows and the real-world index are generated and
  checked in CI, the way `docs/tools.md` is generated from the tool list (`UPDATE_TOOLS_DOC=1`).
- **Where**: a data file under `docs/`, a test like `tests/tools.rs`. **Effort**: S.
- **Expected**: adding a verified project becomes one line instead of 27+ edits; no translation
  drifts.

### I37. Every verdict states its denominator: compared of available, and why the rest were not
- **Observed** (02:49:26, `03370804`): `gate` printed "batch Batch TransformIndex (transform): 80/80 cases
  match across 1 group" for a batch whose check had skipped 3,267 of 3,347 recorded `transform` cases
  (every case with a result, since the expected `Vec<u16>` could not be read from a JSON string), so
  only the 80 error cases were compared. The pitfalls file already names this family twice ("A check
  that could not run counted as a pass", "Known differences … turned failures into matches without a
  word"). It was found by a separate read-only review agent, not by any check, and only because the
  porting agent chose to start one.
- **Proposal**: (a) a rule for every count python-anything prints: `matched/compared of available`, with
  each skipped group named and counted ("80/80 compared of 3,347 recorded; 3,267 left out: result type
  `Vec<u16>` not readable from a JSON string"), and a verdict that fails when compared/available is below
  a threshold unless accepted by name, as known-diffs are; (b) a selftest row that plants a batch whose
  results are unreadable and expects `gate` to refuse it; (c) the skill tells the agent to run an
  independent review of python-anything changes made during a port (it worked here).
- **Status (observed 02:51–03:06)**: the agent added a left-out count and test for this one path
  (`cases_the_batch_types_cannot_hold_are_counted_and_named`); the batch line now reads "3347/3347
  cases match across 231 groups". The same review produced at least five more real findings in the
  agent's own python-anything changes (#2–#9, all fixed by 03:26), all fixed with red-then-green tests: strong
  evidence for (c), an independent review as a standard step after a port changes the tool. The
  general rule (a) is still open.
- **Where**: `src/batch_check.rs`, `src/gate.rs`, `src/harness.rs` (diff summary), `src/selftest.rs`,
  `skills/python-anything/SKILL.md`. **Effort**: S–M.
- **Expected**: a silent hole in a trust check becomes a visible line on the first run; the class of
  bug that produced three pitfalls entries and this finding is closed by construction.

## 3. Moonshots

1. **Processor-level differential porting.** maskito is a pipeline of small pure processors
   (`({elementState, data}) => {elementState, data}`), ≈50 of them across kit. If python-anything
   recorded *each processor's* inputs and outputs while the project's Jest suite runs (instrumenting
   the pipeline, not just the public seam), every processor would become a separately diffable unit
   with hundreds of real cases. Then N agents could port N processors in parallel, each with its own
   `diff`, and the composition is checked by the seam recording. What must be true: a way to wrap
   functions returned by factories (closures) during `--from-tests`; a serialisable `elementState`
   (it is: `{value, selection}`). First step: `record --from-tests --wrap-returned createXPreprocessor`
   on one kit processor.
2. **Library port from its test suite, end to end.** `python-anything port-library <repo> --package
   @maskito/kit`: published-package scoping (I1) → seam discovery (I2) → generated adapters (I3) →
   recording through the seam from Jest (I4) → briefs per SCC (I6) → agents per unit in parallel →
   compile-once bindings (I8) → one gate. What must be true: I1–I4 exist. First step: I1 + I2 as an
   `analyze --seams` section, checked on maskito, Fuse.js and json-server, whose adapters are known.
3. **A JS-exact standard library for ports (`js-compat`, I12), differential-tested against V8 in
   CI.** The single largest block of work in this port so far is not maskito: it is re-creating
   V8's RegExp, Number printing, Date and UTF-16 strings. If python-anything owned that once, every TS
   port's "semantics" phase shrinks to calls into a tested crate, and the recorder's own
   traps (`REGEX_TRAPS`, number ties, lone surrogates) become that crate's test suite. What must be
   true: a crate API that reads like JS (`s.replace(&re, "$1")`), and CI with Node. First step:
   extract the generated `js.rs` helpers into the crate, add `regress` with V8's case folding for
   non-unicode `i`, and run the agent's 86-pattern probe as its first test.
4. **A port loop that stays inside one context window.** Sixteen compactions in under six hours,
   each followed by re-reading source, python-anything internals and V8: the biggest hidden cost of this
   session. If every step answered in a few KB (`brief` I6, `explain` I18, a typed adapter I3/I23, a
   `js-compat` crate I12 so nobody reads V8, `diff --fn` I22 so nobody writes compare scripts), a port
   of this size could fit in one or two context windows. What must be true: every command's output is
   sized for an agent by default, with the full detail in a file. First step: measure bytes of tool
   output per command on this transcript and cap the five largest.
5. **Rust core, JS shell for DOM libraries.** Many UI libraries are a DOM event shell around a pure
   state machine. A mode that keeps the event wiring in JS and ports the state machine with a
   compile-once handle, built to wasm for browsers and napi for benchmarking, would make the whole
   category portable. First step: classify exports that touch `HTMLElement`/`document` as "shell"
   in `analyze` and draw the line between shell and core.

## 4. Final top 10

Score ≈ (multiplier × how often real ports hit it) / effort, judged on the whole session. Each
entry names the evidence that put it there.

| Rank | Idea | Effort | Why it ranks here |
|---:|---|:-:|---|
| 1 | **I12 `js-compat` crate + I31 verified path dependencies** | L + M | The single largest block of work was re-creating V8: a regex engine (≈1.5 h of a subagent, 657,180 differential cases), ≈1,500 lines of string/number/`Date` substrate by hand, and the last 93 failing cases closed only when the engine landed. Every TS port needs part of this, and today it can only be copied into each port, because `gate` refuses path dependencies. |
| 2 | **I21 declared domain with a visible cost** | M | One adapter choice (accept any regex source) turned "use `regress`" into "port V8's parser", and the final report's remaining differences are all in that domain (modifier groups, multi-million-unit inputs, 6,000 alternatives). A one-line cost note at `bridge` time, and a domain `gate` honours, would have let a person choose before the hour was spent. |
| 3 | **I8 compile-once handles, incl. a typed `Date` on the wire** | M | Both rows where the final port loses are measured to be exactly this: the phone mask rebuilds its 17-element mask per call (4.4 µs vs 0.63 µs per item when shared), and each `Date` costs ≈1.5 µs to cross as marked JSON (`parseDate` 1.2 µs alone, 3.3–3.5 µs through the bridge). |
| 4 | **I37 every verdict states compared-of-available (+ I28 glue self-test)** | S–M | "batch 80/80" hid 3,267 skipped cases; the marker bug hid 838 failing cases until an hour into porting. Found by an independent review, not by a check. This is the third occurrence of the "silent pass" family in pitfalls; closing it by rule is cheap. |
| 5 | **I29 `bench --explain` + I32 per-call counts** | M | The first `bench` advice ("port a bigger unit") was wrong for this case; it took hand-made `micro.mjs`, `examples/prof.rs`, callgrind and a regex-call counter to find the real causes. After N/N, a guided speed pass took the one-core phone batch from 0.78x to 1.30x in minutes. |
| 6 | **I18 context budget (with I6 brief, I27 repeatable recording)** | M | Sixteen compactions; after each, ≈10–20 calls of re-reading, and once the agent grepped its own transcript to recover its `record` command. Moonshot 4 is the long-term form. |
| 7 | **I34 fingerprint and size from what the recording ran** | M | The staleness check silently covered 1 file instead of 176, so an edit to maskito would not have made the recording stale; `size` failed a correct port (21.3x) and the only way out was a waiver reserved for a person. Coverage data `record` already collects is the ground truth. |
| 8 | **I22 `diff --fn` + I26 engine-limit category** | S | First `diff` 75 minutes in; two hand-written per-function scripts; a 10-minute hang on a stack-overflow case. The watchdog half of I26 is now done (by the agent); per-function diff and the engine-limit category are not. |
| 9 | **I1 + I2 + I3: plan the published package, find the seam, generate the adapter** | S + M + M | 4 of the first 10 `analyze` picks were demo/test code; the real entry point appeared nowhere; ≈30 files were read by hand before a 90-second adapter. Every TS library port so far (Fuse.js, json-server, maskito) needed an adapter. |
| 10 | **I13 pin TZ/locale/runtime in the recording** | S | The final claim of identity holds only under `TZ=UTC`, and nothing tells a caller. Cheapest item that changes a "100% identical" claim from implicit to stated. |

Close behind: I24 (run-time census: the subagent built it by hand to find the 482 patterns maskito
builds), I25 (the record/diff loop for helper crates: a second harness was written for `jsre`), I33
(tool fixes without stalling the port: ≈45 min and five release rebuilds inside the port), I35 (test
failures against a cached base run: four manual base-commit comparisons), I30 (allocator for every
port; quiet-machine check), I19 (UTF-16 parameters; batch results now done), I15 (record quality report:
36% of generated cases threw), I9 (prebuilt binary: 3:22 + several 1:47–2:59 rebuilds), I14, I17, I20,
I23, I36, I4, I5, I6, I7, I10, I11.

**Done during the session by the porting agent** (verify before re-implementing): UTF-16 batch results
(I19, part), `diff` per-case watchdog for TS (I26, part), the import walk through tsconfig paths and
workspace packages for `size` and the fingerprint (I34, walker half), the batch check's left-out count
for this path (I37, one path), lone surrogates in recorded messages and printed text, marker decoding on
the wire in both directions.
