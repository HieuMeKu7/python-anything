# ANALYZE, BRIDGE and the TS/JS front end  (audit id A3)

## Scope and coverage ledger

Read in full, every line, in chunks of 450-700 lines:

| File | Lines | Read |
| --- | ---: | --- |
| src/analyze.rs | 1498 | 1-1498 |
| src/bridge.rs | 2632 | 1-2632 |
| src/ts/mod.rs, deps.rs, discover.rs, exports.rs, jsdoc.rs, scan.rs, shape.rs, tsconfig.rs | 70+67+258+688+311+618+234+182 | all |
| src/walk.rs, src/crates.rs, src/lib.rs | 285+430+82 | all |
| src/crates.toml | 1377 | 1-1377 (all 258 rows) |
| tests/analyze.rs, untyped_js_types.rs, overloads.rs, state_through_calls.rs, missing_crate.rs | 1413+105+145+170+143 | all |

Also read because the questions need them: `src/risks.rs` (all 596 lines: weights, guidance, regex checks),
`DECISIONS.md`, `docs/STATUS.md`, `docs/how-it-works.md` 150-250, SKILL.md 75-130, the `loc` function of
`src/lang/syntax.rs`, `unit_detail`/start-here table of `src/report.rs`, `src/mcp_prompts.rs` 30-60.
NOT read: `codegen*.rs`, `harness.rs`, `wire.rs`, `lang/*` plugins (other auditors). Where I describe generated
code (`lib.rs`, `index.cjs`, `port.rs`) I looked at the output of `bridge` on my fixtures, not at the generators.

Method: besides reading, I copied the already-built `target/debug/python-anything` (5.0.2) into the scratchpad and
ran `analyze`, `bridge` and `record` on 16 tiny fixtures (`/tmp/claude-0/-home-user-python-anything/3155f14a-830f-5883-9a8b-e7611d724b3a/scratchpad/A3/e1 ... e16`).
No repo file was touched and no cargo command was run in the repo. I did not build the generated napi/wasm crates, so
"a no-op port passes `diff`" below is inferred from what `record` writes (`cases.jsonl`), not from a run of `diff`.
Crate names: all 134 distinct crate names in `crates.toml` exist in the sparse index (checked with
`index.crates.io`); the only non-hit was the placeholder `-`. Existence only, not "does the same job".

## Summary

- `analyze` rates code "ready" (readiness 96-100) that is full of semantic traps because the TS scan only knows a
  small list of calls. One 24-line file with a Unicode-sensitive regex, `s.length`, `[...s]`, default `sort()`, `==`,
  `toUpperCase`, local-time `Date` getters, `Math.sin/pow/exp`, `toString(2)`, `console.log` and module-level
  mutable state gets readiness 99 and zero risks (A3-01).
- `start_here` ranks by a priority that *rewards* the string-offset risk it penalises: a unit with 90 `slice/indexOf`
  calls and 15 lookbehind regexes is `ready`, readiness 55, and #1 over clean units (A3-03).
- `bridge` crosses anything it cannot see through as `serde_json::Value`: untyped-JS callbacks, objects typed by
  external or class types, one-line / generic / callable interfaces, JSDoc `{function}`. `analyze` counts them as
  bridgeable, `record` then records only throws or flattened objects, and the result is a vacuous `diff` (A3-04, A3-05).
- Rest parameters of exported classes' constructors and methods are dropped from the bridge signature; the
  recording never passes them; `record` still prints "Coverage 100%" (A3-02). Mutation of arguments is not
  recorded at all, so a no-op port of a void function that mutates its argument has nothing to fail on (A3-06).
- Silent skips: a non-UTF-8 source file (Latin-1, UTF-16 PowerShell/JS) vanishes from `analyze` without a note
  (A3-07); `src/build/`, `src/out/`... are dropped and their importers are shown as ready leaves (A3-08).
- `crates.toml` has no wrong or non-existent crate, but many `fit = "good"` rows claim equivalence that does not exist
  (moment/dayjs -> jiff, lodash -> std+itertools, minimist/yargs -> clap, fast-xml-parser -> quick-xml...) and
  `fit` has no effect on readiness unless it is `none` (A3-12).

Counts: HIGH 6 (A3-01..A3-06), MEDIUM 7 (A3-07..A3-13), LOW 3 (A3-14..A3-16). All CONFIRMED unless marked.

## Findings

### A3-01 [H3] [HIGH] [CONFIRMED] The TS risk scan misses the common JS-vs-Rust traps, so units rate "ready" at 96-100
- Where: `src/ts/scan.rs:272-338` (the only call patterns flagged), `:447-461` (operators), `src/risks.rs:498-527`
  (`regex_needs_fancy` only knows lookaround, backreferences, `y`), `src/analyze.rs:753-784` (status).
- What happens: only these raise a risk: `slice/substring/substr/charAt/charCodeAt/codePointAt/indexOf/lastIndexOf/padStart/padEnd/exec/matchAll`,
  `Math.round`, `parseInt/parseFloat/toFixed`, bitwise ops, `Map/Set/Object.keys...`, `JSON.*`, `Date.now/new Date()`/`Date.parse`,
  `Intl`/`toLocale*`/`normalize('NF..')`, `eval/new Function`, `new RegExp(x)`, regexes with lookaround/backrefs or `i` + `s`/`k`.
  Not flagged: `\d \w \s \b .` in a regex literal (the `regex` crate is Unicode by default, JS is ASCII for `\d \w \b`,
  and `\s`/`.` differ in line terminators and U+FEFF/U+0085), `s.length`, `s[i]`, `[...s]`, `split('')`, `for..of` over a string,
  `toUpperCase/toLowerCase/trim`, `.sort()` (default comparator; the `sort` guidance is only reachable through
  `OrderedCollections`), `==`, `+` on mixed types, truthiness, `Math.sin/pow/exp/...` (V8 vs libm last-ulp),
  `toString(radix)`, `toPrecision`, `String(n)`, `Number(x)`, `new Date(y,m,d)` and `getHours/getDay/getTimezoneOffset` (local time zone),
  `console.log`, `fs`/`fetch`/`process.env` side effects, module-level mutable state, `this`, getters.
- Failing scenario (run): `e1/src/text/blind.ts` (24 lines, 13 exports):
  `s.trim().split(/\s+/).length`, `s[s.length-1]`, `[...s].reverse()`, `a.sort()`, `/^\d+$/.test(s)`, `a == b`, `s.toUpperCase()`, `d.getDay()`,
  `Math.sin(x)+Math.pow(x,0.3)+Math.exp(x)`, `n.toString(2)+String(n)+n.toPrecision(3)`, `console.log`, `let counter=0; ++counter`.
  `analyze` => `loc 24, readiness 99, ready, risks [], priority 53, 13/13 bridgeable`, listed in `start_here`.
  Same for `e6/src/risky2/` (30 functions with `\s+` and `[...s].length`): readiness 98, no risk.
- Evidence: `visit_call_expression` / `visit_binary_expression` list above; test `risks.rs::detects_unsupported_regex_features`
  asserts `[\w\d]+?` is *not* a risk. The guidance text of `RegexSyntax` mentions `\w`/`\b`, but only a unit that already
  tripped lookaround ever sees it.
- Fix / verification improvement: (1) add a trap corpus fixture `tests/fixtures/traps-ts/` with one tiny file per trap above and a test that
  asserts each file produces a risk (or an explicit "no risk, by design" allow-list), so a new trap is a one-line change
  and silence is a visible decision; (2) flag as `StringOffsets`: `.length` on a string-typed or unknown receiver is too noisy, so instead
  raise a *per-unit* "Unicode" risk when any regex literal contains `\d \w \s \b .` without `u` + any string method, and a `Sort` risk on `.sort()` without comparator;
  (3) a Date-getter / console / `fs`/`fetch` "side effect or environment" risk (low, but visible); (4) a `ModuleState` risk
  when an exported function assigns or mutates a module-scope `let`/`const` container.

### A3-02 [H1/H3] [HIGH] [CONFIRMED] Rest parameters of exported class constructors and methods are silently dropped, and the recording never passes them
- Where: `src/ts/exports.rs:89-102` (`params_of` maps `params.items` only; `FormalParameters.rest` is never read; `rest: false` hard-coded).
  Functions are fine (`:266-284`).
- What happens: `export class Joiner { constructor(sep: string, ...parts: string[]) ... add(x: string, ...more: string[]) }` is bridged as
  `Joiner::new(sep: String)` and `add(&mut self, x: String)`. `python-anything.json` lists one constructor param, `rest: false`.
- Failing scenario (run, `e3`): `bridge e3 src/cls.ts` then `record`: 225 cases, `Joiner: 200`, every case is
  `{"class":"Joiner","ctor":["hello"],"calls":[{"method":"add","args":["a"]}...`, never a second argument, and the output ends with
  `Coverage: the recorded cases ran 6 of the original's 6 lines (100%)`. A port that ignores the extra arguments passes `diff`;
  after `enable`, `new Joiner('-', 'a', 'b')` silently loses `a`, `b` (extra args to the napi constructor are dropped by the generated loader).
  No note, no js_only entry, `analyze` counts the class as bridgeable.
- Fix / verification improvement: read `params.rest` in `exported_classes` (same code as `functions`); until then, if the
  oxc node has `rest` or `this_param`, put the class in `js_only` with that reason. Mechanical test: a class fixture with a
  rest constructor and method must either keep the class or record a case with 3+ arguments (assert `cases.jsonl` contains such a case).
  General guard: `record` could fail when the source's declared arity (including rest) exceeds the manifest's.

### A3-03 [H3] [HIGH] [CONFIRMED] `priority` rewards the risk it penalises; "ready" tolerates 100+ high-severity hits; Caution units appear under "safe to port"
- Where: `src/analyze.rs:865-870` (`density` adds `StringOffsets` count to loops), `:1068-1091` (`priority`, compute term up to 50 of 100 value points),
  `:738-755` (risk cost `weight * ln(1+count)`), `:780-784` (Ready = readiness >= 50), `:938-963` (`start_here` falls back to Caution),
  `src/report.rs:170-181` (start table has no Status column, intro says "safe to port").
- What happens: string-offset operations cost `6*ln(1+n)` readiness (90 hits = 27 points) but raise density linearly, and density x4 (cap 50) gives
  up to 25 priority points. Net: more string slicing => higher rank.
- Failing scenario (run, `e7`): `src/mid/` = 15 functions with 90 `slice/substring/indexOf/charAt` and 15 lookbehind regexes (60 lines):
  `status ready, readiness 55, priority 60, density 150.0` and it is **#1** in `start_here`, ahead of two clean 30-line units (readiness 99, priority 53).
  `e6`: a `caution` unit (readiness 42, 48 string-offset + 12 regex + 12 Intl hits) is #3 in the "Best first ports: safe to port" table; the table and the
  detail section never print its status. The MCP prompt `port_unit` tells the agent to "take the best first port from `start_here`" when no unit is given (`src/mcp_prompts.rs:45`).
- Fix / verification improvement: take string-offset hits out of `density` (keep loops only) or subtract the same hits from the compute term;
  add `status` to the start-here table and say "caution" explicitly; cap Ready at e.g. readiness >= 70 or "no High risk with count > 10".
  Mechanical test: property test over generated units - adding a risky call to a unit never raises its priority or its position in `start_here`.

### A3-04 [H1/H3] [HIGH] [CONFIRMED] `bridge` lets function-valued and instance-valued parameters through as JSON; `analyze` counts them as bridgeable
- Where: `src/bridge.rs:172-197` (`has_functions` is a text heuristic over *local* types only), `:238-285` (`js_only_reason`), `:420-480` (`RType::from_ts`: any unknown name => `Json`),
  `src/ts/jsdoc.rs:161-190` (`to_ts`), `src/analyze.rs:375-378`.
- Cases (all run; `analyze` says `bridgeable == exports`, `bridge` keeps nothing back unless noted):
  1. Untyped JS (`e16/src/u.js`): `use(plugin){return plugin(1)}`, `each(items, fn)`, `emit(bus, name){bus.emit(name)}` => `plugin: serde_json::Value`; readiness 100, 3/3 bridgeable, #1 `start_here`.
  2. External / class types (`e2`, `e4`): `log(l: Logger)`, `emit(e: EventEmitter)`, `when(d: Date)`, `bytes(b: Buffer)`, `fromCfg(c: Config)` where `Config` is an exported class with a method, `make(): Config`. All `serde_json::Value`. `Date/Buffer/Map/Set` have codec markers; `Logger`, `EventEmitter`, user classes lose methods and prototype.
  3. Interfaces `has_functions` cannot see (`e8`): one-line `interface Svc { run(x: number): number }` (`lines().skip(1)` skips the only line), generic method `map<T>(x: T): T` (`head` contains `<`), call signature `(x: number): number` (empty head), construct signature `new (x: number): object`, and `interface HasK { k: K }` with class `K`. `analyze`: 6/6 bridgeable; `bridge`: all five functions bridged, only the class is listed.
  4. JSDoc (`e14`): `@param {function} cb` and `@param {function(number): number} cb` become type `unknown` (`to_ts` rejects them, the caller falls back to `unknown`), bridged as JSON; only capital `{Function}` is kept. Also JSDoc/.d.ts types are trusted with no provenance note (`@param {number} n` on a function that also handles strings => `f64`).
- Failing scenario: after `enable`, a caller passing a callback, logger or class instance reaches Rust as `{}` / `{"v":3}`; the port cannot call it. This is silent API change (X1 in DECISIONS says these are exactly what `bridge` must keep).
- Fix / verification improvement: default-deny. A parameter/return whose named type is not (a) a primitive, (b) a local/workspace type shown to be data-only, (c) an allow-list (`Date`, `Map`, `Set`, `Uint8Array`, `Buffer`, `Error`, `Record`, `Array`, `Promise`, `Partial`...), stays in JS with the reason "type `X` not known to be data". For untyped JS, a parameter that is *called* in the body (`p(...)`, `p.method(...)`) is `js_only`. Replace `has_functions` text scanning by parsing interface members with oxc (`TSMethodSignature`, `TSCallSignatureDeclaration`, `TSConstructSignatureDeclaration`, generics). `to_ts`: map `function`, `function(...)` to a function type. Test: one fixture file per case above, asserting `js_only` contains the export.

### A3-05 [H1/H6] [HIGH] [CONFIRMED] Recordings of such functions are vacuous and nothing says so
- Where: `record` output (`src/main.rs:1125` prints only the total `(N threw)`), DECISIONS L7 (both-throw = agreement).
- Failing scenario (run, `e4`): `fromCfg(c: Config, n)` -> `Recorded 370 cases (169 threw)`: all 169 `fromCfg` cases are `"error":"c.get is not a function"`; `make()` records `{"v":3}`, the class instance flattened to a plain object including its private field. A port returning `{"v":3}` for `make()` matches; real callers then call `.get()` on a plain object. Same for `use(plugin)` in `e16` (every case throws `plugin is not a function`). Output still says `Coverage ... 100%`. (`this`-parameter functions behave the same: see A3-10.) I did not run `gate`; I found no all-throw check in `src/harness.rs`, `src/gate.rs`, `src/recording.rs` (grep for "threw"/"all cases"/"never").
- Fix / verification improvement: per-function success floor in `record`: print `fn: 169/169 cases threw` and exit non-zero (or `--allow-throws`) when a function has fewer than e.g. 10% non-throwing cases; make `gate` fail on a recording where any function has 0 successful cases. Codec: encode class instances with a `$class` marker (constructor name) so a plain object does not match an instance. Mechanical test: the `e4` fixture must make `record` fail or warn.

### A3-06 [H1] [HIGH] [CONFIRMED path; no-op port not run] Mutation of arguments is not recorded: a no-op port of a void mutator passes
- Where: case schema (`cases.jsonl` has `args`, `ok`/`error` only), bridge passes arrays/objects by value (`Vec<f64>`, `Json`), `bridge.rs` has no check; DECISIONS "Known limits" mentions mutation only for shadow.
- Failing scenario (run, `e13`): `export function mutate(a: number[]): void { a.push(1); a.sort(...) }`, `fill(o){o.n=99}`: 228 cases, each `{"fn":"mutate","args":[[1000000,1000,2]],"ok":{"$undefined":true}}`; the post-call argument is not stored. `pub fn mutate(a: Vec<f64>) -> Result<(), String> { Ok(()) }` matches every case. After `enable`, callers' arrays are no longer mutated (the napi/wasm argument is a copy).
- Fix / verification improvement: record `args_after` (the codec-encoded arguments after the call) and compare it; for bridged functions that mutate, either keep in JS or generate `&mut` signatures with write-back. Cheap detection in `bridge`: parameter assigned to / `.push/.splice/.sort/.reverse/.set/.delete` on a parameter, or a void return with an array/object parameter => note or `js_only`. Mutation self-test: replace the port body with `Ok(())` for the `e13` fixture and assert `diff` fails.

### A3-07 [H6] [MEDIUM] [CONFIRMED] A source file that is not valid UTF-8 is silently dropped from `analyze`
- Where: `src/analyze.rs:299` (`std::fs::read_to_string(...).ok()?`), `:525` (`let Some(f) = &facts[i] else { continue }`), `:359-361` (same in `check_bridgeable`). All languages share it.
- Failing scenario (run, `e5`): `src/u/latin1.js` (contains `eval(s)`, `new RegExp(s)`, `slice`, a Latin-1 `\xE9`) and `src/u/other.js` (UTF-16 with BOM): unit `src/u/` => `loc 0, readiness 100, ready, risks [], exports 0`, no parse-error note, `summary.source_files = 3`, `parse_errors 0`. The byte-identical UTF-8 file as `src/v/` is `blocked` (dynamic code), readiness 83. Windows PowerShell scripts saved from the ISE are UTF-16; legacy Java/C/JS are often Latin-1.
- Fix / verification improvement: count unreadable files as `parse_errors` (so the unit is `caution`, "results partial"), add a warning "N files are not UTF-8 and were not analysed"; try `encoding_rs` Latin-1/UTF-16 decode for the scan. Test: the `e5` fixture.

### A3-08 [H3] [MEDIUM] [CONFIRMED] Folders named `build`, `out`, `examples`, `target`, `coverage`, `fixtures`, `playground`, `dist` are dropped at any depth, and importers get a wrong explanation
- Where: `src/ts/discover.rs:47-59,67-70`; note text `src/analyze.rs:800-809`.
- Failing scenario (run, `e12`): `src/build/plan.ts` uses `eval`; `src/main.ts` imports `./build/plan`. `analyze`: 1 unit, `src/main.ts` ready 100, "Leaf: imports no other unit", note "1 import uses aliases or virtual modules and was not followed" (the file exists; it is excluded). The eval unit does not appear anywhere (`units: 1`, no warning). Also `.config.` in the file name drops `app.config.ts` (Angular product code), and a `test`/`tests`/`e2e` path segment turns `src/test/` helpers into test files.
- Fix / verification improvement: when a relative import resolves to an existing but excluded file, say so ("imports `src/build/plan.ts`, which analyze skips (folder `build`)") and do not call the importer a leaf; restrict `SKIP_DIRS` for `build/out/examples` to the package root level (or only when a `package.json` lists them as output). Test: `e12`.

### A3-09 [H3] [MEDIUM] [CONFIRMED] Browser-only and I/O code is "ready", bridged with wasm-bindgen and told it is "portable"
- Where: `src/ts/scan.rs:62-70,484-493` (`Platform::Browser` set, never read anywhere: `grep Platform::Browser` finds only the insert), `src/analyze.rs:871-887`.
- Failing scenario (run, `e11/src/dom/a.ts`): `document.getElementById`, `window.location.href`, `localStorage.setItem`, `await fetch(u)`: `platforms ['browser']`, `ready 97`, bridge `wasm-bindgen`, note "Portable code: wasm-bindgen keeps it running in browsers and Node", in `start_here`. A Rust port has no DOM without `web-sys` and this code does not run in Node at all. `fetch`, `setTimeout`, `XMLHttpRequest` are not in `BROWSER_GLOBALS`.
- Fix: treat `Platform::Browser` as `keep` or `caution` with note "needs web-sys / stays in JS"; do not emit the "Portable" note when `Browser` is in platforms.

### A3-10 [H3] [MEDIUM] [CONFIRMED] Bridged signature differs from the original in ways nothing reports: `this`, module state, defaults, null/undefined
- Where: `src/ts/exports.rs:292-306` (`this_param` ignored), `:243-264` (`default` never filled; `p.initializer.is_some()` => optional), `src/bridge.rs:428-445`.
- Run (`e2`): (a) `export function useThis(this: {x:number}, y: number)` is bridged as `use_this(y: f64)`; the `this` is gone. (b) `let counter = 0; export function next(){return ++counter}` and `bump(by = 5)` become `next() -> f64`, `bump(by: Option<f64>)`: the port must own a second copy of `counter`, other JS functions of the module that read `counter` diverge after `enable`; the default `5` is not written in the stub, only `Option`. (c) `string | null | undefined` (return) collapses into `Option<String>`; the generated napi code returns `undefined` for `None` (`Either::B(())`), so an original `null` result can never be produced (PLAUSIBLE: from the generated code, not run). `diff` would fail loudly, which pushes an agent toward `known-diffs.jsonl`.
- Fix: put functions with a `this` parameter in `js_only`; emit `/// default: 5` into the stub from `p.initializer`; detect module-scope `let` mutated from an exported function and note it; map `T | null | undefined` to a 3-state type or keep it.

### A3-11 [H6] [MEDIUM] [CONFIRMED] Export shapes the parser does not know are silently not exports; the plan then says "nothing a port could call"
- Where: `src/ts/exports.rs:349-393` (no `ExportDefaultDeclaration`; `export const f = memo(...)` returns `None`; classes only via `export class`), `:406-457` (`commonjs_exports`: `exports.x = function(){}`, `module.exports.x = () => ..`, `module.exports = fn` return nothing).
- Failing scenario (run): `e2` - `export default function dflt` and `export const wrapped = memo(...)` absent from `exports` (`16` counted, no mention, not in `js_only`). `e15` - a CommonJS `lib/` with `exports.parse = function parse(s){...}`, `module.exports.fmt = (n)=>...`, `module.exports = parse`: `analyze` => `ready 89, exports 0, bridgeable 0`, `start_here []`, and the report's text "No unit exports anything a bridge can carry yet: the units below expose constants, types or nothing a port could call" (`src/report.rs:~150`) is untrue; `bridge` says "exports no functions". The ESLint/Prettier runs in STATUS used `module.exports = {a, b}` which is covered.
- Fix: parse these forms, or list unrecognised export statements in `js_only` ("export default ...: not read"). Test: one fixture per form.

### A3-12 [H2/H3] [MEDIUM] [CONFIRMED] `crates.toml` `fit = "good"` claims equivalence the crates do not have, and `fit` barely affects the verdict
- Where: `src/crates.toml`; `src/analyze.rs:727-736,745` (`partial` and `good` have zero penalty and no note; only `none` blocks, `unknown` costs 4).
- Overclaims (each says "A maintained crate does the same job"): `dayjs, date-fns, luxon, moment` -> `jiff` (l.155-158; moment/dayjs format tokens, lenient non-ISO parsing, mutability, locale are all different); `lodash, lodash-es, es-toolkit, radash` -> `std, itertools` (l.185-188; `_.merge/get/template/debounce/isEqual` have no std counterpart); `cac, commander, yargs, minimist, citty` -> `clap` (l.69-71; minimist is a permissive arg parser, clap is strict); `fast-xml-parser, xml2js, sax` -> `quick-xml` (l.135-138; the first two return JS objects, quick-xml is a pull parser); `picomatch, minimatch, micromatch` -> `globset` (l.48-51; globset has no extglob or negation, the note says "check edge cases"); `pino, debug, consola, winston` -> `tracing` (l.180-183; output format and `DEBUG` env namespace differ); `marked, markdown-it, remark` -> `pulldown-cmark, comrak` (HTML differs by flavour/plugins); `oxc-parser, @babel/parser, acorn, espree` -> `oxc` (Babel AST != ESTree != oxc_ast); `jsonwebtoken, jose` (jose also does JWE/JWK); `ora, listr2` -> `indicatif` (listr2 is a task runner); python `rich` -> `owo-colors` (l.410), `dateutil/pendulum/arrow` -> `jiff` (l.400), `jinja2` -> `minijinja` "Same template language" (l.392; MiniJinja is a subset), `passlib` -> `argon2, bcrypt` (l.480); ruby `kramdown, redcarpet` -> comrak (own syntaxes); go `dlclark/regexp2` -> `fancy-regex` good (l.765, regexp2 is .NET syntax); csharp `Microsoft.Extensions.Configuration` -> `config, figment` good.
- Also: `bcrypt, bcryptjs` -> "argon2, bcrypt": argon2 is another algorithm, a port to it breaks stored hashes. `php symfony/yaml` -> `serde_yaml` (l.1014): that crate is `0.9.34+deprecated` on crates.io (the rest of the table uses `serde_yaml_ng`). `remade-ffmpeg`, `rusty-opus`, `rusty_mp3` exist in the index; I did not evaluate their claims ("covers a subset of codecs", "young").
- Fix: downgrade the rows above to `partial` with a one-line "what differs"; add a `fit` penalty (e.g. 2 for partial) or at least a unit note "uses `moment` (partial: jiff)". Add a test that every `good` row has no note starting with "check"/"differ". Also `table()` (`src/crates.rs:19-22`) returns an empty table if `crates.toml` fails to parse (`unwrap_or_default`), which would turn every `none` into `unknown` silently; it is covered only by the unit test, so make it `expect` or print a warning.

### A3-13 [H3] [MEDIUM] [CONFIRMED] `analyze` and `bridge` still disagree on duplicate export names; `bridge --force` of a blocked/keep unit leaves no record
- Where: `src/analyze.rs:350-411` vs `src/bridge.rs:1509-1519`; `src/bridge.rs:1343-1350`, manifest fields `:122-160` (no `forced`).
- Run (`e10`): folder `src/u/` with `a.ts` and `b.ts` both exporting `parse`: `analyze` => `ready, 4/4 bridgeable`, `start_here ['src/u/']`; `bridge src/u/` => "`parse` is defined twice". Loud, but it is the same class as the pitfall "analyze suggested a unit bridge refused" and the shared rule was not moved into `ts_functions`.
- `bridge --force` (MCP `force: true`, `src/mcp.rs:522`) bridges a unit marked `blocked` (e.g. `eval`, `svelte`) or `keep`; the manifest, README, `report`, `gate` and `audit.jsonl` do not record that the plan said no (audit.jsonl logs `forced` for `enable` only).
- Fix: put the duplicate-name check into the shared function that `check_bridgeable` uses; add `forced_over: "blocked: <reason>"` to the manifest and have `gate`/`report` print it.

### A3-14 [H3] [LOW] [CONFIRMED] Risk sample lines point at the start of a method chain
- Where: `src/ts/scan.rs:179-186` (`line(span)` uses `it.span.start`, which for `a\n.trim()\n.slice(1)` is the line of `a`).
- Run (`e11/src/chain/a.ts`): `.slice(1)` is on line 5, the sample says `src/chain/a.ts:2`. Fix: use the member property span for calls.

### A3-15 [H2] [LOW] [CONFIRMED] Docs and messages drift
- `docs/how-it-works.md:232` says "the same 31 titles analyze can emit"; `Risk` has 34 variants (`SwiftTraps`, `GraphemeStrings`, `DoubleFormatting` are in neither the table nor the count).
- `src/analyze.rs:686` "no source files of a supported language (TS/JS, Python, C, Go, Ruby, Java, Kotlin, PHP, C#, PowerShell)" omits Swift; a test pins the string.
- `analyze` `summary.ready` counts units with `exports 0` (declaration-only files, unrecognised CJS) as "ready"; the headline number overstates what can be bridged.
- Fix: a doc test that counts `Risk` variants and `[[lang]]` blocks and compares with the prose.

### A3-16 [H3] [LOW] [WEAK] Minor heuristics
- `loc` counts physical non-comment lines (`src/lang/syntax.rs:49`): a minified file is `loc 1` (size penalty 0, density huge); `MIN_CANDIDATE_LOC` keeps it out of `start_here`, but only because of the size floor.
- `scan::platform_of` treats any import named `events`, `url`, `util`, `buffer`, `path` as a Node builtin even when it is an npm package of that name.
- Unreadable `tsconfig.json` / `extends` into `node_modules` is ignored without a note; imports of `./x.json`, `./x.css` are counted as "aliases or virtual modules" (wrong reason, JSON data silently not part of any unit).
- `shape::convert` maps `keyof T` / `unique symbol` (`TSTypeOperatorType`) to the shape of `T`, so generated inputs for a `keyof Foo` parameter are objects, not strings; the recorded cases then mostly throw on both sides (not run; `bridge` itself maps `keyof typeof o` to JSON).

## Verification improvements for this area (ranked)

1. **Trap corpus with a "silence is a decision" test** (A3-01): `tests/fixtures/traps-ts/*.ts`, one per semantic trap, test asserts a risk is raised or the trap is on an explicit allow-list. Cheapest, catches every future gap.
2. **Mutation self-tests on the loop** (A3-02, A3-05, A3-06): on 4 fixtures (rest-arg class, callback param, class-instance return, mutating void function) replace the port body with a no-op / constant and assert `diff` fails; today all four would pass or be vacuous. Add the "per-function success floor" and `args_after` to the recording.
3. **Default-deny type crossing** (A3-04): any named type that is not demonstrably data stays in JS; untyped parameters that are called in the body stay in JS. One test per case in `e2/e8/e14/e16`.
4. **Priority property test** (A3-03): adding a risky call never improves rank; Ready requires no High-severity risk with count above a threshold; show status in the start table.
5. **Silent-skip counters** (A3-07, A3-08, A3-11): `analyze` prints "files not analysed: N (not UTF-8: ..., excluded folder: ..., export shapes not recognised: ...)" and `--json` carries the same numbers; a test per cause.
6. **Single source of truth bridge/analyze** (A3-13): move duplicate-name, `this`, rest, default-export checks into `bridge::ts_functions` so both commands judge the same list.
7. **crates.toml lint** (A3-12): CI test that every `good` row has no hedging note, every crate name resolves (offline snapshot of names), no deprecated crate (`serde_yaml`).

## Things checked and found sound (so nobody re-checks them)

- Determinism of `analyze`: unit order (sorted by id), `BTreeMap` for dependencies/risks, tie-breaks end in `id`; no HashMap iteration reaches output; `waves` (Tarjan) matches the test and a hand check. Path separators normalised.
- `--keep` is honoured over `js_only_reason`, validated against the unit's names (`check_keep`), reason recorded in the manifest; `--as-json` validated; `bridge` refuses a non-empty crate folder and bad crate names; `Keep`/`Blocked` need `--force` (the override just is not recorded, A3-13).
- Overload handling (`tests/overloads.rs`) and state-through-calls for Java/Kotlin (`tests/state_through_calls.rs`) do what the pitfalls say; TS has no equivalent (A3-04 is the TS counterpart, `calls` is only filled for Java/Kotlin, as STATUS says).
- `number -> f64` for integers is documented (L4); `Option` for optional params, `Promise<T>` unwrapping and async handling produce the signatures the notes describe; `&mut self` for class methods is generated; keyword/ident escaping and crate-name validation are tested.
- `script_of` keeps line numbers for `.vue/.svelte/.astro` (tests plus my reading); BOM handling in `package.json`; `tsconfig` `paths` longest-prefix rule and `extends` depth limit.
- Regex helpers: `regex_folds_differently` and `regex_needs_fancy` do what their tests say, and the false-positive direction (letters in group names) only over-warns.
- All 134 crate names in `crates.toml` exist; no duplicate `names`/`prefixes` within a language.
- Timing/locale/cwd: nothing in my files reads the clock, locale or cwd; the one environment dependence is the parent-`.gitignore` rule in `walk.rs`, which is documented and tested.
