---
title: "The loop"
description: "profile, analyze, bridge, record, port, diff, bench, shadow மற்றும் gate. ஒவ்வொரு unit-உம் கடந்து போற படிகள்."
---

# The loop

ஒரு hot function-ல இருந்து முழு app வரைக்கும், ஒவ்வொரு port-உம் ஒரு நேரத்துல ஒரு unit வீதம் இதே படிகளைத் தான் கடந்து போகும். `gate` pass ஆகும்போது மட்டும் தான் ஒரு port முடிஞ்சதா அர்த்தம்.

python-anything ஒரு port-ஐ எப்படி check பண்ணுது, அதோட commands எதை முடிவு பண்ணுது, அதோட எல்லைகள் எங்க இருக்குங்கிறதைப் பார்ப்போம். [README](/)-க்குத் திரும்பப் போங்க.

## இது எப்படி வேலை செய்யுது

```
profile ──> analyze ──> bridge ──> record ──> port.rs ──> diff ──> bench ──> shadow ──> gate
 where the    what to     the Rust   what the    you or      every     faster?    both side   done means
 time goes    port first  crate and  original    your agent  recorded  the        by side in  this passes
                          wrapper    does        write it    case      verdict    production
```

Original code தான் எப்பவுமே source of truth: `record` அதை edge cases-லயும் (உங்க சொந்த inputs-லயும்) run பண்ணி, அது return பண்றதையும் throw பண்றதையும் save பண்ணும்; `diff` ஒவ்வொரு case-ஐயும் Rust மேல replay பண்ணும்; எல்லாம் match ஆகி `gate` pass ஆகுற வரைக்கும் எதுவும் ship ஆகாது. Callers ஆரம்பத்துல இருந்து கடைசி வரைக்கும் பழைய API-ஐயே வச்சிருப்பாங்க.

ஒரு முழு app-உம் unit by unit-ஆ இதே loop வழியாத் தான் போகும், ஆனா முழு program-ஐயும் நிரூபிக்கிற ஒரு சட்டகத்துக்குள்ள ([முழு app-ஐயும் port பண்ணுங்க](/docs/whole-apps/overview)):

```
analyze --whole-app ──> app record ──> app front-door ──> per unit: the loop above, then app wire ──> app lift
 shape, every           what the app    Rust owns the       gate passes, so the unit answers in         pure Rust,
 dependency, the        does from the   entry point; the     Rust: replay 100%, fallback rate down      proved by
 decisions to make      outside         original answers                                                replay
```

## The loop

| படி | Command | என்ன செய்யுது |
| --- | --- | --- |
| எல்லாம் ஒண்ணா | `python-anything go --agent claude -- python3 app.py` | Hot-path loop ஆரம்பம் முதல் கடைசி வரைக்கும்: profile பண்ணி, மிகவும் வெளிப்புற portable function-ஐத் தேர்ந்தெடுத்து (`profile` சொல்லுற இடங்கள்ல batch பண்ணி), அதை `rust/<function>-rs`-ல bridge பண்ணி, generate ஆன cases கூடவே அந்த run செய்யற calls-ஐயும் record பண்ணி, `src/port.rs`-ஐ agent கிட்ட (`claude`, `codex`, அல்லது stdin-ல prompt படிக்கிற எந்த command வேணாலும்; `--agent` இல்லன்னா `TASK.md` எழுதி நின்னுரும்) கொடுத்து, அப்புறம் build, diff, gate மற்றும் bench run பண்ணி, எல்லாம் pass ஆகி callers call பண்ணும்போது port மெதுவா இல்லாதபோது மட்டும் `enable` பண்ணும் (இல்லன்னா வேகம் எங்க இருக்குன்னு சொல்லும்: loop-ல இருந்து call பண்ண வேண்டிய batch class-ஐயோ, சேர்த்து port பண்ண வேண்டிய caller-ஐயோ சொல்லும்). கையால port பண்ணின பிறகு திரும்ப run பண்ணுங்க: முடிஞ்ச steps அப்படியே இருக்கும் |
| 0. Profile | `python-anything profile <repo> -- node bench.mjs` | ஒரு real workload-ஐ அந்த மொழியோட profiler (node, cProfile, `go test` pprof, JFR, ஒரு Ruby tracer) கீழ run பண்ணும்: inclusive time படி hot functions, அவற்றோட callers, மற்றும் எந்த loops-ஐ batch பண்ணணும்னு காட்டும்; ஏற்கனவே compile ஆன code-ஐ (numba, Cython, JAX) அங்க Rust பெருசா லாபம் தராதுன்னு சுட்டிக்காட்டும், மேலும் port பண்ணினாலும் குறையாத child processes-க்காகக் காத்திருக்கிற நேரத்தையும் காட்டும் |
| 1. Plan | `python-anything analyze <repo>` | Units, port order, `file:line` உடன் risks, unit-க்கு bridge, dependency-க்கு crate பொருத்தம், முதல்ல port பண்ணச் சிறந்தவை; `--whole-app` கூடுதலா entry points மற்றும் shape, ஒவ்வொரு dependency-உம் (import ஆனதோ declare ஆனதோ) அதோட crate உடன், pieces (ஒண்ணையொண்ணு import பண்ற units சேர்ந்து நகரும்) மற்றும் recommended பதிலோட நம்பர் போட்ட decisions-ஐச் சேர்க்கும் |
| 2. Bridge | `python-anything bridge <repo> <unit>` | Bindings (`lib.rs`, கூடவே source language load பண்ற wrapper) மற்றும் port பண்ண வேண்டிய stubs (`port.rs`) கொண்ட crate; `--batch fn:param` நிறைய `param` values-ஐ Rust-லயே வச்சுக்கிற ஒரு class-ஐச் சேர்க்கும்; `--as-json T` app வெறும் data நிரப்ப மட்டும் பயன்படுத்துற type parameter-ஐ JSON values-ஆ bridge பண்ணும் |
| 3. Record | `python-anything record <crate>` | Generated edge cases (non-ASCII, emoji, `-0`, `NaN`, floats எதிர்பார்க்கிற இடத்துல ints, ...) மற்றும் ஒவ்வொரு parameter-லயும் இருக்கிற semantic traps-ல (string length மற்றும் case, signed division, overflow edges, float printing, map மற்றும் sort order) original-ஐ run பண்ணி `cases.jsonl` save பண்ணும்; `--from-tests -- npx jest` (அல்லது `-- pytest`) original-ஓட சொந்த test suite செய்யற ஒவ்வொரு call-ஐயும் record பண்ணும்; `--float-tolerance 1e-9` numeric code-க்கு அந்த அளவுக்குள்ள floats match ஆக அனுமதிக்கும்; `--pin-clock` (TS/JS, Python) record மற்றும் diff அப்போ clock மற்றும் random numbers-ஐ நிலைநிறுத்தும், மேலும் `src/port/pinned.rs` port-க்கும் அதே மதிப்புகளைக் கொடுக்கும் |
| 3. Build | `python-anything build <crate>` | Rust பக்கத்தை build பண்ணும்: `.node`, wasm package, Python extension அல்லது shared library |
| 3. Diff | `python-anything diff <crate>` | Original-ஓட callers call பண்ற அதே முறையில call பண்ணி, record ஆன cases-ஐ Rust மேல replay பண்ணும்; mismatches-ஐ list பண்ணி, ஒவ்வொண்ணும் முதல்ல எங்க மாறுபடுது (`return`, `throw` அல்லது `call N`, `$.items[2].name` மாதிரியான JSON path, வித்தியாசத்தின் வகை, மற்றும் text-க்கு சின்ன context உடனான character) என்றும், ஒரு bug-ஆல fail ஆகுற 40 cases ஒரே வரியாப் படிக்கிற மாதிரி ஒரு சின்ன நிலையான id கீழ தனித்தனி வித்தியாசங்களையும் எத்தனை cases அதுல வருதுங்கிறதையும் காட்டும்; `--redact` எல்லாத்தையும் shapes-ஆ மட்டும் (types, lengths மற்றும் hashes; values அல்லது arguments இல்லாம) print பண்ணும், இதைத் தைரியமா issue-ல paste பண்ணலாம் இல்ல வேறொரு agent கிட்ட கொடுக்கலாம் |
| 3. Fuzz | `python-anything fuzz <crate>` | ஒரு புது seed-ல இருந்து (`--seed`, `--cases`, `--time`) புது inputs-ஐ original மற்றும் Rust வழியா அனுப்பும்; recording எதைத் தவறவிட்டுச்சுன்னு report பண்ணும், மேலும் `--keep` அந்த cases-ஐ அதுல சேர்க்கும் |
| 3. Bench | `python-anything bench <crate>` | Bridge உட்பட, record ஆன cases-ஐ original மற்றும் Rust-ல நேரம் அளக்கும் |
| 4. Shadow | `python-anything shadow <crate>` | ரெண்டையும் run பண்ணி, original-ஓட result-ஐ return பண்ணி, mismatches-ஐ report பண்ற drop-in; `PYTHON_ANYTHING_MODE=old\|shadow\|new` |
| 5. Gate | `python-anything gate <crate>` | fmt, clippy `-D warnings`, tests, `unsafe` audit, port ஆகாதது எதுவும் இல்லாதது, original-ஓட ஒவ்வொரு error path-க்கும் ஒரு record ஆன failing case, original error return பண்ற இடத்துல `unwrap`/`expect`/`panic!` இல்லாதது (`// INFALLIBLE: <why>`-ன்னு குறிச்சிருந்தா தவிர), build, API, behavior (சாதாரண cases original-ஓட output கூட match ஆகணும்; `known-diffs.jsonl`-ல உள்ள cases அவற்றுக்கான ஆவணப்படுத்தப்பட்ட Rust result-ஆக இருந்தா pass ஆகும், ஆனா அந்த வித்தியாசம் இனிமேலும் ஏற்படாம போயிடுச்சுன்னா fail ஆகும்), stale ஆகாம (`record`-க்கு அப்புறம் original மாறல) மற்றும் திருத்தப்படாம (record ஆன case edit ஆகவோ நீக்கப்படவோ இல்ல; `fuzz --keep` பின்னாடி சேர்த்த cases ஓகே) இருக்கிற recording, அளவு (original-ஓட lines-ஐ விட 3x பிளஸ் 50-க்கு மிகாம), மற்றும் [cheat guard](#what-gate-refuses-to-count). இது coverage-ஐயும் (record ஆன cases original-ஓட எத்தனை lines-ஐ run பண்ணுச்சு) report பண்ணும்; `Cargo.lock` இல்லன்னா இல்ல பழசாயிடுச்சுன்னா, மற்றும் `cargo deny` அல்லது `cargo audit` install ஆகியிருக்கும்போது advisories வந்தா fail பண்ணாம warn மட்டும் பண்ணும் |
| 6. Switch | `python-anything enable <crate>` / `disable <crate>` | Gate ஆன TS/JS, Python அல்லது PowerShell port-ஐ ஒவ்வொரு caller-க்கும் on பண்ணும், மேலும் byte-க்கு-byte திருப்பி off பண்ணும் ([Port-ஐ on மற்றும் off பண்ணுங்க](/docs/concepts/switch)) |
| 7. Report | `python-anything report <crate>` | Pull request-க்காக `report/REPORT.md` மற்றும் `report/card.svg`: match ஆன recorded cases, `bench`-ல இருந்து speedup, fallback rate, on-ஆ அல்லது off-ஆ, machine மற்றும் அதோட cores |
| Cache | `python-anything clean --dry-run` | கருவியின் [பகிரப்பட்ட Python virtual environment cache](/docs/concepts/switch) அளவை மட்டும் காட்டும் |
| Agents | `python-anything setup` | உங்க coding agents-ல MCP server-ஐயும் (`python-anything mcp`, ஒவ்வொரு step-உம் ஒரு tool-ஆ) workflow skill-ஐயும் ([`skills/python-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/SKILL.md)) register பண்ணும் |

## Hot paths: data-வை Rust-க்குள்ளயே வச்சுக்கோங்க

ஒவ்வொரு item-க்கும் ஒரு தடவை call ஆகுற port, ஒவ்வொரு item-க்கும் ஒரு தடவை bridge செலவைக் கொடுத்து JIT கிட்ட தோத்துடும். எது ஜெயிக்கும்னா loop-ஐ நகர்த்துறது தான்: `profile` அதைக் கண்டுபிடிக்கும், `--batch` items-ஐ ஒரே தடவை வாங்கி, ஒவ்வொரு call-க்கும் எல்லா items மேலயும் function-ஐ எல்லா cores-லயும் run பண்ணி typed-array results-ஐக் கொடுக்குற ஒரு class-ஐ generate பண்ணும்.

```sh
python-anything profile ../x18n -- node --experimental-strip-types $PWD/demo/x18n-search/search.ts .
# -> fuzzyScore: run-ல கால் பங்கு நேரம், `matched` ஒவ்வொரு key-க்கும் call பண்ணுது: batch பண்ணுங்க
python-anything bridge ../x18n packages/core/src/fuzzy.ts --batch fuzzyScore:text
```

```js
const search = new FuzzyScoreBatch(keys)          // ஒரு தடவை
const order = search.rank(query, 0)               // ஒவ்வொரு keystroke-க்கும்: indexes, சிறந்தது முதல்ல
```

`port.rs`-ல இருக்கிற ஒரு `FuzzyScoreIndex` struct இயல்பான loop-க்குப் பதிலா items-ஐ ஒரே தடவை தயார்படுத்துற loop-ஐப் போட்டு, தானாகவே rank (`rank`) பண்ண முடியும்: அது keys-ஐ lowercase பண்ணி ஒவ்வொண்ணுக்கும் ஒரு character mask வச்சிருக்கும், ஒவ்வொரு key-லயும் பொதுவான character-ஓட முதல் position table-ஐ வச்சிருக்கும் (ஒரே எழுத்து query என்பது ஒரே column), மேலும் கடைசி query-ஓட matches-ஐ வச்சிருக்கும் (`s`-க்கு அப்புறம் `se` type பண்ணும்போது `s` match பண்ணினதை மட்டும் மறுபடி score பண்ணும்). 50,000 keys கொண்ட x18n-ஓட sidebar search-ல, எழுத்து எழுத்தா type பண்ணும்போது, ஒரே மாதிரியான முடிவுகளோட:

| | ஒரு query-க்கு | TS கூட ஒப்பிட |
| --- | ---: | ---: |
| TS: `map(fuzzyScore)`, filter, sort | 10 ms | 1x |
| Index மாதிரியே narrowing பண்ற TS | 4.1-5.4 ms | 2x |
| அதே port, ஒவ்வொரு key-க்கும் call பண்ணினது | - | 0.2-0.4x |
| `FuzzyScoreBatch`, default index (4 cores) | 5.1 ms | 1.7x |
| `FuzzyScoreIndex` உடனான `FuzzyScoreBatch` (napi, 4 cores) | 0.45-0.56 ms | **18-22x** |
| அதே wasm கூட (ஒரு thread) | 0.95 ms | **11.5x** |

அதே narrowing பண்ற TS கூட ஒப்பிடும்போது கூட, Rust இன்னும் 7-12x வேகமானது (wasm 5x). திரும்ப வர்ற indexes-ஐ ஒரு சாதாரண loop வச்சு keys-ஆ மாத்துங்க: `Array.from(order, i => keys[i])` 20x அதிகமா, 0.4 ms எடுத்தது.

TypeScript/JavaScript, Python, Go, Ruby, Java மற்றும் Kotlin ஆகியவற்றுக்கு மட்டுமே batches கிடைக்கும் (C, PHP, C#, PowerShell மற்றும் Swift-க்கு இல்ல). கீழே, Rust batch 4 cores-லயும் original ஒரு thread-லயும் (original code எழுதப்பட்டிருக்கிற மாதிரி) ஓடுது. ஒரே முடிவுகள் மற்றும் errors (ஒவ்வொரு demo folder-லயும் benchmarks இருக்கு):

| மொழி | Workload | Original (1 thread) | Per-call port vs original | Batch (4 cores) vs original |
| --- | --- | ---: | ---: | ---: |
| TS | x18n search, 50,000 keys | 10 ms | 0.2-0.4x | **20x** |
| Python | `slugify`, 20,000 strings | 98 ms | - | **17x** |
| Ruby | `slugify`, 20,000 strings | 110 ms | - | **12.7x** |
| Ruby | `shellescape` (stdlib), 50,000 mixed values | 88 ms | - | **11.8x** |

Go மற்றும் Java தவிர்க்கப்பட்டிருக்கு: அவை original-ஐயே 4 threads-ல அதே அளவு ஈஸியா ஓட்ட முடியும், அப்படி அளந்தா Java original Rust batch-ஐத் தோற்கடிக்குது ([#110](https://github.com/erkamyaman/rust-anything/issues/110)). Batch crates mimalloc வச்சு allocate பண்ணும்: system allocator கூட Go batch ஒரு thread-ஐ விட மெதுவா இருந்துச்சு. `bridge --allocator rusty_alloc` அதுக்குப் பதிலா ஒரு pure-Rust allocator-ஐத் தேர்ந்தெடுக்கும். Demo: [`demo/x18n-search`](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-search/README.md).

## Port-ஐ on மற்றும் off பண்ணுங்க

Switch பண்றதுக்கான எல்லா வழிகளும் ஒரே இடத்துல:

| எது | On | Off |
| --- | --- | --- |
| ஒரு TS/JS, Python அல்லது PowerShell unit, அதே இடத்துல | `python-anything enable <crate>`: ஒவ்வொரு original file-லயும் குறிக்கப்பட்ட ஒரு block port ஆன functions-ஐ Rust module-க்கு திருப்பி இணைக்கும், அதனால எந்த import-உம் மாறாம எல்லா callers-உம் Rust-ஐப் பெறுவாங்க. Record ஆன ஒரு case மாறுபட்டா கூட இது மறுக்கும் (`--force` அந்த check-ஐத் தவிர்க்கும்); `go` diff மற்றும் gate pass ஆன பிறகு மட்டும் இதை run பண்ணும் | `python-anything disable <crate>`: `enable` சேர்த்த சரியான lines-ஐ மட்டும் நீக்கும், அதனால files byte-க்கு-byte முன்பு இருந்த மாதிரியே இருக்கும் |
| அந்த unit, ஒரே ஒரு run-க்கு மட்டும் | (ஒரு தடவை enable ஆனதும் இயல்பா on-ல இருக்கும்) | `PYTHON_ANYTHING_UNIT_<NAME>=original` (`<NAME>` என்பது `-rs` இல்லாத crate பெயர், upper case-ல, `-`-உம் எழுத்தோ எண்ணோ இல்லாத மற்ற எந்த character-உம் `_` ஆக எழுதப்படும்: `dedupe-rs` என்றால் `PYTHON_ANYTHING_UNIT_DEDUPE`, `fast-slug-rs` என்றால் `PYTHON_ANYTHING_UNIT_FAST_SLUG`), அல்லது எல்லா units-க்கும் `PYTHON_ANYTHING_MODE=old` |
| ஒரு shadow module (எந்த மொழியும்) | App எங்க original-ஐ import பண்ணுச்சோ அங்க இதை import பண்ணுங்க; `PYTHON_ANYTHING_MODE=new` Rust-ஐ மட்டும் run பண்ணும் | `PYTHON_ANYTHING_MODE=old`; default-ஆன `shadow`, original-ஓட result-ஐ return பண்ணி Rust கூட ஒப்பிடும் |
| ஒரு front door-ல wire ஆன unit (`app wire`) | Wire ஆன units Rust-ல பதில் சொல்லும் | `PYTHON_ANYTHING_UNIT_<NAME>=original` அந்த unit-ஓட commands-ஐ original-க்கு அனுப்பும் |
| Install ஆன ஒரு package (`package`) | அந்த platform-ஓட binary | `PYTHON_ANYTHING_MODE=old` அது சார்ந்திருக்கிற original-ஐ run பண்ணும் |

`enable` block source file-க்கு relative path வச்சு crate-ஐக் குறிக்கும், அதனால உங்க machine-ஓட எந்த path-உம் அதுல இருக்காது, மேலும் module load ஆகலன்னா original-க்கே fallback ஆகும் (`PYTHON_ANYTHING_MODE=new` இருக்கும்போது அது error ஆகும்). `record`, `diff`, `bench` மற்றும் `fuzz` original பக்கத்துக்காக unit-ஓட switch-ஐ `original`-ஆ set பண்ணும், அதனால enable ஆன ஒரு unit கூட இன்னும் original கூட அளவிடப்படும். மத்த மொழிகள் shadow module வழியா switch பண்ணும்.

ஒவ்வொரு switch-உம் log செய்யப்படுது. `enable`, `disable`, `app wire`, `app lift` மற்றும் `go` (ஒரு unit-ஐ on பண்ணும்போது) `rust/audit.jsonl`-ல ஒரு line சேர்க்கும், மேலும் pass ஆனாலும் fail ஆனாலும் ஒவ்வொரு `gate`-உம் அப்படியே சேர்க்கும்: UTC நேரம், command, unit மற்றும் crate, switch ஆன functions, gate-ஓட check மற்றும் case எண்ணிக்கை, python-anything version மற்றும் repository commit. `enable --force` `"forced": true` (`python-anything log`-ல `FORCED`) என்றும், அது தாண்டுன கடைசி diff உடன் குறிக்கப்படும். இந்த file-ல பின்னாடி சேர்க்க மட்டுமே முடியும், இதுல எந்த user name, email அல்லது absolute path-உம் இருக்காது, மேலும் port கூட சேர்த்து commit பண்ணும்படியா வடிவமைக்கப்பட்டது. `python-anything log <repo>` இதை print பண்ணும் (entries-க்கு `--json`), மேலும் `map` ஒவ்வொரு port-ஓட கடைசி switch-ஐக் காட்டும்.

## ஒரே build cache

முதலில் `python-anything clean --help` பார்க்கவும். பழைய பதிப்புகளில் இந்தக் கட்டளை
Cargo build cache-ஐ நீக்கும். இப்போது `python-anything clean --dry-run` மூலம் `python-anything/venvs` cache-ஐ
மட்டும் பார்க்கலாம். `--dry-run` இல்லாமல் இயக்கினால் அதிலுள்ள virtual environment-கள்
நீக்கப்படும். இந்தக் கட்டளை project-இன் `.venv` அல்லது Cargo build folder-ஐ நீக்காது.
தற்போதைய `build` இந்த cache-ஐ உருவாக்குவதில்லை.

Ports மற்றும் bridges ஒரே cargo target folder-க்குள்ள build ஆகும்: `CARGO_TARGET_DIR` set ஆகியிருந்தா அதுல, இல்லன்னா உங்க cache folder-ல உள்ள `python-anything/target`-ல (macOS-ல `~/Library/Caches`, Linux-ல `$XDG_CACHE_HOME` அல்லது `~/.cache`, Windows-ல `%LOCALAPPDATA%`). napi-rs, PyO3, serde மற்றும் மத்தவை ஒவ்வொரு crate-க்கும் ஒரு தடவைக்குப் பதிலா எல்லா crates-க்கும் சேர்த்து ஒரே தடவை compile ஆகும்.

Cargo ஒரு crate-ஓட library-க்கு அதோட package பெயரை மட்டுமே வைக்கும், அதனால ஒரே பெயர் கொண்ட ரெண்டு crates ஒரு shared folder-ல ஒண்ணோட library-ஐ இன்னொண்ணு replace பண்ணக்கூடும் (`docs/pitfalls.md` பாருங்க). அங்க ஒவ்வொரு package பெயரும் ஒரு crate folder-க்கு மட்டுமே சொந்தம் (`owners.json`, lock கீழ எழுதப்படுது); அதே பெயர் கொண்ட இன்னொரு crate முன்பு போலவே அதோட சொந்த `target/`-ல build ஆகும், முதல் folder போனதும் அந்த பெயரைத் திரும்பப் பெறும். ஒவ்வொரு crate-ஓட libraries-உம் அதோட சொந்த `target/release`-க்கு copy செய்யப்படும், அங்க இருந்து தான் எல்லா loaders-உம் படிக்கும். Front doors (`rust/app`) தங்களோட சொந்த `target/`-ஐ வச்சிருக்கும், ஏன்னா ஒவ்வொரு app-ஓட binary-க்கும் ஒரே பெயர் இருக்கும்.

## `bridge` என்ன முடிவு பண்ணும்

- Bridge தாண்ட முடியாத exports காரணத்தோட source language-லயே இருக்கும், மேலும் shadow module பழைய original-ஐ re-export பண்ணும். TS-க்கு:
  functions-ஐ வாங்குற அல்லது return பண்ற functions, generators மற்றும் iterators, RegExp, `instanceof` checks,
  generics (`--as-json T` app data-க்காக மட்டும் பயன்படுத்துறதை bridge பண்ணும்), மற்றும் imports, re-exports, `extends` வழியா பார்க்கும்போது functions-ஐ வச்சிருக்கிற types கொண்ட values. `--keep "name: reason"` இன்னும் சிலவற்றை (உதா: `Intl` data-ஐச் சார்ந்த code) அங்கேயே வச்சுக்கும்.
- TS types Rust types-ஆ map ஆகும்; type aliases imports வழியா resolve ஆகும், parameter types default values-ல இருந்து கணிக்கப்படும்; structured values generate ஆன binary wire வழியா தாண்டும் (wire மாதிரியாக்க முடியாத shapes-க்கு மட்டும் JSON fallback-ஆ இருக்கும்).
- JSON-ஆல `undefined`, NaN, Infinity, -0 அல்லது lone surrogates-ஐக் காட்ட முடியாது: structured values markers (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$utf16": [...]}`)-ஐ எடுத்துட்டுப் போகும், generate ஆன `index.cjs` crate-ஓட `js.rs`-ல இருக்கிற helpers வச்சு அவற்றை translate பண்ணும்.

`record` TS source files-ஐ அப்படியே run பண்ணும்: ஒரு Node resolve hook bundler-style imports-ஐ (`./errors` முதல் `./errors.ts` வரை) பின்பற்றும், repo-ல npm packages install ஆகலன்னா `--resolve-from` அவற்றை வழங்கும், மேலும் transform தேவைப்படுற TS (enums, parameter properties) `--experimental-transform-types` வச்சு மறுபடி முயற்சி செய்யப்படும்.

## `analyze` எதைப் பார்க்கும்

- Packages (`package.json`) மற்றும் source files; `node_modules`, build output, fixtures, playgrounds, tool configs ஆகியவற்றைத் தவிர்க்கும். Vue/Svelte/Astro `<script>` blocks-ல இருக்கிற imports-உம் parse செய்யப்படும்.
- **Units**: source files உள்ள ஒரு folder, அல்லது ஒரு package-ஓட source root-ல உள்ள ஒரு file.
- **Waves**: ஒரு unit import பண்றவை முந்தைய waves-ல வரும்; import cycles-ஐ ஒண்ணா சேர்த்து port பண்ணுவோம்.
- **Bridge**: unit-க்கு அல்லது அது import பண்ற எதுக்காவது Node தேவைப்பட்டா napi-rs; portable code-க்கு wasm-bindgen; UI மற்றும் editor code-ஐ JS-லயே வச்சுக்கலாம்.
- **Readiness** (எவ்வளவு safe) 100-ல இருந்து தொடங்கி கீழே உள்ளவற்றைக் கழிச்சு, 0–100-க்குள்ள clamp பண்ணும்:

  | Term | Weight |
  | --- | --- |
  | ஒவ்வொரு risk-உம் | அதோட severity weight (high 6, medium 3, low 1) × `ln(1 + count)`, அதனால ஒரு high risk 4.2 குறையும் |
  | Size | `lines / 40` |
  | Fan-in | இதை import பண்ற ஒவ்வொரு unit-க்கும் `1.5`, அதிகபட்சம் 15 |
  | Dependencies | Rust பொருத்தம் இல்லாத ஒவ்வொரு crate-க்கும் 12, table-ல இல்லாத ஒவ்வொரு crate-க்கும் 4 |
  | Tests | ஒரு test file நேரடியா import பண்ணுனா **+10**; அதோட package-ல மட்டும் tests இருந்தா **+4** (*வேறொரு* package-ல இருக்கிற test இதை பேர் சொல்லி import பண்ணுனாலும் கணக்குல வரும்) |

- **Density**: 100 lines-க்கு இருக்கிற loops மற்றும் string-offset operations எண்ணிக்கை; பயன்படுத்துறதுக்கு முன்னாடி ஒரு decimal-க்கு round செய்யப்படும்.
- **Priority** பாதி readiness, பாதி value, முழு எண்ணா round பண்ணி 0–100-க்குள்ள clamp செய்யப்படும்; இங்க value அதிகபட்சம் 100 வரை சேரும். Report-க்காக round பண்றதுக்கு முன்னாடி இருக்கிற readiness fraction-ஐ இது பயன்படுத்தும், அதனால ரெண்டு units-உம் 100-ன்னு print ஆனாலும் score வேற வேறயா வரலாம்:

  | Term | Weight |
  | --- | --- |
  | Compute | `density × 4`, அதிகபட்சம் 50 |
  | Tests | ஒரு test file நேரடியா import பண்ணுனா 30, அதோட package-ல மட்டும் tests இருந்தா 15 |
  | Size | 80-க்கு கீழே `lines / 4`, 80 முதல் 600-க்கு முன்னாடி வரை 20, 600 மற்றும் அதுக்கு மேல 10 |

- **Start here** குறைஞ்சது 20 lines-உம் குறைஞ்சது ஒரு bridgeable export-உம் கொண்ட `ready` units-ஐ எடுத்து, priority, அப்புறம் readiness (ரெண்டுமே பெரியது முதல்ல), wave (முந்தையது முதல்ல), density (அதிகம் முதல்ல) மற்றும் id அடிப்படையில வரிசைப்படுத்தி, முதல் பத்தை வச்சுக்கும். மூணுக்கும் குறைவா தகுதி பெற்றா, `ready` மற்றும் `caution` units-ல இருந்து திரும்பத் தேர்ந்தெடுக்கும். அதுவும் காலியா இருந்தா (20 lines உள்ள எந்த unit-லயும் bridgeable export இல்லன்னா) size வரம்பை நீக்கிடும். அதனால ஒரு unit 20 lines-ஐத் தாண்டுனாலே இந்த list மாறலாம்.

கீழே உள்ள ஒவ்வொரு risk-உம் plans-ல அதை உருவாக்குன lines கூட `title xN`-ன்னு வரும்; அது வழக்கமா எவ்வளவு சிக்கலானதுங்கிறதையும் ஒரு உதாரணத்தையும் இந்த table சொல்லும். `analyze` score பண்ண பயன்படுத்துற severities இவைதான்.

| Risk | Severity | எங்க அடி வாங்கும் |
| --- | --- | --- |
| String offsets மற்றும் slicing | high | TS/JS `slice`, `indexOf`, `matchAll`; Python, Ruby, PHP (`substr`, `strpos`), Java, Kotlin, C#, Go-ல string indexing மற்றும் slicing; C `strlen`, `strcpy`, `sprintf`: offsets Rust-ஓட UTF-8 bytes-ல இல்லாம UTF-16 units, characters அல்லது bytes-ல எண்ணப்படும் |
| `regex` crate-ல இல்லாத regex features | high | TS/JS, Python, Ruby, PHP, Java, Kotlin, C#, Go `regexp`, PowerShell `-match`/`-replace`: lookaround, backreferences, `y` flag |
| Runtime-ல உருவாகுற regexes | high | TS/JS, Python, Ruby, PHP, Java, C#, PowerShell: `new RegExp(pattern)`, `re.compile(s)`, literal-ஆ இல்லாத pattern |
| Dynamic code (eval, new Function, computed import) | high | TS/JS `eval`, `new Function`, computed `import()`; Python `exec`, `compile`, `__import__`; Ruby `eval`, `instance_exec`; PHP `eval`, `create_function`; PowerShell `Invoke-Expression`, `Add-Type` |
| Dynamic typing | medium | TS/JS `any`, `'key' in value`; Python `getattr`, `isinstance`; Ruby `method`; PHP `==`; Java `instanceof` மற்றும் casts; Kotlin `is`/`as`; C# `dynamic`, `is`/`as`; Go `interface{}` மற்றும் type switches; PowerShell `$script:`/`$global:` |
| Insertion-ordered maps மற்றும் object keys | medium | TS/JS `Map`, `Set`, `Object.keys`; PHP arrays; Ruby hashes; PowerShell `[ordered]` dictionaries |
| Async மற்றும் promises | medium | TS/JS `Promise` மற்றும் `async`/`await`; Python `async`/`await`; C# `async`/`await` |
| Generators | medium | TS/JS `function*`; Python, Ruby மற்றும் PHP `yield`; C# `yield` மற்றும் LINQ queries |
| Class inheritance | medium | TS/JS, Python, Ruby, PHP, Java, Kotlin, C#, PowerShell classes: `extends`, base classes, mixins மற்றும் traits |
| Reflection மற்றும் prototypes | medium | TS/JS `Proxy`, `Reflect`, `Symbol`; Python `globals`/`vars`; Ruby `send`, `is_a?`; PHP variable variables; Java `java.lang.reflect`, `getClass()`; Kotlin `::class`; C# `System.Reflection`; Go `reflect`; C function-like macros |
| Callback-shaped APIs | medium | TS/JS, Ruby, PHP, Java, Kotlin, C#, Go, PowerShell script blocks: function-typed parameters bridge-ஐ ரொம்ப chatty-ஆக்கும் |
| Exceptions | low | பத்து மொழிகளிலும்: `throw`, `raise`, `try`, Go `panic`/`recover`/`defer`, C `setjmp`/`longjmp`/`abort`/`exit`/`signal`, PowerShell `trap`/`Write-Error` |
| Number semantics | low | TS/JS `number`, bitwise operators, `Math.round`, `toFixed`, `parseInt`/`parseFloat` (மற்றும் `Number.parseInt`/`Number.parseFloat`); Python bitwise operators; PHP `/`; C# `decimal` |
| JSON round-trips | low | TS/JS `JSON`, Ruby, PHP, Go `encoding/json`, PowerShell `ConvertTo-Json`: key வரிசை, `undefined`, `NaN` |
| Integer width மற்றும் overflow | medium | Python, Ruby மற்றும் PHP `**` மற்றும் `<<`; Java, Kotlin, C# shifts, `*` மற்றும் hash codes; Go மற்றும் C shifts மற்றும் conversions: wrap ஆகுமா இல்ல panic ஆகுமா |
| Division மற்றும் modulo | medium | Python, Ruby, PHP, Java, Kotlin, C#, Go, C: negative எண்கள் மேல `/` மற்றும் `%`, Python `//` |
| Hash iteration order | high | Python `set`; Java மற்றும் Kotlin `HashMap`/`HashSet`; C# `Dictionary`/`HashSet`; Go `map` range; PowerShell `@{}` hashtables |
| Pointers மற்றும் manual memory | high | C pointers, `malloc`, `memcpy`; Go `unsafe` மற்றும் pointer types; C# `unsafe` |
| Concurrency | medium | Go goroutines மற்றும் `sync`, Java மற்றும் Kotlin threads மற்றும் `synchronized`, C# `lock` மற்றும் `System.Threading`, Python, Ruby, PHP மற்றும் C threads, PowerShell `Start-ThreadJob` |
| Null references | medium | Java, C#, PHP `null`; Kotlin nullable types; Go மற்றும் Ruby `nil`; C `NULL`; PowerShell `$null` |
| Code-ல runtime மாற்றங்கள் | high | Ruby `define_method` மற்றும் அது சார்ந்தவை, Python `Class.method = ...`, PHP `class_alias`/`runkit_*`/`uopz_*` |
| ஏற்கனவே compile ஆனவை (numba, Cython, JAX) | medium | Python: இனிமேலும் சாதாரண Python-ஆ இல்லாத decorated code |
| numpy array parameters | high | Python: `np.ndarray` arguments மற்றும் returns |
| Platform-specific C (asm, volatile, bitfields, packing) | high | C: `asm`, `volatile`, `:3` bitfields, `#pragma pack` |
| Clock மற்றும் random numbers | low | TS/JS `Date.now`/`Math.random`, Python `time.time`/`random`/`os.urandom`, PowerShell `Get-Date`/`Get-Random`/`New-Guid`: napi bridge உடனான TS/JS-ஐயும் Python-ஐயும் `record --pin-clock` cover பண்ணும்; மத்த இடங்கள்ல கையால ஒப்பிடணும் |
| Implicit output மற்றும் pipeline | medium | PowerShell: `Write-Output`, `echo` மற்றும் capture பண்ணாம விட்ட values pipeline-க்குப் போகும் |
| Case-insensitive comparison | medium | PowerShell `-eq`, `-like`, `-match`, `-contains` மற்றும் `switch` ஆகியவை case-ஐப் பார்க்காது |
| Implicit type conversion | medium | PowerShell: `[int]"abc"` மாதிரியான casts, மற்றும் integers மேல `/` double கொடுக்கும் |
| Intl மற்றும் locale-aware strings | high | TS/JS `Intl.*`, `localeCompare`, `toLocaleLowerCase`, `toLocaleString` (மற்றும் அதோட `Date`, `Time` வடிவங்கள்), `normalize("NFC")`: engine ICU data; ICU4X பெரும்பாலானவற்றை cover பண்ணும், CJK word breaks மாறுபடும் |
| Date parsing | high | TS/JS `Date.parse`, `new Date(string)`: V8-ஓட பழைய formats மற்றும் local time; date generator வச்சு test பண்ணுங்க |
| URL மற்றும் encoding APIs | medium | TS/JS `new URL`, `URLSearchParams`, `TextEncoder`/`TextDecoder`, `atob`/`btoa`: `url` crate அதே standard-ஐப் பின்பற்றுது |

`analyze` வெளியிடுற அதே 31 titles-உம், அது score பண்ற severities-உம் இவைதான்; `src/risks.rs` தான் அந்த list.

## எதை gate கணக்குல எடுக்க மறுக்கும் {#what-gate-refuses-to-count}

எதையுமே port பண்ணாம கூட ஒரு port `diff`-ல pass ஆகலாம்: ஒரு table-ல இருந்து record ஆன cases-க்குப் பதில் சொல்லலாம், fail ஆகுற tests-ஐ அழிக்கலாம், இல்ல ஒத்துப் போகுற வரைக்கும் `cases.jsonl`-ஐ edit பண்ணலாம். இவை ஒவ்வொண்ணையும் `gate` check பண்ணும்.

- **`literals`**: 8 அல்லது அதுக்கு மேற்பட்ட எழுத்துகள் கொண்ட string literals மற்றும் 5 அல்லது அதுக்கு மேற்பட்ட significant digits கொண்ட எண்கள் — original-ஓட source-ல எங்கயுமே இல்லாதவை, ஆனா port-ஓட சொந்த files-ல (bindings-ல இல்ல, `#[cfg(test)]` code-ல இல்ல) record ஆன ஒரு argument அல்லது result-க்கு சமமா இருந்தா: ஒண்ணு ரெண்டு இருந்தா பேர் சொல்லி pass பண்ணும்; மூணு அல்லது அதுக்கு மேல இருந்தா fail ஆகும், மேலும் `cases.jsonl`, `known-diffs.jsonl` அல்லது `recorded-from.json` பற்றிய எந்தக் குறிப்பும் fail ஆகும். ரெண்டின் மற்றும் பத்தின் powers-உம் float limits-உம் எப்பவும் கணக்குல வராது. ஒரு library-ல இருந்து original உண்மையில எடுக்குற ஒரு constant அந்த line-ல `// recorded-literal: <reason>` comment கூட அங்கேயே இருக்கலாம்.
- **`tests`**: crate-ஓட `#[test]` functions, assertions மற்றும் `#[ignore]`s (`src/` மற்றும் `tests/`-ல உள்ளவை) ஒவ்வொரு முறையும் `gate` pass ஆகும்போது `.python-anything/tests.json`-ல save செய்யப்படும். Tests அல்லது assertions குறைஞ்சாலோ, இல்ல ignore ஆனவை அதிகரிச்சாலோ அடுத்த run fail ஆகும்; அந்த மாற்றம் வேண்டுமென்றே செஞ்சதுன்னா, அந்த file-ஐ delete பண்ணுங்க.
- **`recording`**: `record` `cases.jsonl`-ல இருக்கிற lines எண்ணிக்கையையும் அவற்றோட hash-ஐயும் `recorded-from.json`-ல save பண்ணும். Record ஆன ஒரு line edit செய்யப்பட்டிருந்தா அல்லது நீக்கப்பட்டிருந்தா fail ஆகும்; அவற்றோட பின்னாடி சேர்க்கப்பட்ட cases (`fuzz --keep`) பிரச்சினை இல்ல.

## Port rules

ஒரு port-ஓட போது user செய்யற திருத்தங்கள் ("dates local time-ல print ஆகணும்", "காலியான input எதையும் print பண்ணாது") port கூட சேர்த்து commit பண்ணப்படுற `rust/RULES.md`-ல வச்சிருக்கப்படும். `python-anything rules <repo>` அவற்றை list பண்ணும், `rules <repo> --add "<rule>"` ஒண்ணைச் சேர்க்கும் (சரியான duplicate தவிர்க்கப்படும்; ஒரு crate folder அதோட repository-ஐக் குறிக்கும்). `go` அவற்றை `TASK.md`-ல வைக்கும், மேலும் MCP server-ஓட prompts மற்றும் instructions அவற்றை எடுத்துட்டுப் போகும், அதனால பின்னாடி வர்ற ஒவ்வொரு unit-உம் ஒவ்வொரு agent-உம் அவற்றைக் கடைப்பிடிக்கும்.

## இதால எதைப் பிடிக்க முடியாது

Pass ஆகுதுன்னா record ஆன ஒவ்வொரு case கூடவும் Rust match ஆகுதுன்னு மட்டும் தான் அர்த்தம், அதுக்கு மேல ஒண்ணும் இல்ல. Rewrites-ஐக் கடிக்குற விஷயங்கள் வழக்கமா recording-க்கு வெளிய தான் இருக்கும், அதனால எல்லைகள் எங்க இருக்குன்னு தெரிஞ்சு வச்சுக்கோங்க:

- **யாரும் record பண்ணாத inputs.** Generate ஆன cases, traps, original-ஓட test suite (`record --from-tests`) மற்றும் உங்க சொந்த `--inputs` தான் உச்சவரம்பு. உண்மையான inputs-ஐச் சேருங்க (production samples, bug reports); prod-ஐ உடைக்கிற user input-ஐ ஒரு generator யோசிக்கிறது ரொம்ப அபூர்வம்.
- **முன்னாடி நகர்ந்துட்ட original.** `record` unit-ஓட files-க்கான ஒரு fingerprint-ஐ (`recorded-from.json`) save பண்ணும்; அப்புறம் original மாறுனா, பழையபடி original என்ன செஞ்சுதோ அதை வச்சு pass ஆகுறதுக்குப் பதிலா, நீங்க திரும்ப record பண்ற வரைக்கும் `diff` stale recording-ஐ report பண்ணி exit code 1-ஓட முடியும் (எல்லா cases-உம் match ஆனாலும்), `gate` fail ஆகும்.
- **Regexes.** `regex` crate-ல lookaround அல்லது backreferences கிடையாது, மேலும் compile ஆகுற ஒரு pattern கூட non-ASCII text-ல `\w`, `\b`, `\d` மற்றும் case-insensitive matching-ஐ JS, Python அல்லது Java-ல இருந்து வித்தியாசமா கையாளலாம். `fancy-regex` மாத்துறது அல்லது pattern-ஐ மாத்தி எழுதுறது record ஆன எல்லா case-லயும் pass ஆகிட்டு, ஒரு Turkish dotless `ı` அல்லது zero-width joiner-ல இன்னும் மாறுபடலாம். Regexes பயன்படுத்துற ஒரு file-ல உள்ள ஒவ்வொரு function-க்கும் `record` regex traps-ஐ (இவை, Kelvin sign, long s, Arabic-Indic digits, line separators, final sigma) சேர்க்கும், ஆனா உங்க உண்மையான patterns-ஐயும் உண்மையான text மேல fuzz பண்ணிப் பாருங்க.
- **Runs-க்கு இடையில எது மாறுது.** `app record` original-ஐ ரெண்டு தடவை run பண்ணி எது மாறுச்சுன்னு பிரிச்சு எடுக்கும்: மாறிய values (times, ids) wildcards ஆகும்; வேற வரிசையில இருக்கிற அதே lines (hash maps, concurrency) எந்த வரிசையில இருந்தாலும் ஒப்பிடப்படும், அதனால ஒரு port சரியா அந்த lines-ஐ உருவாக்கியே ஆகணும்; வித்தியாசமான எண்ணிக்கையில இருக்கிற lines `...` ஆகும், அது எதையுமே match பண்ணும். `app record` ஒவ்வொரு வகையையும் list பண்ணும்: எல்லாத்தையும் பாருங்க, ஏன்னா ஒரு hash-order அல்லது concurrency வித்தியாசம் தான் ஒரு port-ல நிஜமாவே மாறக்கூடியது.
- **Floats.** எண்-to-text formatting மொழிகளுக்கு இடையில மாறுபடும் (`1e21`, `-0`, digit counts). Traps-ல அந்த values இருக்கும், அவை சரியா match ஆகணும்; `--float-tolerance` rounding-ஐ மட்டும் தான் மன்னிக்கும், formatting-ஐ எப்பவுமே மன்னிக்காது.
- **Output-ல இல்லாத எதுவும்.** Load கீழ timing, memory மற்றும் concurrency ஒப்பிடப்படுறதில்ல. Stdout, stderr, exit codes, எழுதப்பட்ட files மற்றும் HTTP responses தாண்டின side effects-ஐ நீங்க record பண்ணும்போது மட்டும் தான் ஒப்பிடப்படும்: `app record --effects http,smtp` வெளிய போற HTTP calls-ஐயும் email-ஐயும் பிடிக்கும், மேலும் `--db-reset`/`--db-dump` ஒவ்வொரு case-க்குப் பிறகும் database-ஓட நிலையைப் பிடிக்கும் ([Side effects](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#side-effects-email-webhooks-and-databases)). Proxy வழியா போற HTTPS calls host-ஐ மட்டும் தான் காட்டும், மேலும் app வேற வழியில அடையுற எதுவும் (ஒரு message queue, signals) இன்னும் ஒப்பிடப்படுறதில்ல.
- **வேற platforms.** ஒரு recording அதை run பண்ணின machine-ல உள்ள behavior-ஐ மட்டும் தான் நிரூபிக்கும். Type sizes, endianness அல்லது compiler-ஐச் சார்ந்திருக்கிற C target-ல வித்தியாசமா நடந்துக்கலாம்; அந்தக் காரணத்துக்காகத் தான் hardware-facing C-ஐ `analyze` C-லயே வச்சிடும்.

## ஒரு உண்மையான port-க்கு என்ன தேவைப்படும்

ஒரு சின்ன module என்பது மேல இருக்கிற loop, ஒரு தடவை. ஒரு உண்மையான application என்பது ஒரு command இல்ல: அது ஒரு வரிசையில இருக்கிற நிறைய units, மேலும் பெரும்பாலான வேலை original எங்கயுமே எழுதி வைக்காத behavior-ல தான் இருக்கு. json-server ([report](/docs/real-world/json-server)) ஒரு Rust binary-ஆ `lift` ஆகுறதுக்கு முன்னாடி ஒன்பது units, 514 record ஆன HTTP cases, ரெண்டு adapters, ஒரு front door, ரெண்டு wiring steps மற்றும் கையால port பண்ணப்பட்ட ஒரு command line தேவைப்பட்டுச்சு. அதை மெதுவாக்குனது Rust இல்ல: ஒவ்வொரு `next()`-க்குப் பிறகும் tinyhttp அதோட routes-ஐத் திரும்ப run பண்ணினது, UTF-16 positions உடனான V8-ஓட சரியான JSON error messages, `sort`-ல ICU collation, மற்றும் `Object.prototype`-ஐ அடையுற `/__proto__` ஆகியவை தான். இவை ஒவ்வொண்ணும் code-ஐப் படிச்சு இல்ல, ஒரு record ஆன case வழியாத் தான் கண்டுபிடிக்கப்பட்டுச்சு.

எது உதவும்:

- **ஒரு switch இல்ல, milestones-ஐ எதிர்பாருங்க.** Front door 100% fallback-ல தொடங்கும், wire ஆகுற ஒவ்வொரு unit-உம் அதைக் குறைக்கும். பாதி முடிஞ்ச ஒரு port கூட எல்லா case-க்கும் பதில் சொல்லும் — Rust இல்லாத இடத்துல original வழியா — அதனால ஒவ்வொரு step-லயும் இதை ship பண்ணலாம்.
- **வேகம் தான் இலக்குன்னா முதல்ல hot path-ஐ port பண்ணுங்க** ([batches](/docs/concepts/batches)): பெரும்பாலான லாபம் அடிக்கடி ஒரே ஒரு loop-ல தான் இருக்கும்.
- **உண்மையான inputs கொடுங்க.** Generate ஆன cases edge cases-ஐக் கண்டுபிடிக்கும்; உண்மையான traffic அல்லது உண்மையான files உடனான `--inputs` users நிஜமா எதை அனுப்புறாங்கன்னு கண்டுபிடிக்கும்.
- **ஒரு map வச்சுக்கோங்க** (`python-anything map`, கீழே), அப்போதான் ஒரு நீண்ட port-ஐ நிறுத்தித் திரும்பத் தொடங்க முடியும், இன்னும் என்ன மிச்சம் இருக்குன்னும் நீங்க பார்க்க முடியும்.

## Original-ஓட shape-ஐ அப்படியே வச்சுக்கோங்க

ஒரு port original-ஓட units, பெயர்கள் மற்றும் public API-ஐ அப்படியே வச்சிருக்கும்: ஒரு unit-க்கு ஒரு crate, அதே exported functions மற்றும் classes, அதே arguments மற்றும் errors. Front door original-ஓட commands மற்றும் flags-ஐ அப்படியே வச்சிருக்கும். அது தான் callers-ஐ எந்த மாற்றமும் இல்லாம switch பண்ண வைக்குது, `diff`-ஐ function by function-ஆ ஒப்பிட வைக்குது, மேலும் original-ஓட maintainers-க்கு அவங்களுக்குத் தெரிஞ்ச code பக்கத்துல Rust-ஐப் படிக்க உதவுது. Port match ஆன பிறகு design-ஐ மாத்துங்க, அது நடக்கும்போது இல்ல.

## Original கூட தொடர்ந்து update ஆகுங்க

ஒரு port தொடங்குன பிறகும் original மாறிட்டே இருக்கும். `record` unit-ஓட files-க்கான ஒரு fingerprint-ஐ save பண்ணும்; அவை மாறும்போது, ஒரு upstream மாற்றம் சத்தமில்லாம pass ஆயிடக் கூடாதுங்கிறதுக்காக `diff` ஒரு stale recording report பண்ணி (மற்றும் non-zero exit ஆகும்), `gate` fail ஆகும்.

`python-anything map` முழு port-ஐயும் ஒரே நேரத்துல காட்டும்: original-ஓட ஒவ்வொரு unit-உம், அதை port பண்ற crate-உம், Rust-ல இருக்கிற மற்றும் original-லயே வச்சிருக்கிற functions-உம், cases மற்றும் கடைசி `diff`-உம், முழு app-ஓட glue-உம் (Rust மட்டும், இல்ல இன்னும் cases-ஐ original-க்கு அனுப்புதா), இன்னும் port ஆகாத units-உம், மேலும் record ஆனதுக்குப் பிறகு original மாறியிருக்கிற ஒவ்வொரு port-உம். `map --write` இதை `rust/PORT_MAP.md`-ஆ save பண்ணும்; commit பண்ணினா, ஒவ்வொரு upstream மாற்றத்தையும் ஒரு diff-ஆக் காட்டும். CI-க்காக, எந்த recording-ஆவது stale-ஆ இருந்தா `map --check` 1-ன்னு exit ஆகும்.

ஒரு upstream மாற்றத்துக்குப் பிறகு: அதை pull பண்ணுங்க, `map` run பண்ணுங்க, அப்புறம் **changed**-ன்னு mark ஆன ஒவ்வொரு port-க்கும் திரும்ப `record` பண்ணிட்டு `diff` run பண்ணுங்க. புதுசா வர்ற mismatches தான் upstream-ல மாறிய சரியான விஷயங்கள்; அவற்றை port பண்ணுங்க.

ஒரு முழு CLI அல்லது server-க்கு, `app drift` original-ஐயும் build-ஐயும் record ஆன cases மேல replay பண்ணி, எந்த case-உம் record பண்ணாத documented examples-ஐ list பண்ணும்; அதற்கும் அதை run பண்ற ஒரு GitHub Actions workflow-க்கும் [Keep up with the original](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#keep-up-with-the-original) பாருங்க.

## அடுத்து

ஒவ்வொரு step-க்கும் தனிப் பக்கம் இருக்கு: [Profile மற்றும் analyze](/docs/concepts/analyze), [Bridge](/docs/concepts/bridge), [Record](/docs/concepts/record), [Port](/docs/concepts/port), [Diff](/docs/concepts/diff), [Bench](/docs/concepts/bench), [Shadow](/docs/concepts/shadow) மற்றும் [Gate](/docs/concepts/gate).
