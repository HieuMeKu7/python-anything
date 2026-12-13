# Demos other than eslint-rs and prettier-rs  (audit id A10b)

## Scope and coverage ledger

Everything under `demo/` except `real-world/eslint-rs` and `real-world/prettier-rs` (those are A10a).
Method: read every hand-written `port.rs`, then rebuilt independent oracles in a scratch folder
(`/tmp/claude-0/-home-user-python-anything/3155f14a-830f-5883-9a8b-e7611d724b3a/scratchpad/A10b/`) and ran
the committed cases and fresh random inputs against the real original or a reference. No file in the repo
was changed except this report. No `cargo` was run inside the repo (scratch crates use their own target dirs
and `--offline`).

| Area | Read | Not read / sampled |
| --- | --- | --- |
| `real-world/python-colorsys-rs` | `port.rs` 1-142, `lib.rs` 1-201, `__init__.py` 1-97, README, Cargo.toml, build.rs, `python-anything.json` (head), `cases.jsonl` (all 2,400 re-run, see below) | `pyconv.rs`, `pynum.rs`, `js.rs` (generated helpers) |
| `real-world/go-path-rs` | `port.rs` 1-314, README, Cargo.toml, `lib.rs` 1-80, `go/path.go` 1-60, cases (all 2,642 re-run) | rest of `lib.rs`, `wire.rs` (md5-identical to 21 other generated copies) |
| `real-world/ruby-shellwords-rs` | `port.rs` 1-310, `ruby/shellwords_rs.rb`, README, cases (all 1,617 re-run) | `rbconv.rs`, `lib.rs`, shadow rb |
| `real-world/java-jdk-rs` | `port.rs` 1-216, `original/Jdk.java`, README, cases (aggregated) | `lib.rs`, `wire.rs`, `java/` wrappers |
| `real-world/c-libc-rs` | `port.rs` 1-238, `lib.rs` 1-154, `original/facade.c`, header, README, cases (aggregated), `inputs.jsonl` greps | none |
| `real-world/php-xml-util-rs` | `port.rs` 1-407, facade `xml_util.php`, README, `lib.rs` 1-60, cases (aggregated) | rest of `lib.rs`, `php/xml_util_rs.php`; I did NOT execute the PEAR source (see finding 14) |
| `real-world/csharp-protobuf-rs` | `port.rs` 1-113, `known-diffs.jsonl`, README, `cs/CsharpProtobufRs.cs` 1-40, cases (all 2,941 checked against an independent formula) | rest of the C# wrapper, `lib.rs` |
| `real-world/vercel-ms-rs` | `port.rs` 1-235, `utf16.rs`, `index.cjs` 1-60, `bench_batch.mjs`, README, `recorded-from.json`, cases (aggregated) | `lib.rs`, `wire.rs`, `js.rs`; original not on disk |
| `real-world/fuse-rs` | `port.rs` 1-807, `lib.rs` 1-235, `adapter/relevance.ts`, `fuse.mjs`, `bench.mjs`, README | `wire.rs`, `js.rs`, `index.cjs`; original not on disk |
| `real-world/json-server-rs` | README, `app/src/main.rs`, `app-rs/src/port/server.rs` 1-120, all five `tests/recorded.rs`, `oracle.mjs` 1-60, case counts and categories (514 `.toml`/`.body` pairs, 3,399 unit cases) | `service-rs/port.rs`, `cli.rs`, `db.rs`, `index.rs`, rest of `server.rs`, `json-server-js/src/*` (about 5,000 lines), `tests/node-oracle.json` (820 KB, size only), bench JSON |
| `real-world/ffmpeg-rs` | README, `verify.sh`, `prepare.sh`, wrappers (md5, crc), `mathematics-rs/port.rs` 1-135, `parseutils-rs/port.rs` 1-218, `adler32-rs/port.rs` 1-40, crc `port.rs` 40-142, sha `port.rs` 255-303, murmur3 `port.rs` 100-138, base64 `port.rs` 30-60 and 125-193, Cargo.toml of every crate | `avstring-rs`, `rational-rs`, most of md5/sha/murmur3/adler32 bodies, `lib.rs` of each crate, `bench/`, `scripts/inputs.py` (393 lines) |
| `demo/fuzzy-napi`, `demo/fuzzy-rs` | all of `port.rs`, `lib.rs`, shadow ts, README, `python-anything.json`; the two `cases.jsonl` are byte-identical | `utf16.rs` (identical to x18n-search's) |
| `demo/x18n-search` | `port.rs` 1-398, README, `search.ts`, `race.ts`, `python-anything.json` | `bench.ts`, `lib.rs` |
| `demo/x18n-core` | `port.rs` of contracts, keys, plugins, schema, text, locale (all), project 1-819 (all), README, `smoke/shadow-smoke.ts`; case counts for every unit | `message-tree-rs/port.rs` (282 lines), all `wire.rs`/`js.rs`/`index.cjs`/`shadow/*`, `smoke/bench.mjs` beyond the path lines |
| `demo/x18n-builtins/formats-shared-rs` | `port.rs` 1-305, README | rest |
| `demo/fixtures` (8 crates) | `port.rs` of async, c-checksum, c-text, classes, go-strkit, java-text, python-textkit, ruby-textkit | all generated glue, Java wrappers, shadow files, bench |

Generated files (`lib.rs`, `wire.rs`, `js.rs`, `index.cjs`) were sampled, not read line by line. All `wire.rs`
copies fall into 4 md5 groups (22 files), so they are templates. Case corpora were never read line by line;
they were parsed and checked mechanically (counts, shapes, and re-execution where an oracle existed).

## Summary

- No cheat path found in any demo. No port shells out, embeds an interpreter, links the original C/Java library, or
  contains a table of recorded results. The only tables are the originals' own data (ffmpeg video-size names, Latin-1 entity
  names, Unicode digit zero points). ffmpeg crates have zero dependencies and no `extern` imports; the C `oneshot_*`
  wrappers are used only at recording time.
- Case counts for 11 of the 14 headline numbers are backed by committed `cases.jsonl` and I re-ran most of them against the real
  runtimes (CPython 3.13, Go 1.24.7, Ruby 3.3.6, glibc 2.39, JDK 21): the recordings are genuine.
- Three numbers are NOT backed by committed artifacts: ffmpeg 226,447 (no cases kept, README says so), x18n "7,925" (committed
  `cases.jsonl` hold 9,582), and the per-unit x18n counts (text 1,112 vs 1,250 committed, project 1,298 vs 2,817).
- Two ports are wrong on inputs the recordings missed, with `diff` green: Java `Double.toString` ties (java-jdk-rs,
  about 1.5% of doubles in 2^50..2^51) and glibc hex-float underflow (c-libc-rs, any hex float below about 2^-1023).
- A comparison hole in `src/harness_py.rs:566` (any Rust `TypeError` agrees with any recorded Python error) weakens the Python
  demos' "2,400/2,400"; Java/Ruby/PHP/napi crates compare error types or error-ness only (accepted, M7/L7, but data shows messages
  do differ).
- Soundness evidence I produced: 120,000 random shellsplit/shellescape/shelljoin inputs identical to Ruby; 126,044 ranked queries
  of `FuzzyScoreIndex` identical to `fuzzy_score`; 4M strtol/strtod inputs identical to glibc; 40,000 hash/crc/adler inputs identical to
  hashlib/zlib; 200,000 `av_rescale_rnd` inputs identical to exact arithmetic.

## Findings

### A10b-01 [H1] [MEDIUM] [CONFIRMED] java-jdk-rs `format_double` is wrong on shortest-digit ties; 1,534 recorded cases do not contain one
- Where: `demo/real-world/java-jdk-rs/src/port.rs:130-175` (`format_double`, uses `format!("{x:e}")`).
- What happens: Rust's shortest-digit routine breaks a tie differently from JDK 21's `Double.toString` (closest to the true value,
  ties to even digit). The pitfall "Number formatting picked the wrong digit on ties" (V8/zmij) was fixed for JS but this crate was not
  covered.
- Failing scenario: `formatDouble(0x4315d92be0fd67dd)` (1.5374392481121192e15 +- tie): JDK 21.0.13 prints `1.5374392481121192E15`,
  the port prints `1.5374392481121193E15`. Also `0x4311fe780bd2c551`, `0x4315eeb62dd9c98d`. Measured by running the committed
  `port.rs` and `java` on the same 100,000 random doubles (mantissa random, exponent in {2^1 ... 2^200}): 1,500 mismatches, all in the
  2^50..2^51 binade (4 more in 20,000 fully random bit patterns). `diff` stays 4,492/4,492 because none of the 1,534 recorded
  `formatDouble` cases lands there (13 contain `E15`).
- Evidence: scratch harness `jdk/main.rs` includes the repo's `port.rs` via `#[path]`; `jdk/J.java` calls the real JDK; `diff` of
  outputs listed in `jdk/d2.txt`.
- Fix / verification improvement: in the port, take digits from a correctly tie-breaking source (as for JS) and keep Java's
  "closest, then even" rule. Mechanically: (a) the recorder's double trap set should add random-mantissa values in every binade plus the
  2^50..2^53 band where 17 digits are needed; (b) a mutation self-test: replace the port's digits by `{:.16e}`-based rounding and assert `diff`
  fails; (c) extend `fuzz` beyond TS so a gate can include "N random doubles vs the live original" for Java, Go, Python and Ruby.

### A10b-02 [H1] [MEDIUM] [CONFIRMED] c-libc-rs `parse_double` flushes small hex floats to zero and returns NaN for `0X000p8000000 P`
- Where: `demo/real-world/c-libc-rs/src/port.rs:138-170` (`hex_float`: `mantissa as f64 * 2f64.powi(exp.clamp(-2000, 2000))`).
- What happens: `powi(-1024)` is `1/2^1024 = 0`, so any hex float whose exponent is below about -1023 becomes 0 even when the mantissa is large; and
  `mantissa(0) * 2^2000` (inf) is NaN.
- Failing scenario: `strtod("0x8p-1054")`: glibc 2.39 returns 4.144523e-317, port returns 0.0. `strtod("-0xa.19p-1018")`: glibc
  -3.594884952650697e-306, port -0.0. `strtod("0X000p8000000 P")`: glibc 0.0, port NaN. 4,216 of 500,000 random hex strings differ. The
  recording has 6 hex-float cases (`0x1F`, `0x1p3`, `0x1.8p1`, ...), all with small exponents, so `diff` and `gate` pass. Doc comment says "correctly
  rounded", and subnormal double rounding (mantissa rounded to 53 bits, then scaled) is a second, untested error source.
- Evidence: scratch `libcfuzz/main.rs` links glibc's `strtod` and includes the repo `port.rs`; decimals (1,000,000) and `strtol` (3,000,000)
  matched exactly.
- Fix / verification improvement: build the value with a correct ldexp (`f64::from_bits`/exact scaling or compute with big mantissa then
  round once). Verification: the C recorder's input set should include hex floats with exponents in [-1100, -1000] and [1000, 1100];
  generic rule for numeric parsers: random-exponent sweep. A fuzz-vs-original step for C (the original is a link away) would find this in seconds.

### A10b-03 [H1] [MEDIUM] [CONFIRMED] Python `diff` accepts a Rust `TypeError` as agreement with any recorded error
- Where: `src/harness_py.rs:563-568` (`same`): `return error_type(actual["error"]) in (error_type(expected["error"]), "TypeError")`.
- What happens: the intent is "the bindings rejected the arguments", but the check cannot tell a binding rejection from the port itself returning
  `Err("TypeError: ...")`.
- Failing scenario: `python-colorsys-rs` has 94 recorded error cases (`ZeroDivisionError: float division by zero`). A port whose `hue`/`true_div`
  returned `Err("TypeError: x")` instead would pass all 94 and report 2,400/2,400. Same for `demo/fixtures/python-textkit-rs`. (I verified the port as
  written does raise the right types by importing the committed `.so` and re-running the 2,400 cases with strict type comparison: 0 failures.)
- Fix / verification improvement: accept `TypeError` only when the message comes from the generated conversion layer (e.g. prefix `argument N:` or a
  reserved marker class) and require the recorded type otherwise; add a mutation test that makes the port raise `TypeError` for every error and asserts
  `diff` fails.

### A10b-04 [H2] [MEDIUM] [CONFIRMED] x18n-core "7,925 recorded cases" (README, STATUS, website pages) does not match the committed corpora
- Where: `demo/x18n-core/README.md:9,24` (table counts), `docs/STATUS.md:14`, `website/pages/*/docs/concepts/bench.md`, `docs/real-world/x18n.md`.
- What happens: committed `cases.jsonl` line counts: fuzzy 2,000; keys 1,216; text 1,250 (README 1,112); message-tree 748; locale 916; schema 20;
  plugins 308; contracts 307; project 2,817 (README 1,298). Sum 9,582, not 7,925. Either the corpora grew after the text was written or the text was never
  checked against them; the sentence "every port matches the TS original exactly on 7,925 recorded cases" cannot be reproduced from the repo.
- Failing scenario: a reader (or agent) replays the committed cases and sees 9,582, or assumes 7,925 cases were run when 1,657 more exist unmentioned.
- Fix / verification improvement: a unit test that parses the demo READMEs/STATUS for `N/N` and "N recorded cases" next to a crate path and compares to
  `wc -l cases.jsonl` (cheap, catches this and A10b-05). Or have `report`/`gate` emit the count and let docs include it.

### A10b-05 [H2] [MEDIUM] [CONFIRMED] ffmpeg-rs 226,447/226,447 is not backed by any committed artifact
- Where: `docs/STATUS.md:19`, `demo/real-world/ffmpeg-rs/README.md` table ("Cases"), `demo/real-world/README.md:22` ("no cases are kept here").
- What happens: no `cases.jsonl`/`inputs.jsonl` exists for any of the 10 crates; only `recorded-from.json` fingerprints. The numbers arrive only by running `scripts/prepare.sh`
  (clones FFmpeg) and `scripts/verify.sh`. The table sums correctly (702+8,662+88,541+68,152+46,764+5,931+2,608+748+1,797+2,542 = 226,447) and the benchmark class counts
  (18 even / 8 faster / 16 slower of 42) recompute correctly from the README table, but "gate passes on each" and "every one matched" are statements about a run that left no
  log or digest in the repo. 467 of the cases accept any port answer (undefined behavior, README discloses).
- Independent check I did: the committed ports of MD5, SHA-1/224/256, CRC-32 (id 4), Adler-32 match `hashlib`/`zlib` on 40,000 random inputs with random chunk sizes (0 mismatches);
  `av_rescale_rnd` matches exact big-integer arithmetic on 200,000 inputs across all rounding modes; `av_gcd` differs from `math.gcd` only where an argument is 0 (ffmpeg returns the other
  argument unsigned-less, faithful). `av_murmur3`, `av_strstr*`, `av_reduce`, `av_d2q`, `av_base64_decode` leniency, and `av_parse_video_size` were not independently checked.
- Fix / verification improvement: commit a per-crate digest (`sha256` of the recorded `cases.jsonl` plus line count and the ffmpeg commit) in `recorded-from.json`, or a gzipped corpus
  (should be a few MB); have `verify.sh` fail if the count differs; say in STATUS that these numbers need `prepare.sh`.

### A10b-06 [H1] [LOW] [CONFIRMED] c-libc-rs: out-of-contract cases are recorded as truth; one was hand-deleted with no marker; recorded values are libc-specific
- Where: `demo/real-world/c-libc-rs/cases.jsonl` (1,859 lines; `is_punct` 274 vs 275 for the other three ctype functions), `inputs.jsonl:1309-1312` (`1000` for all four), `docs/real-world-languages.md:224-226`.
- What happens: `isalpha/isspace/ispunct/toupper` with 256, 257, 258, 259 and 1000 read past glibc's 384-entry table (undefined behavior) yet are recorded as ordinary `ok` cases. The
  `ispunct(1000)` case (recorded as 1 on the author's machine) was removed from `cases.jsonl` by hand but is still in `inputs.jsonl`, so a re-record puts it back and a correct-by-glibc-
  accident port fails; the removal is visible only by comparing counts and reading a doc paragraph. On glibc 2.39 here, `ispunct(1000)` is 0 and `ispunct(272)` is 4, so the same
  recorded values are not reproducible across libc builds (H5). The 6 `crash: SIGSEGV` cases correctly accept any answer; the non-crashing UB ones are not treated alike.
- Failing scenario: record on a machine whose table over-read yields a different byte, then `diff` the committed port: spurious failure; or a port that copies "1000 -> 0" by accident passes.
- Fix / verification improvement: let the recorder mark a range of C inputs as undefined (the doc says "no built-in way yet") and write `"error":"undefined"` so any answer is accepted; make the
  hand edit visible (a `known-undefined.jsonl`, as for C#), and have `gate` flag `cases.jsonl` with fewer lines than a manifest count.

### A10b-07 [H1] [LOW] [CONFIRMED] csharp-protobuf-rs headline "2,941/2,941" counts 2 cases the port gets wrong
- Where: `docs/STATUS.md:24`, `demo/real-world/csharp-protobuf-rs/known-diffs.jsonl` (2 lines), README.
- What happens: `ComputeStringSize("\ud800")` is a number in C# and an `InvalidOperationException` in the port (a lone surrogate cannot become a Rust `String`). The two cases are kept in `cases.jsonl`
  and listed in `known-diffs.jsonl` with the port's own `actual` pinned, so a change to the wrong behavior is noticed. So 2,939 truly match. The disclosure sits in the same STATUS sentence, so I
  rate this LOW, but a production caller who passes a truncated string now gets an exception where C# returned a size.
- Verification: all 2,941 recorded results agree with an independent formula (varint32/64 sizes, zigzag, UTF-8 length); the two known diffs are the only ones in the corpus.
- Fix: phrase as "2,939/2,941 plus 2 listed differences"; have `report` print matched/known/failed separately.

### A10b-08 [H1] [LOW] [CONFIRMED] Messages of Java/Ruby/PHP/napi errors are not compared, and the java-jdk port's messages are visibly different
- Where: `src/codegen_java.rs:764` (type only), `DECISIONS.md` M7/L7 (accepted); data in `java-jdk-rs`.
- What happens: recorded `parseRadix("ab", 1)` says `radix 1 less than Character.MIN_RADIX`; the port says `radix 1 out of range`. Java 21 gives `For input string: "" under radix 16` for an empty
  string at radix 16 and `For input string: ""` at radix 10 (7 empty-string cases are recorded); the port gives `Cannot parse null string: ""`. All 4,492 pass. This is the accepted limit, but the demo claim "4,492/4,492"
  must be read as "types match".
- Also: `demo/real-world/json-server-rs/*/tests/recorded.rs` (the only replay after `lift`) uses `(Err(_), None, Some(_)) => true`, so 82 recorded error cases (service 22, app 25, paginate 22, matches-where 13) compare as "both errors".
  The HTTP replay (514 cases, with bodies) still compares real messages.
- Fix / verification improvement: opt-in `--strict-errors` (type and message) for languages where messages are deterministic; run it on this demo once to size the gap.

### A10b-09 [H1] [LOW] [CONFIRMED] `to_number` of text-rs and formats-shared-rs uses Rust `str::parse::<f64>` instead of JS `Number()`
- Where: `demo/x18n-core/text-rs/src/port.rs:115-137` (`to_number`), `demo/x18n-builtins/formats-shared-rs/src/port.rs:28-48`. The sibling `demo/x18n-core/project-rs/src/port.rs:553-570` implements JS rules correctly (Infinity, hex), so the repo has two behaviors.
- What happens: `"inf"`, `"infinity"`, `"INF"` parse to Infinity in Rust and to NaN in JS; `"0x10"` and `"0b11"` are NaN in Rust and 16 and 3 in JS (verified with `rustc` and `node`). Also `trim()` (Rust) trims U+0085 and not U+FEFF; JS the reverse.
- Failing scenario: `applyTextEdits("abc", [{range:{start:"0x1", end:"2"}, text:"X"}])` or `splice(text, {start:"inf", end:1}, "")` give different results from TS. Recorded inputs did not include string offsets of this shape; `diff` passes.
- Fix: one shared `js::to_number` (the project-rs one plus 0b/0o); mutation test swapping it for `parse::<f64>` must fail `diff`; add string-typed range fields to the input generator.

### A10b-10 [H1] [LOW] [CONFIRMED] java-text fixture port: `parse_port` rejects non-ASCII digits that `Integer.parseInt` accepts
- Where: `demo/fixtures/java-text-rs/src/port.rs:117-127` (`trimmed.parse::<i32>()`).
- What happens: `Integer.parseInt("١٢٣")` is 123 in Java; Rust `parse::<i32>` fails. The jdk demo handles this (`java_digit`), the fixture does not; the recorded `parsePort` cases contain non-ASCII text only as clearly invalid strings (`é`, `日本語…`).
- Fix: string traps for integer parsers should include one Unicode decimal-digit string per script (the recorder already adds `²`, `Ⅰ`, `½` for letter/digit tests).

### A10b-11 [H2] [LOW] [CONFIRMED] x18n-search "2000/2000 recorded cases match" covers `fuzzy_score`, not the batch index the 18-22x claim rests on
- Where: `demo/x18n-search/README.md`, `src/port.rs:80-290` (`FuzzyScoreIndex`: masks, first-position table, narrowing, counting sort), `cases.jsonl` (fuzzyScore only; identical file to `demo/fuzzy-rs`).
- What happens: the batch paths are checked only by one unit test over 8 keys and `bench.ts`'s identical-results check. Not a bug: I fuzzed it (scratch `fzfuzz`, 300 random key sets of up to 60 keys including `Σ σ ς İ ß 😀 K ǅ` and 300-unit keys, typed-letter query sequences, four `min` values) and compared `rank`/`run` to `fuzzy_score`: 126,044 queries, 0 differences.
- Fix: put that property test into the crate (`cargo test`) so `gate` covers the batch; STATUS/README should say "port 2000/2000; batch checked by property test".

### A10b-12 [H2] [LOW] [CONFIRMED] Stale or loosely supported numbers
- fuse-rs: `docs/real-world.md:97` says "673 lines of Rust"; `port.rs` is 807 lines now.
- ffmpeg-rs bench: run on a 10-core machine at load average 9-13 (README discloses), contrary to the pitfall "run bench on a quiet machine"; "Rust faster" lists `av_adler32_update` 1 MiB (1.02 to 1.07x) and `av_nearer_q` (1.03 to 1.06x) although the same section says differences under 5% are noise; hardware is named, core count is named.
- x18n-search README: "On 4 cores ... 18-22x" names no hardware or date and has no committed result file (json-server has `bench/results-run1.json`/`run2.json`).
- Fix: have `docs` numbers carry a source link to a committed result file, and a check that quoted "x faster" lines name hardware.

### A10b-13 [H5] [LOW] [CONFIRMED] Hygiene: committed local path and an opaque binary
- `demo/x18n-core/smoke/bench.mjs:4-6` imports `/home/user/x18n/...` (pitfall "A local path reached a committed manifest"; `check-secrets.sh` did not catch a `.mjs`). All `shadow/*.ts` and `smoke/shadow-smoke.ts` import `../../../../x18n/...`, a checkout that is not in the repo, so the x18n shadow evidence (4,600 calls, 200 iterations x 23 calls; fixed-shape inputs) cannot be re-run from the repo.
- `demo/real-world/python-colorsys-rs/python/colorsys_pkg_rs/_native.abi3.so` (620 KB ELF, x86-64, not stripped) is committed (the `.gitignore` does not exclude it). I loaded it and it passes all 2,400 cases with strict error types, so it matches the source behaviorally, but nothing ties the binary to `src/`.
- Fix: widen the path scan to all text files under `demo/`; remove the `.so` or record its build hash.

### A10b-14 [H6] [LOW] [CONFIRMED] I could not run the PHP original
- The auto-mode classifier refused my attempt to execute the downloaded PEAR `XML/Util.php` against the 1,838 PHP cases. I did not work around it. I compared the downloaded source (read only, 963 lines) to the port instead: `replaceEntities`/`reverseEntities` (modes 1-3, default pass-through), the `$entities === 5` rule in `attributesToString`, ksort-then-loop, and the XML mode strtr tables match `port.rs`. Evidence for php-xml-util-rs is therefore: committed cases (count verified 1,838, 41 errors), plus reading. PHP version differences (cases from 8.5.12, local 8.3.6) were not examined.

## Verification improvements for this area (ranked)

1. Differential fuzz against the live original for every language with a recorder, as a `gate` step (`fuzz --n 20000`). Today `fuzz` is TS-only; A10b-01 and A10b-02 were found with 100 lines of scratch code each and would have been found by the tool in seconds. Include random-bit-pattern doubles per binade, hex floats with extreme exponents, Unicode digits, and strings with surrogates.
2. Mutation self-test per demo: each of A10b-01/02/03/09 is a "break the port in way W and assert `diff` fails" case; run it in CI for one crate per language.
3. Doc-number check: parse "N/N", "N recorded cases", and per-unit tables in README/STATUS and compare to `wc -l cases.jsonl` (or a committed digest) (A10b-04, A10b-05, A10b-12).
4. Tighten Python error comparison (A10b-03) and add an opt-in strict-error mode (A10b-08).
5. A recorder-side "undefined behavior" marker for C ranges (A10b-06), so hand edits to `cases.jsonl` are never needed.
6. Commit digests (count + sha256) for corpora that cannot be committed (ffmpeg) and for generated binaries (`.so`).
7. Property tests for batch/index code inside the crate (A10b-11).

## Things checked and found sound (so nobody re-checks them)

- **No cheat path** in any non-ESLint/Prettier demo: no `Command::new`, `libloading`, `include_str!` of recordings, embedded JS/Python, `cc`/`bindgen`, or `original::` calls in any `port.rs`/`lib.rs` (grep over the whole tree plus reading). ffmpeg crates: `[dependencies]` is empty and there is no `extern` block; "four through one-shot wrappers over context APIs" means the C wrappers existed only so the recorder could call the stateful API; the Rust implements the algorithm (MD5, SHA, murmur3, CRC tables) itself.
- Python colorsys: the 2,400 recorded cases equal what CPython 3.13.18's `colorsys` returns today (types, tuples, `-0.0`, NaN, int/float distinction; 94 errors); the committed `.so` passes all 2,400.
- Go path: the 2,642 recorded cases equal Go 1.24.7's `path` output (including 17 `Match` errors by message).
- Ruby shellwords: 1,617 recorded cases equal Ruby 3.3.6 (1,171 ok values and 446 error types); the Rust port equals Ruby on 120,000 random inputs (`shellsplit`/`shellescape`/`shelljoin`, quotes, backslashes, CR/NUL/emoji), 10,746 of them errors.
- Java (all functions except `formatDouble` ties): 60,000 random calls of `toRadix`, `parseRadix` (error types), `toBinary`, `toHex`, `urlEncode`, `base64`, `upper` including Arabic-Indic digits, `ß`, `İ`, `Σ`, surrogates: identical to JDK 21.0.13.
- C: `strtol` 3,000,000 and decimal `strtod` 1,000,000 random strings identical to glibc 2.39 (bits compared, NaN sign included); ctype in -128..255 identical.
- C#: all 2,941 recorded values agree with an independent formula; `ComputeLengthSize`, `ComputeTagSize`, zigzag and the null error are right.
- x18n-search batch index: A10b-11 fuzz, 0 differences. fuzzy-napi and fuzzy-rs share one byte-identical `cases.jsonl` and `port.rs` (crate-name clash: x18n-search, fuzzy-napi and fuzzy-rs all call themselves `fuzzy-rs`; pitfall "A copy of a crate built into the same target folder" applies if built with one `CARGO_TARGET_DIR`).
- json-server: 3,399 unit cases (243+1,346+853+289+461+207) and 514 HTTP cases are committed and counted; the app is pure Rust (axum); `json-server-js/tests/node-oracle.json` records Node answers from `oracle.mjs`, checked by `cargo test` (not re-run).
- Fuse: the port is a real Bitap implementation with JS 32-bit semantics; the drop-in falls back to Fuse for unsupported options as documented ("results are always Fuse's" for those), so fallback share is a property of the workload, not hidden.
- Table data in ports (ffmpeg `VIDEO_SIZE_ABBRS`, Latin-1 entity names, `DIGIT_ZEROS`) is the originals' own data, not recorded outputs.
- ffmpeg benchmark classification (42 rows: 18 even, 8 faster, 16 slower) recomputes from the README table.
