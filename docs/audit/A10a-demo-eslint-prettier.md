# Demo ports: eslint-rs and prettier-rs  (audit id A10a)

## Scope and coverage ledger

Area: `demo/real-world/eslint-rs` (about 34.7k lines of Rust, 1.1k lines of scripts), `demo/real-world/prettier-rs`
(43.5k lines of Rust), `demo/real-world/README.md`, and the numbers in `docs/real-world.md` (ESLint and
Prettier sections), `docs/STATUS.md`, the root README row.

What was READ in full:
- eslint-rs: `app/src/{main,original,cli}.rs`, `app/src/glue/mod.rs`, `app/src/units/mod.rs`, all manifests
  (`app/python-anything.json`, `eslint-stdin-rs/{python-anything,recorded-from}.json` header, all `Cargo.toml`),
  `eslint-stdin-rs/src/{lib,port}.rs`, `wrappers/eslint-stdin.js`, `index.cjs`, `build.rs`,
  `linter-rs/src/cli.rs` (656 lines, 100%), `linter-rs/examples/check.rs`, `scripts/{setup.sh,unit-inputs.cjs,
  harvest-rule-tests.cjs,gen-real-inputs.cjs,gen-core-inputs.cjs,espree-dump.cjs}`, `DECISIONS.md`, `README.md`.
- prettier-rs: `app/src/{main,original,units/mod,units/js_format}.rs`, `app/src/units/js_format/config.rs`
  (505 lines, 100%), `app/python-anything.json`, all `Cargo.toml`, `js-format-rs/src/port.rs` (119), first 80 lines of
  `js-format-rs/src/js.rs` (it is byte-identical to `doc-printer-rs/src/js.rs`), `js-format-rs/python-anything.json`
  and header of both `recorded-from.json`, `prettier-js-rs/src/lib.rs` (233, 100%), `options.rs::from_cli`,
  `examples/check.rs`, `scripts/gen-config-inputs.mjs` (100%), `equiv/README.md`, `equiv/mutants/README.md`,
  `equiv/fuzz/results.md`, head of `equiv/mutants/triage.tsv`, `equiv/cases.jsonl` (stats only), `DECISIONS.md`
  (head), `MAP.md` (head), `README.md`.
- `docs/real-world.md` lines 249-345 and 636-725, plus the grep hits in STATUS.md / README.md.

SAMPLED only: `doc-printer-rs/src/port.rs` (function index, `print()` lines 845-960, `emoji_regex`), the first lines of
`wide.rs`, `emoji-regex.txt`, `markdown/entities.rs`, `id_chars.rs`, `markdown/languages.rs`, `soundness.rs` (first 80
of 997 lines), `linter-rs/src/rules/mod.rs`, `source.rs` (lines 1-200 of 600), `linter.rs` (grep of the `Err` sites).

NOT read: the other ~95% of `linter-rs/src` (rules, scope, code_path, regexpp, static_value), the printers in
`prettier-js-rs/src` (comments, css, yaml, markdown, graphql, jsx, ...), `doc-printer-rs/src/wire.rs`, the `equiv`
harness code, `bench/*` (head of `cli.mjs` only), the other `gen-*.mjs`. For these I only ran greps over every `.rs` file
of both ports for `Command::new`, `std::process`, `std::fs`, `std::env`, `include_str!/include_bytes!/include!`, `todo!`.

Experiments (all in scratchpad `A10a/`, nothing in the repo touched): copied `eslint-rs/linter-rs` out, renamed the
package, built it in release in its own target dir, and compared its `cli::run` against the installed ESLint
(`/opt/node-tools`, ESLint 10.1.0 with espree 11.2.0, the same espree version the port pins; ESLint is 10.1.0 not 10.15.0)
on about 250 hand-written snippets, byte for byte (stdout, stderr, exit code). Prettier 3.8.1 is installed (not 3.6.2); I used it
only for a version-independent behaviour (`proseWrap` from `.prettierrc`).

The recorded cases (`cases.jsonl`, `app-cases`) are NOT in the repo for either demo (both READMEs say so; only the
input generators are), and `git log` for the folders has one commit. So none of the headline counts can be
re-run here; I checked them for internal consistency only (see "Numbers" below).

## Summary

- Two confirmed false-equivalences in the front doors, found by differential runs I made, not by the recorded corpus:
  (1) eslint-rs lints a file whose regex literal is invalid, or that uses `import defer`/`import source`/`accessor`, where ESLint
  prints a fatal "Parsing error" (and can exit 1 where Rust exits 0); (2) prettier-rs ignores `proseWrap` from `.prettierrc`
  while it now formats Markdown in Rust, so output differs from Prettier.
- Both are gaps the corpus structurally could not see (no invalid regex literal case in the ESLint corpus; the config cases of
  Prettier use JS/TS inputs only), yet docs say "byte-identical" and STATUS says Verified.
- H4 (cheating) is not present in these two ports: no embedded JS, no `node`/`prettier` call inside any port crate, the only
  delegation is the declared front-door fallback in `original.rs`, and it is counted on every call. The big literal tables are
  real third-party data (HTML entities, identifier ranges, East Asian width, emoji regex, Prettier's language list).
- The fallback rate is honestly defined (one log line per run of the original), and a case cannot be "Rust" without the replay
  matching the recording. But the ESLint gate figure 10,192/10,192 is selected from cases the port already matched, so it is not
  independent evidence; the front-door replay is.
- The headline numbers are internally consistent (sums check out), with a few stale or contradictory side numbers.
- ESLint front door ignores environment that changes ESLint's output (`FORCE_COLOR`, TTY, `NO_COLOR`, `ESLINT_FLAGS`, `TIMING`).

## Findings

### A10a-01 [H1] [HIGH] [CONFIRMED] eslint-rs lints files that espree rejects at parse time (regex literals, `import defer/source`, `accessor`)
- Where: `eslint-rs/linter-rs/src/source.rs:~136-165` (oxc parse call), `eslint-rs/linter-rs/src/cli.rs:run`,
  `eslint-rs/app/src/glue/mod.rs`.
- What happens: espree/acorn validates every regex literal when parsing (`Invalid regular expression: /a{2,1}/: numbers out of order`,
  reported as a fatal `Parsing error`). `source.rs` calls oxc with the default `ParseOptions` (regex parsing off) and treats only
  oxc syntax and `oxc_semantic` errors as "decline". The port's own regexpp validator is called only by rules
  (`no_invalid_regexp`, `no_control_regex`, `util.rs`), never on literals at parse time. So the file is linted in Rust and ESLint is not
  consulted. Same for syntax oxc accepts and espree 11.2 does not: `import defer * as ns from 'x'`, `import source x from 'x'`,
  `class A { accessor x = 1 }`. (DECISIONS ADR-003 records this class for import assertions only.)
- Failing scenario (run against installed ESLint, espree 11.2.0, flags `--no-config-lookup --rule '{"eqeqeq":"error"}' --stdin --stdin-filename input.js`):
  - `var a = /a{2,1}/;` ESLint: fatal "Parsing error: Invalid regular expression ... numbers out of order in {} quantifier", exit 1.
    Rust: no messages, exit 0.
  - `var r = /a|*/;\nif (a == 1) {}` ESLint: `1:10 error Parsing error: ... Nothing to repeat`; Rust: `2:7 Expected '===' ... eqeqeq`.
  - Also differing (27 of 38 regex snippets in my second batch): `/(?:a/`, `/a)/`, `/(?<a>.)(?<a>.)/`, `/\p{Foo}/u`, `/[b-a]/`, `/\u{110000}/u`,
    `/(?<=a)+/`, `/{1}/u`, `/\k<n>/u`, `/\-/u`, `/\_/u`, `/[a&&&b]/v`, `/(?i-i:a)/`, `/[[a]/v`, `/\q{a}/v`, `/(?=a)*/u`, ...
  - `import defer * as ns from 'x'; if (a == 1) {}`, `import source x from 'x'`, `class A { accessor x = 1 }`: ESLint "Parsing error: Unexpected token", Rust lints.
  - Realistic: this is the editor-on-stdin path (`--stdin`), where a half-typed regex is common.
- Evidence: `source.rs:142`: `oxc_parser::Parser::new(...).with_options(ParseOptions { preserve_parens: false, allow_return_outside_function: ..., ..Default::default() })`;
  `grep parse_regular_expression|validate_pattern` finds no call outside rules. My run: `n=38 declined=0 mismatches=27` for the regex set; `n=107 declined=67 mismatches=11` for the mixed set
  (mismatch #2,#3,#5,#10,#55-#61). Other early-error classes I tried (about 100: duplicate labels/exports/bindings, `new.target`, `super`, private names,
  strict-mode octal, invalid targets, numeric separators, templates...) all declined or matched, so oxc_semantic covers those.
- Why the corpus missed it: the 65 recorded parse-error cases are from `gen-core-inputs.cjs` (4 snippets) and rule tests; RuleTester inputs almost never hold an invalid regex
  literal. The parser check (`espree-dump.cjs` vs `dump.rs`, 30,082/30,099) is only as wide as ESLint's rule tests. The "regexpp 31,232 pairs identical" check validates regexpp, which is NOT what
  rejects literals at parse time (acorn's own validator does), so it does not cover this.
- Fix / verification improvement: in `SourceCode::parse` enable `parse_regular_expression` and decline on any regex diagnostic, or run `regexpp::validate_pattern` with the literal's flags on every
  `Literal` regex node and decline on error (ESLint then produces its own message); decline `import defer/source` and `accessor` (walk the ESTree for `ImportDeclaration.phase`, `AccessorProperty`). Test: add
  `scripts/regexpp-corpus.cjs`'s 31,232 pattern/flag pairs as `var r = /p/f;` CLI cases (acorn is the oracle), plus the snippet lists above as `core-*` cases; assert zero Rust-handled cases where ESLint printed a fatal parse error.
  A cheap general guard: a differential parse-acceptance sweep (espree vs `SourceCode::parse` on every input, not only rule tests) in `examples/check.rs`.

### A10a-02 [H1] [HIGH] [CONFIRMED] prettier-rs drops `proseWrap` from `.prettierrc` (and overrides) but formats Markdown in Rust
- Where: `prettier-rs/app/src/units/js_format/config.rs:492-494` (`to_args`), `prettier-rs/scripts/gen-config-inputs.mjs:31`.
- What happens: `to_args` accepts `"proseWrap"` after validating the value but pushes no `--prose-wrap` argument:
  `"proseWrap" => { one_of(value, &["always","never","preserve"])?; }`. That arm was harmless when only JS/TS were ported; Markdown is now printed by the port and `Options::from_cli` does understand `--prose-wrap`.
  `.editorconfig` has no prose option, so a config is the only way, and `proseWrap: "always"` in `.prettierrc` is the most common Markdown setting.
- Failing scenario: `.prettierrc` = `{"proseWrap":"always","printWidth":30}`, `prettier --stdin-filepath r.md` with stdin `one two three four five six seven eight nine ten eleven twelve`.
  Prettier (3.8.1 here; behaviour is the same in 3.6.2): wraps into three lines (`one two three four five six / seven eight nine ten eleven / twelve`). The glue builds `--print-width 30` only, so the port prints the line unwrapped (preserve) and exits 0: different bytes, same exit code, no fallback logged.
- Evidence: code trace above; `config-rc-noop-options` is the only case with `proseWrap` and it runs on `a.js`, where the option is a no-op. All 63 config cases use `a.js`, `a.ts`, `a.jsx` or similar (`gen-config-inputs.mjs`: `add(name, files, file = "a.js", ...)`; no `.md`, `.yaml`, `.css` file in any config case).
- Fix / verification improvement: map `proseWrap` to `--prose-wrap <v>` (and decline when the option is set and the file is not Markdown only if mapping is unsafe). Test: for every key accepted by `to_args`, a config case on each language the port prints (md, yaml, css, scss, less, graphql, json) with a non-default value; better, a generic "every option x every language" matrix in `gen-config-inputs.mjs`. Mechanical guard: a unit test asserting that every arm of `to_args` that does not push an argument is listed as "no-op for all ported languages" with a one-line reason.

### A10a-03 [H5] [MEDIUM] [CONFIRMED] eslint-rs front door ignores environment that changes ESLint's output
- Where: `eslint-rs/linter-rs/src/cli.rs:624-629` (`p.color.unwrap_or(false)`), `app/src/glue/mod.rs`.
- What happens: with `-f stylish` (the default) and no `--color/--no-color`, ESLint 10 styles with `util.styleText(..., { validateStream: true })`, i.e. by the TTY / `FORCE_COLOR` / `NO_COLOR` rules. The port always prints plain text. The replay always pipes stdout with a clean environment, so it cannot see it.
- Failing scenario: `FORCE_COLOR=1 eslint --no-config-lookup --rule '{"eqeqeq":"error"}' --stdin --stdin-filename input.js < x.js` prints `ESC[0m ... ESC[4m<path>ESC[24m ...` from ESLint and plain text from the port (I ran both; the Rust build omits the escapes). Same for a terminal (`isatty`). Also not read by Rust: `ESLINT_FLAGS` (read in `lib/eslint/eslint-helpers.js`) and `TIMING` (`lib/linter/timing.js`).
- Fix: in the glue, if format is stylish and neither `--color` nor `--no-color` is present, fall back when stdout is a TTY or `FORCE_COLOR`/`NO_COLOR`/`ESLINT_FLAGS`/`TIMING` is set. Test: `app replay` with `FORCE_COLOR=1` in the recording environment for a few stylish cases.

### A10a-04 [H2] [MEDIUM] [CONFIRMED] The ESLint "gate eslint-stdin-rs 10,192/10,192" is selected from cases the port already matched
- Where: `eslint-rs/linter-rs/examples/check.rs` (`CLAIMED` writes only cases with `r.stdout == eo && r.stderr == ee && code ==`), `scripts/unit-inputs.cjs` (turns exactly that list into the unit's inputs), `eslint-rs/README.md` "Reproduce", DECISIONS ADR-006 ("recorded on the CLI cases the port claims").
- What happens: the unit's recording holds only cases where Rust is known to match, so 10,192/10,192 cannot fail by construction (a mismatching case would have been left out of `claimed.txt`). The same holds for Prettier's `js-format-rs` 15,753/15,753 (`CLAIMED=`) and, for the doc printer, the recorded docs are harvested from the same fixtures the CLI uses.
- Effect: STATUS and real-world.md present "gate passes 10,192/10,192" next to the replay number as if two checks. The only independent measure is the front-door replay (10,585/10,585, 17,224/17,224), which does include mismatches because the front door answers whatever the port accepts. The numbers are consistent: 10,204 Rust cases minus 12 trap cases that are not in `inputs.jsonl` = 10,192.
- Fix: say in STATUS/real-world.md that the unit count is the matching subset; or add the declined/mismatching cases to the unit recording as expected-error cases so the gate would fail on a mismatch. Test: a deliberately wrong rule (flip one message) must make `gate` fail, not shrink `claimed.txt`.

### A10a-05 [H2/H6] [MEDIUM] [CONFIRMED] The evidence behind "Verified" is not in the repository
- Where: `demo/real-world/README.md` (rows for `prettier-rs`, `eslint-rs`: "no cases"), `docs/STATUS.md:14,58,61,64`, README row.
- What happens: neither demo keeps `cases.jsonl`, the `app-cases` folder, `audit.jsonl`, `report/REPORT.md` or any run log; `git log` for both folders is a single squashed commit. Reproduction needs network clones of Prettier and ESLint plus three repositories at pinned tags and several hours. A reader or an agent cannot re-run `app replay` offline to see 17,224/17,224 or 10,585/10,585; STATUS says "Verified".
- Fix: commit the recorded outputs' digest list (case name, sha256 of stdout/stderr/exit code, fallback flag) for both (a few hundred KB), plus the `audit.jsonl`; a small script that re-checks a fresh `app replay` against that list. At least change STATUS from "Verified" to "Verified on a run that is not reproducible from this repo".

### A10a-06 [H2] [LOW] [CONFIRMED] Side numbers and notes that contradict each other or are stale
- `docs/real-world.md:268` says "44 of the 63 config cases run in Rust"; `docs/real-world.md:281` and `prettier-rs/MAP.md` say 46 of 63 (and 17 go to Prettier: 46+17=63).
- Prettier "formatted fully in Rust, by group": 1,295+1,016+59+20+46 (JS) +995 +787 +3,309 +6,305 +2,004 = 15,836, headline is 15,861 (7.9% = 1,363). The JS group numbers are the milestone-2 figures and were not updated after the equivalence fixes; the 25 difference is unexplained in the text.
- `prettier-rs/DECISIONS.md` ADR-005 "Comments come later: files with comments stay on Prettier" is no longer true (comments are ported).
- `equiv/README.md`: the "After" cell for fuzzing says 0/0/0, but the all-language `Run 3` column of `fuzz/results.md` ends at `0 / 8 / 0` (8 wrongly accepted TS inputs after round 2). The zero is only for the later JS/TS streams "after round 3"; CSS/YAML/Markdown streams were not re-run after round 3 (they had 0 anyway).
- `equiv/mutants/README.md`: "with them recorded, 984 of the 985 non-equivalent mutants are killed" is in-sample (the 355 cases were written to kill exactly those survivors), and the 92 EQUIVALENT verdicts are the author's own argument (the README rule "failing to find an input is not an argument" is good but unverified). The out-of-sample score is the 89.0% figure.
- The "95% upper bound 6e-6" is rule-of-three over mutated corpus inputs from a few seeds; the inputs are correlated and generator-bound (the README says "for inputs these generators make"), so it is not a rate for real files.
- Fix: one source of truth generated from the check tools (`check.rs` already prints the totals); regenerate the tables, and mark the mutation figure in-sample.

### A10a-07 [H1] [MEDIUM] [PLAUSIBLE] Hand-written Prettier config resolution is checked on 63 JS/TS cases only
- Where: `app/src/units/js_format/config.rs` (505 lines): ignore files via the `ignore` crate, a glob-to-regex converter, an INI parser, editorconfig merging, `overrides` matching, project-root search.
- What happens: this reimplements `resolve-config`, `.editorconfig`, `.prettierignore` and glob matching. It declines on many exotic shapes (good: `[`, `\`, `!`, `+`, `@` globs, non-JSON rc, `.js` configs), but anything that it accepts and gets slightly wrong gives different bytes without a fallback. Candidate gaps I saw but did not run: `find_project_root` uses `symlink_metadata(...).is_dir()` (a symlinked `.git` directory is not a root here, Prettier follows symlinks); `endOfLine` in `.editorconfig` is accepted in `editorconfig()` but then declined in `to_args` unless `lf` (safe); `.gitignore` is read only from the cwd (matches Prettier) but nested `.gitignore` semantics are an `ignore`-crate approximation.
- Failing scenario: none confirmed beyond A10a-02. Risk is that A10a-02 shows the corpus design (JS/TS only) does not test option plumbing per language.
- Fix: the "option x language" matrix described in A10a-02, and a differential fuzz of config files (random `.prettierrc` and `.editorconfig` with `files` globs) against `prettier.resolveConfig` in process, the same way `equiv/fuzz` does for source text.

### A10a-08 [H2] [LOW] [PLAUSIBLE] Corpus structure limits what "10,585/10,585" and "17,224/17,224" show
- ESLint: the 8,856 rule cases run one rule at severity `error` each (`harvest-rule-tests.cjs` always uses `severity = "error"`; `ecmaVersion` and `sourceType` are deleted from parser options, so old-ecmaVersion semantics are never exercised, which is fine because the front door declines `ecmaVersion`). Roughly half of RuleTester cases are `valid`, whose expected output is empty stdout and exit 0: a port that printed nothing would pass them. Real-file cases come from four repositories (ESLint's own `lib/`/`bin/`, ms, Fuse.js, json-server), code that already passes ESLint's own linting. The port was developed against the same corpus (`check.rs` loop), so 10,585/10,585 is a development-set number; the parser and code path checks (30,099 and 9,706 inputs, all of ESLint's rule tests) are wider than the 90 rules, but see A10a-01 for what they do not cover.
- Prettier: the 1,525 + 1,196 fixtures come from Prettier's own `tests/format`, which are adversarial and the best possible corpus; the equivalence checks (fuzz about 6M runs, doc comparisons, mutation) are strong and the best part of this audit area. Not established (the README says so): inputs unlike both corpus and generators, the two TypeScript text-level approximations.
- Fix / improvement (cheap): for each demo print in the report the number of Rust-handled cases whose expected stdout is empty (ESLint) or equal to the input (Prettier), and run a "null port" (returns empty / echoes stdin) through the replay to show what fraction it passes; add a held-out set (a fifth real repository, never used while porting) and report it separately.

## Numbers in docs vs what I could check

| Claim | Check | Result |
| --- | --- | --- |
| ESLint 10,585 = 8,856+902+555+272 | arithmetic | ok |
| ESLint fallback 3.6% (381): 91+84+82+65+15+13+6+25 | arithmetic | ok (381/10,585 = 3.60%) |
| ESLint Rust 10,204 = 8,848+886+458+12 | arithmetic | ok |
| `gate` 10,192 | = 10,204 minus the 12 traps (traps are not in `inputs.jsonl`, inferred) | consistent, see A10a-04 |
| 90 rules | `rules.txt` has 90 lines, 90 `RuleDef`s registered | ok |
| Prettier 17,224 = 3,080+63+1,478+847+3,344+6,350+2,062 | arithmetic | ok |
| Prettier 7.9%, 15,861 Rust | 1,363/17,224 = 7.91% | ok; group breakdown sums to 15,836 (A10a-06) |
| JSON 995+24+459 = 1,478; YAML 3,309+1+34 = 3,344; CSS 2,004+58 = 2,062; GraphQL 787+60 = 847 | arithmetic | ok |
| 355 equiv cases | `equiv/cases.jsonl`: 355 lines, 355 distinct names, none with empty stdin | ok |
| triage.tsv 108 GAP + 92 EQUIVALENT = 200 | counted | ok; 1 GAP without killer (R161, refusal-only, explained) |
| Recorded counts themselves | cases not in repo | NOT verifiable |

## Verification improvements for this area (ranked)

1. Differential parse-acceptance sweep for eslint-rs: every input of `inputs.jsonl` plus the 31,232 regexpp pattern/flag pairs as regex-literal sources plus a list of espree-only/oxc-only syntax, through espree and `SourceCode::parse`; fail if oxc path accepts what espree rejects. Cheap, mechanical, would have caught A10a-01.
2. Option x language matrix for the Prettier glue (config, `.editorconfig`, CLI flags): every option the glue accepts, on one input of every language the port prints. Would have caught A10a-02. Add a lint-like test that every `to_args` arm either pushes an argument or is in an explicit no-op list.
3. Make the unit gate non-circular: record the unit on all CLI cases, with the port's decline recorded as an expected error only for cases ESLint/Prettier themselves reject; or stop quoting the unit count next to the replay.
4. Environment sweep for front doors: run `app replay` a second time with `FORCE_COLOR=1`, `NO_COLOR=1`, a pty on stdout, and `LANG=C`; any difference between original and front door is a finding.
5. "Null port" and "echo port" baselines in the report: what share of the corpus passes if the Rust side prints nothing / echoes stdin. Gives readers the information content of the corpus.
6. Commit digests of recordings and the audit log for both demos so the headline numbers are re-checkable offline.
7. Generate the doc tables from the tools' outputs (single numbers file) to avoid 44/46 style drift.

## Things checked and found sound (so nobody re-checks them)

- H4 in the ports: grep over every `.rs` of `eslint-rs` and `prettier-rs` (ports, glue, units) for `Command::new`, `std::process`, `std::fs`, `std::env`, `include_str!`, `include_bytes!`, `include!`, `todo!`, `unimplemented!`:
  the only process spawn is `app/src/original.rs` (the front-door fallback, declared in READMEs and docs); `std::fs` is only in the Prettier config resolver; `include_str!` only for `emoji-regex.txt`, `es5-identifier.txt` (and test fixtures). No embedded JS engine, no vendored JS, no `node` call in any port crate. Dependencies of the port crates: oxc 0.158, serde_json, regex, napi (bridge only), `ignore` and `clap` (front door).
- Data tables are real data, not recorded results: `markdown/entities.rs` (2,222 named entities of character-entities 1.2.4), `id_chars.rs` (identifier ranges generated from `@babel/parser` and `typescript` by `scripts/gen-id-chars.mjs`), `doc-printer-rs/src/wide.rs` (get-east-asian-width), `emoji-regex.txt`, `markdown/languages.rs` (Prettier's language list).
- Fallback accounting: every path that runs the original goes through `run_with`, which appends a line to `PYTHON_ANYTHING_FALLBACK_LOG` first (`original.rs`); `report_fallbacks()` opens the log at start so a build that never falls back still reports. A case counted as Rust must produce stdout/stderr/exit equal to the recording; the glue never emits output on a decline (`Err` → `run_with_stdin` with the bytes already read). `ExitCode::SUCCESS` for the Prettier success path is right (Prettier prints nothing to stderr on success in recorded cases, and the replay compares stderr).
- ESLint glue declines before reading stdin for any flag it does not know (`parse_args(&args).ok()?`) and after for non-UTF-8, parse errors, unsupported rule options. `cli.rs` rejects `--stdin-filename` with absolute, `..`, `.git`, `node_modules`, backslash or non `.js/.mjs/.cjs` names. I ran about 100 early-error snippets (non-regex) and every one declined or matched ESLint 10.1.0 byte for byte.
- `unit` bridging of `lintStdin` and `format`: the wrapper runs ESLint's own `cli.execute` in process; the Rust port returns `Err("not ported")` on declines, which never appear in the recording by construction (see A10a-04 for the consequence).
- Prettier `lib.rs`: BOM and `endOfLine: auto` handling, whitespace-only input returning an empty string, `ACCEPTED_DIAGNOSTICS` (16 oxc messages accepted deliberately, each listed; anything else bails), `soundness::check` before printing, "comment not printed" bail. The fuzz table in `equiv/fuzz/results.md` shows these were exercised (1.8M then 2.0M runs per pass, after-fix mismatch 0 on the final JS/TS streams).
- `equiv/cases.jsonl`: 355 unique cases, extension mix js/yaml/md/ts/css/scss/less/graphql, none with empty input.
