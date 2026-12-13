---
title: "ஆறு மொழிகள்"
description: "Go, Ruby, Python, Java மற்றும் C-ல உள்ள உண்மையான code மேல python-anything end-to-end run பண்ணப்பட்ட விவரம், ஒரு call மற்றும் batch வேகத்துடன், மேலும் இந்த runs கண்டுபிடிச்ச bugs."
---

# ஆறு மொழிகள்ல உண்மையான code

python-anything support பண்ற ஒவ்வொரு மொழியிலயும் உள்ள உண்மையான code மேல end-to-end (analyze, bridge, record, port, diff, gate, bench)
run பண்ணப்பட்டது. அந்த code ஏற்கனவே இந்த machine-ல இருந்திருக்கணும்: internet-ல இருந்து download பண்ண code execute செய்யப்படல.
அதனால targets எல்லாம் install ஆன toolchains கூட வந்த standard-library modules; Java மற்றும் C-க்கு disk-ல பொருத்தமான library source
இல்லாத இடத்துல, ஒரு சின்ன facade பின்னாடி JDK மற்றும் glibc-ஏ oracle-ஆ செயல்படுது. PHP-க்கு Homebrew-ஓட PHP install பண்ற
PEAR-ஓட `XML_Util` ஒரு top-level functions facade பின்னாடி இருக்கு (PHP bridge top-level functions-ஐ மட்டும் தான் எடுக்கும்).
C#-க்கு Google.Protobuf-ஓட C# runtime (protobuf v29.0), இதோட sources-ஐ ஒரு Bazel build ஏற்கனவே இந்த machine-ஓட Bazel cache-ல
fetch பண்ணி வெச்சிருந்துச்சு; எந்த facade-உம் இல்ல, library-ஓட சொந்த public static methods-ஏ.

Ports, record ஆன cases மற்றும் extra inputs [`demo/real-world`](https://github.com/erkamyaman/rust-anything/blob/main/demo/real-world/README.md)-ல இருக்கு.

| Language | Code | Functions | Record ஆன cases | Result |
| --- | --- | ---: | ---: | --- |
| Go | Go 1.24 standard library-ல இருந்து `path` | 7 (+1 kept) | 2,642 (542 Go-வோட சொந்த test tables-ல இருந்து) | 2,642/2,642, gate pass ஆகுது |
| Ruby | Ruby 3.3-ல இருந்து `shellwords.rb` | 3 | 1,617 (446 raise ஆகுது) | 1,617/1,617, gate pass ஆகுது |
| Python | CPython 3.13-ல இருந்து `colorsys.py` | 6 | 2,400 | 2,400/2,400, gate pass ஆகுது |
| Java | ஒரு facade பின்னாடி JDK 21 (`Integer`, `Long`, `Math`, `Double.toString`, `URLEncoder`, `Base64`, `toUpperCase`) | 11 | 4,492 (226 throw ஆகுது) | 4,492/4,492, gate pass ஆகுது |
| C | ஒரு facade பின்னாடி glibc (`strtol`, `atoi`, `strtod`, `strspn`, `strcmp`, ctype) | 9 | 1,860 (6 crash ஆகுது) | ஒரு undefined-behavior case-ஐ நீக்கினதுக்கு அப்புறம் 1,859/1,859, gate pass ஆகுது |
| C | aklomp/base64 (mypyc-ஓட runtime-ல vendor ஆனது) | 7-ல 0 | - | plan மட்டும்: ஒவ்வொரு function-உம் output buffers அல்லது state struct எடுக்குது |
| PHP | ஒரு facade பின்னாடி PEAR `XML_Util` 1.4.5 (New BSD, Stephan Schmidt), PHP 8.5.12 | 7 | 1,838 (41 `TypeError` throw பண்ணுது; 286 எழுதின inputs-ல இருந்து) | 1,838/1,838, gate pass ஆகுது |
| C# | Google.Protobuf 3.29.0 `CodedOutputStream.ComputeSize.cs` (BSD-3-Clause, Google), .NET SDK 11.0.100 | 16 (+6 kept) | 2,941 (1 throw ஆகுது; 2,528 எழுதின inputs-ல இருந்து) | `known-diffs.jsonl`-ல 2 list பண்ணப்பட்டு (lone surrogates) 2,941/2,941, gate pass ஆகுது |

## வேகம்

Python, Go, Ruby மற்றும் Java-க்கான முதல் bridges ஒவ்வொரு argument மற்றும் result-ஐயும் JSON text வழியா அனுப்பிச்சு,
அது இந்த functions-ல நடக்குற வேலையை விட 10-50x அதிக செலவா இருந்துச்சு. Values-ஐ நேரடியா convert பண்ற மாதிரி அவை
மறுபடியும் உருவாக்கப்பட்டுச்சு. `bench` இப்போ calls-க்கு மட்டும் நேரம் அளக்குது (arguments ஒரு தடவை decode ஆகும், in process)
மேலும் ship பண்ணலாமான்னு சொல்லுது.

| Language | முன்னாடி ஒரு call | இப்போ ஒரு call | Original vs Rust (`bench`, geometric mean) | தீர்ப்பு |
| --- | ---: | ---: | --- | --- |
| Ruby | 6.9-9.5 µs (Fiddle + JSON) | 0.36-1.15 µs (magnus extension) | **4.4x வேகம்** (ஒரு function-க்கு 3.6-7x) | ship |
| Python | 11.7 µs (JSON) | சுமார் 0.3 µs (direct PyO3 conversion) | **1.35x வேகம்** (பெரும்பாலான calls-ல 1.5-1.9x) | ship |
| C | - | crossing இல்ல: நேரடியா link ஆகுது | 0.87x: ctype 1.1-1.4x வேகம், glibc-ஓட tuned `strtod`, `strspn`, `strcmp` 0.5-0.7x | optimize பண்ணுங்க அல்லது மெதுவானதை அப்படியே வைங்க |
| Java | சுமார் 1.7 µs (JNI + JSON) | 30-800 ns (typed JNI மற்றும் binary wire) | 0.18x | பெரிய units-ஐ port பண்ணுங்க |
| Go | 2.6 µs (cgo + JSON) | 0.11-0.42 µs (typed cgo மற்றும் binary wire) | 0.04x | பெரிய units-ஐ port பண்ணுங்க |
| PHP | - | 1.1-2.6 µs (`ext-ffi` + JSON, முதல் PHP bridge) | 0.09x (ஒரு function-க்கு 0.05-0.42x) | பெரிய units-ஐ port பண்ணுங்க |
| C# | - | 0.56-3.3 µs (P/Invoke + JSON, முதல் C# bridge) | 0.03x (ஒரு function-க்கு 0.01-0.06x) | பெரிய units-ஐ port பண்ணுங்க |

Go மற்றும் Java-ல lists, maps, structs மற்றும் பல results ஒரு type-க்கு generate ஆகுற binary wire வழியா cross ஆகுது:
Go-வோட `WordFreq` (ஒரு map) 5.1-ல இருந்து 1.0 µs-க்குப் போச்சு, `Midpoint` (ஒரு struct) 7.2-ல இருந்து 1.0 µs-க்குப் போச்சு;
Java-வோட `frequencies` (ஒரு `Map`) 8.4-ல இருந்து 1.0 µs-க்குப் போச்சு, மற்றும் `words` (ஒரு `List<String>`) 6.0 µs-ல இருந்து
0.57 µs-க்குப் போச்சு — Java-வை விடவே 1.39x வேகம்.

TypeScript (x18n core, ஒன்பது units, அதே cases-ல 27 functions): binary wire bridge செலவை சராசரியா மூணுல ஒரு பங்கு குறைச்சது
(`rangeContains` 3.6 -> 1.1 µs, `applyTextEdits` 10.4 -> 5.7 µs, `toWireRange` 5.0 -> 2.6 µs), மேலும் `buildTree` சமநிலையில இருந்து
TS-ஐ விட 2.0x வேகமா மாறுச்சு. மத்த functions எல்லாம் V8 15-600 ns-ல run பண்ற leaves: Go மற்றும் Java மாதிரியே Rust-ல இன்னும் மெதுவுதான்.

எது இதை முடிவு பண்ணுது:

- **Interpreted originals (Python, Ruby)**: Rust-க்குள்ள call போறது சுமார் 100-300 ns செலவாகும், மேலும் Rust code interpreter-ஐ விட
  ரொம்ப வேகமானது, அதனால சின்ன functions கூட ஜெயிக்குது.
- **Compiled originals (Go, JIT-க்கு அப்புறம் Java)**: original leaf function 4-90 ns எடுக்குது; ஒரே ஒரு cgo call மட்டுமே சுமார்
  80 ns செலவாகும், strings கொண்ட JNI call இன்னும் அதிகம். எந்த bridge-ஆலயும் ஒரு 5 ns function-ஐ வேகமாக்க முடியாது. ஒரே call
  நிறைய வேலை செய்யும்போது மட்டும் தான் இந்த மொழிகள்ல லாபம் கிடைக்கும்: ஒரு function-ஐ அதோட callers கூட சேர்த்து port பண்ணுங்க.
  `bench` அதைத்தான் சொல்லுது.
- **PHP**: முதல் bridge ஒவ்வொரு argument மற்றும் result-ஐயும் `ext-ffi` மேல JSON வழியா அனுப்புது, எந்த வேலையும் நடக்குறதுக்கு முன்னாடியே
  ஒரு call-க்கு சுமார் 1.1 µs. `XML_Util`-ஓட functions PHP 8.5-ல 78-102 ns எடுக்குது (`attributes_to_string` சுமார் 1.1 µs), அதனால
  எல்லாமே Rust வழியா மெதுவா இருக்கு. மத்த builds run ஆகும்போது (load average 10-16) Apple M4-ல (10 cores) `bench` வெச்சு அளக்கப்பட்டது:
  ரெண்டாவது run 0.04-0.29x கொடுத்துச்சு. தீர்ப்பு இந்த noise-ஐப் பொறுத்து மாறாது, ஆனா சரியான ratios மாறும்.
- **C**: எந்த crossing-உம் இல்ல; Rust code நேரடியா C code கூட compare ஆகுது, அதனால result port-ஓட தரத்தைப் பொறுத்தது.
- **C#**: முதல் bridge ஒவ்வொரு argument மற்றும் result-ஐயும் P/Invoke மேல JSON வழியா அனுப்புது. Google.Protobuf-ஓட size functions
  .NET 11-ல 29-87 ns எடுக்குது, மேலும் ரெண்டு பக்கமும் reflection (`MethodInfo.Invoke`) வழியா call ஆகுது — அந்த 29-87 ns-ல அதுவும் அடங்கும்.
  மத்த builds run ஆகும்போது (load average 11-20) Apple M4-ல (10 cores) `bench` வெச்சு அளக்கப்பட்டது, அதனால சரியான ratios-ல கொஞ்சம் noise
  இருக்கு; ஆனா தீர்ப்பு மாறாது.

### Batches: x18n-ஓட search

மேல உள்ள leaf ports ஒரு call-க்கு அளக்கப்பட்டது. x18n-ஓட sidebar search-ல (50,000 keys, letter பை letter type பண்ணும்போது),
`python-anything profile` run-ல சுமார் கால் பங்கு நேரம் `fuzzyScore`-ல போறதைக் காட்டுச்சு (`matched` ஒரு key-க்கு ஒரு தடவை call பண்ணுது),
மேலும் `--batch fuzzyScore:text`-ஐ suggest பண்ணுச்சு. Generate ஆன `FuzzyScoreBatch` keys-ஐ Rust-லயே வெச்சிக்குது; `port.rs`-ல உள்ள
`FuzzyScoreIndex` அவற்றை ஒரே ஒரு தடவை UTF-16-க்கு lowercase பண்ணி, ஒவ்வொரு key-லயும் இருக்கிற code units-க்கான 64-bit mask வெச்சிருக்கு,
அதனால match ஆக வாய்ப்பில்லாத பெரும்பாலான keys படிக்காமலேயே skip ஆகிடும். ஒவ்வொரு query-க்கும் TS pipeline கூட results அப்படியே
ஒரே மாதிரி இருக்கு:

| | ஒரு query-க்கு ms | TS-ஐ விட |
| --- | ---: | ---: |
| TS pipeline | 10 | 1x |
| அதே narrowing-ஓட TS | 4.1-5.4 | 2x |
| Batch, default index (ஒரு item-க்கு port, 4 cores) | 5.1 | 1.7x |
| `FuzzyScoreIndex` (masks) கொண்ட Batch, napi, 4 cores | 1.2 | 7x |
| தானே rank பண்ணுற `FuzzyScoreIndex` கொண்ட Batch, napi, 4 cores | 0.45-0.56 | 18-22x |
| அதே, wasm, 1 thread | 0.95 | 11.5x |

7x-ல இருந்து 20x போன படி: 1.2 ms-ல, 0.4 ms benchmark-ஓட சொந்த `Array.from(order, i => keys[i])`-ஆ இருந்துச்சு
(ஒரு plain loop-க்கு 0.02 ms தான் செலவு). மீதி index-ஐயே rank பண்ண விட்டதுல இருந்து வந்துச்சு:
புது query முந்தையதை extend பண்ணும்போது முந்தைய query-ஓட matches-ஐ மட்டும் rescore பண்ணுது (`s`-க்கு match ஆகாத key
`se`-க்கு match ஆகாது), ஒரு-எழுத்து queries-ஐ முதல் positions table-ல இருந்து படிக்குது, ASCII keys-ஐ bytes-ஆ score பண்ணுது,
மேலும் whole-number scores-ஐ counting sort வெச்சு order பண்ணுது. 30-byte keys-ல plain loops-ஐ விட library calls
(`memchr`, `memcmp`) அதிக செலவு வைக்கிறதை Callgrind காட்டுச்சு. லாபத்துல ஒரு பகுதி algorithm-ஆல வரது, அதனால benchmark அதே
narrowing-ஓட TS-ஐயும் run பண்ணுது: அதை விட Rust 7-12x வேகம் (wasm 5x).

மத்த மொழிகள்லயும் அதே pattern: ஒரு thread-ல original-க்கு எதிரா 4 cores-ல Rust batch, ஒரே மாதிரியான results மற்றும் errors.
Go மற்றும் Java rows ஒரு நியாயமான போட்டி இல்ல; கீழ உள்ள திருத்தத்தைப் பாருங்க.

| Language | Workload | Original (1 thread) | ஒரு call port vs original | Batch (4 cores) vs original |
| --- | --- | ---: | ---: | ---: |
| Python | fixture `slugify`, 20,000 strings | 98 ms | - | 17x |
| Ruby | fixture `slugify`, 20,000 strings | 110 ms | - | 12.7x |
| Ruby | `Shellwords.shellescape`, 50,000 mixed values | 88 ms | - | 11.8x |
| Go | fixture `Slugify`, 50,000 strings | 49 ms | 0.93x | 3.3-4.1x |
| Java | fixture `slugify`, 50,000 strings | 43 ms | 0.68x | 3.0x |

Go batch முதல்ல ஒரு thread-ஐ விட மெதுவா run ஆச்சு: port ஒவ்வொரு item-க்கும் allocate பண்ணுச்சு, Go process-க்குள்ள glibc-ஓட
allocator threads-ஐ serialize பண்ணிடுச்சு. Batch crates இப்போ mimalloc பயன்படுத்துது. ஒரு call recording தவறவிட்ட ஒரு port bug-ஐ
shellescape batch கண்டுபிடிச்சது: Ruby symbols (`shellescape(:sym)`) அவற்றோட JSON marker-ஆ திரும்ப வந்துச்சு. Port-ல fix ஆயிடுச்சு.

Go மற்றும் Java அப்புறம் 2.5x மற்றும் 1.7x-ல இருந்து 4x மற்றும் 3x-க்குப் போச்சு. Batch உள்ள, பாதி நேரம் வேலையில இல்ல:
results ஒரே thread-ல join ஆகி free ஆச்சு, Go அவற்றை ரெண்டாவது தடவை copy பண்ணுச்சு, மற்றும் Java modified UTF-8 வழியா
ஒரு string-க்கு ஒரு JNI call பண்ணுச்சு. String results இப்போ மொத்தமா திரும்பப் போகுது, எல்லா cores-லயும் Go-வோட சொந்த buffer-ல
அல்லது ஒரே ஒரு Java `char[]`-ல எழுதப்படுது. மீதி பாதி ports-ல இருந்துச்சு: ஒரு thread-ல Rust `slugify` Go-வை விடக் கொஞ்சமே
வேகமா இருந்துச்சு மற்றும் Java-வோட JIT-ஐ விட மெதுவா இருந்துச்சு. Table lookups மற்றும் intermediate string இல்லாம ASCII lowercase
பண்ணினது அதை fix பண்ணுச்சு; Java-வோட port `Σ` இருக்கிற whitespace-separated பகுதியை மட்டும் முழுசா lowercase பண்ணி final-sigma rule-ஐ
அப்படியே வெச்சிருக்கு. ஒரு call-க்கு, Go port 0.73x-ல இருந்து 0.93x-க்கும், Java port 0.46x-ல இருந்து 0.68x-க்கும் போச்சு.

**திருத்தம் (2026-11-19, [#110](https://github.com/erkamyaman/rust-anything/issues/110)).** மேல உள்ள Java `slugify` numbers சரியா நிக்கல:

- **சில text-ல port தப்பா இருந்துச்சு.** Java-வோட `Character.isLetterOrDigit` ஒரு UTF-16 unit-க்கு letters மற்றும்
  decimal digits-ஐ எடுக்கும்; port Rust-ஓட `char::is_alphanumeric` பயன்படுத்துச்சு, அது `²`, `Ⅰ`, `½`, `ि` மாதிரியான vowel signs
  மற்றும் U+FFFF-க்கு அப்புறம் உள்ள characters-ஐயும் எடுத்துக்கும். `slugify("a²b", 0)` `a-b`-க்குப் பதிலா `a²b` கொடுத்துச்சு.
  50,000 benchmark strings-ல இதுல எதுவுமே இல்ல, recording-லயும் இல்ல. Port இப்போ ஒரு UTF-16 unit-க்கான general category-ஐ
  check பண்ணுது, `record` அந்த characters-ஐ ஒவ்வொரு string trap-லயும் சேர்க்குது, மேலும் fixture 1,596/1,596 record பண்ணுது.
- **போட்டி சமமா இல்ல.** Java-வோட serial loop-க்கு எதிரா batch 4 cores-ல run ஆச்சு, timer-க்கு முன்னாடியே batch build ஆச்சு,
  மற்றும் ரெண்டு பக்கமும் 15 calls-ல best எடுத்ததைக் காட்டுச்சு. JMH, அதே inputs, அதே எண்ணிக்கை workers மற்றும் timer-க்குள்ள
  copies வெச்சு அளந்தப்போ, reporter original Java-வை 9.8 ms-ஆவும் Rust batch-ஐ 4 workers-ல 24.7 ms-ஆவும், ஒரு worker-ல
  34.1 ms மற்றும் 43.0 ms-ஆவும் அளந்தாங்க (50,000 strings, Windows, Core i5-12450H). Java original தான் வேகம். Go row-உம்
  இதே மாதிரி தான் அளக்கப்பட்டது, இன்னும் மறுபடியும் run பண்ணப்படல.

## இந்த runs என்ன கண்டுபிடிச்சுச்சு

### python-anything-ல இருந்த bugs, fix செய்யப்பட்டது

- **Floats ஒரு ULP மாறுச்சு** (Java run). `serde_json`-ஓட default float parser எப்பவும் சரியா round ஆகுறதில்ல.
  python-anything record ஆன inputs-ஐப் படிக்கும்போது அவற்றைக் கொஞ்சம் மாத்திச்சு, மேலும் generate ஆன crates மறுபடியும் மாத்திச்சு.
  சரியான port-க்குக் கூட 43 `Double.toString` cases fail ஆச்சு. python-anything-லயும் அது generate பண்ற எல்லா crates-லயும்
  (napi-rs, wasm மற்றும் JSON dispatcher) `serde_json`-ஓட `float_roundtrip` feature வெச்சு fix பண்ணப்பட்டது.
- **C crashes recording-ஐக் கொன்னுச்சு** (C run). ஒரு C function-ஓட contract-க்கு வெளிய உள்ள inputs (`isalpha(INT_MAX)`)
  glibc-ஐ segfault பண்ணிடும். C driver இப்போ ஒவ்வொரு case-ஐயும் ஒரு forked child-ல run பண்ணி `crash: SIGSEGV`-னு record பண்ணுது;
  அங்க C-ஓட behavior undefined என்பதால `diff` எந்த port behavior-ஐயும் ஏத்துக்கும்.
- **`module_function :name` கண்ணுல படல** (Ruby run). `shellwords` அதோட module functions-ஐ methods-க்கு அப்புறம் symbol arguments வெச்சு
  declare பண்ணுது; exporter-க்கு வெறும் `module_function` form மட்டும் தான் தெரிஞ்சிருந்துச்சு. இப்போ ரெண்டு forms-உம் கண்டுபிடிக்கப்படுது.
- **Untyped code-க்கு குப்பை inputs கிடைச்சுது** (Python run). `colorsys`-ல type hints இல்ல, அதனால 1,800 generate ஆன cases-ல
  1,709 `TypeError`-ஆ இருந்துச்சு. Numbers-ஆப் பயன்படுத்தப்படுற unannotated parameters (`r - g`, `max(r, g, b)`, `x < 1`) இப்போ
  Python மற்றும் Ruby-ல `number`-ஆ type ஆகுது: 94 errors மட்டும் மிச்சம் இருக்கு, எல்லாமே உண்மையானவை (`ZeroDivisionError`).
- **Floats-ஆ அனுப்பப்பட்ட ints record-ஏ ஆகல** (Python run). Python callers `1.0` அளவுக்கு `1`-ஐயும் pass பண்ணுறாங்க, மேலும் `colorsys`
  ints-ஐ அப்படியே அனுப்புது (`hsv_to_rgb(0, 0, 7)` என்பது `(7, 7, 7)`). Recording இப்போ ஒவ்வொரு நாலாவது Python case-லயும் integral
  numbers-ஐ ints-ஆ pass பண்ணுது; அது `f64`-ஆ type பண்ணப்பட்ட ஒரு port-ல இருந்த 134 mismatches-ஐ வெளிச்சம் போட்டுக் காட்டுச்சு.
- **TypeScript காலத்து messages**: "must stay in JS", "kept in TS", "characterization tests against the TS code" என்பவை
  இப்போ source language பெயரைச் சொல்லுது.
- **மறுபடியும் திறக்கப்பட்ட core classes** (`shellwords.rb`-ல `class String`) இப்போ ஒரு monkeypatching risk-ஆ காட்டப்படுது.
- **Fail ஆகவே முடியாத ஒரு test** (PHP run). `&#39;`-ஐ decode பண்ணின ஒரு port pass ஆச்சு, ஏன்னா `&#39;` இருந்த ஒரே input-ல
  `&nbsp;`-உம் இருந்துச்சு — அதோட ISO-8859-1 result UTF-8 இல்ல, அதனால PHP-ஓட பதில் record-ஏ ஆகல. Result-ஐ ASCII-ஆ வெச்சிருக்கிற
  inputs அந்த உடைந்த port-ஐ 2 cases-ல fail ஆக வெச்சுச்சு. JSON தாங்க முடியாத results-ஐ recording skip பண்ணிடும்; நீங்க நம்பியிருக்கிற
  cases `cases.jsonl`-ல இருக்கான்னு check பண்ணிக்கோங்க.

### `diff` கண்டுபிடிச்ச, port கட்டாயம் match பண்ண வேண்டிய behavior

ஒவ்வொரு வரியும் முதல் port-ல இருந்த ஒரு mismatch, record ஆன cases மூலமா பிடிக்கப்பட்டது. *fixture* எனக் குறிக்கப்பட்ட வரிகள்
ஒவ்வொரு மொழிக்கும் எழுதப்பட்ட `tests/fixtures/`-ல உள்ள சின்ன test projects-ல இருந்து வந்தவை; மீதி மேல உள்ள real-world runs-ல இருந்து.

- Go `path.Clean`: Go-வோட `lazybuf` பின்னாடி நகர்ந்ததுக்கு அப்புறம் write index-ல உள்ள byte-ஐப் படிக்குது, கடைசியா வெச்சிருந்த
  byte-ஐ இல்ல (9 cases, Go-வோட சொந்த test table-ல இருந்து).
- *fixture* Go `strings.ToLower` மற்றும் Ruby `downcase` ஒவ்வொரு rune-ஐயும் தனியா lowercase பண்ணுது: `ΣΊΣΥΦΟΣ` என்பது `σίσυφοσ`-ஆ
  மாறுது, ஆனா Rust-ஓட `to_lowercase` final-sigma rule-ஐ apply பண்ணும். Go `İ`-ஐயும் `i`-ஆ map பண்ணுது, Rust `i̇` தரும்.
- *fixture* Go strings-ஐ bytes கணக்குல slice பண்ணுது; ஒரு rune நடுவுல வெட்டப்பட்டா JSON-க்கு ஒரு byte-க்கு ஒரு U+FFFD-ஆ போகும்.
- *fixture* Ruby `slugify` negative `max`-க்கு `NoMethodError` raise பண்ணுச்சு (`slug[0, -1]` என்பது `nil`): original-ல இருந்த
  ஒரு bug, இதை port அப்படியே வெச்சிருக்கணும் அல்லது முதல்ல callers-ஐ fix பண்ணனும்.
- *fixture* Ruby `Array#sum` Kahan-Babuska summation பயன்படுத்துது மற்றும் integer 0-ல இருந்து தொடங்குது, அதனால `[-0.0].sum` என்பது `0.0`.
- Ruby `Float#to_s` 1e15-ல இருந்து மேல exponent form பயன்படுத்துது (`1e15.to_s` என்பது `1.0e+15`, `1e14.to_s` என்பது
  `100000000000000.0`); arrays உள்ள `nil.inspect` என்பது `nil`.
- *fixture* Java `\s` ASCII மட்டும் தான்; Rust-ஓட `split_whitespace` U+00A0-லயும் split பண்ணும்.
- Python-ஓட int-or-float results: `colorsys` `+`, `-` மற்றும் `*` வழியா ints-ஐ அப்படியே வெச்சிக்குது, அதனால நம்பகமான port
  `f64`-க்குப் பதிலா ஒரு சின்ன int-or-float type வெச்சு compute பண்ணுது (ints record ஆனதும் 134 cases).
- glibc `strtod("-")` எதையும் convert பண்ணாம `-0.0`-க்குப் பதிலா `+0.0` return பண்ணுது.
- PHP `html_entity_decode($s, ENT_COMPAT, 'ISO-8859-1')` `&#0;`-`&#8;`, `&#11;`, `&#12;`, `&#14;`-`&#31;`, `&#39;` மற்றும்
  `&#127;`-`&#159;` ஆகியவற்றை அப்படியே விட்டுடுது.
- PHP floats-ஐ 14 significant digits-ஓட print பண்ணுது, round ஆனதுக்கு அப்புறம் 1e-4-க்குக் கீழயும் 1e14-ல இருந்தும் exponent form-ல:
  `0.00001` என்பது `1.0E-5`, `99999999999999.9` என்பது `1.0E+14`, `-0.0` என்பது `-0`.
- *fixture* PHP-ஓட சொந்த parameter types generate ஆன wrapper-லயும் run ஆகுது: `top(0, 1)` Rust call ஆகுறதுக்கு முன்னாடியே அதே
  `TypeError`-ஐ throw பண்ணுது, அதனால port பண்ணாத function-க்கும் அந்த cases pass ஆகுது.
- *fixture* C# `null` ஒரு record அல்லது POCO parameter-க்கு `null`-ஆப் போய்ச் சேருது, original `NullReferenceException` throw பண்ணுது;
  missing fields வெச்சு compute பண்ணாம port அந்த error-ஐத் திரும்பத் தரணும்.

முதல் port-லயே handle பண்ணப்பட்டு, record ஆன cases மூலமா உறுதிப்படுத்தப்பட்டது:

- Java `Integer.parseInt` `Character.digit` வழியா எந்த Unicode decimal digit-ஐயும் (`١٢`, `２`) ஏத்துக்கும்.
- Java `Double.toString` (JDK 19+) மிகக் குறுகிய decimal-ஐ print பண்ணுது, ஆனா எப்பவும் ரெண்டு digits-க்குக் குறையாம:
  `4.9E-324`, Rust-ஓட மிகக் குறுகிய form `5e-324`.
- Python-ஓட `max(nan, 1, 2)` என்பது `nan` (பின்னாடி வர ஒண்ணு பெரிசா compare ஆகாத வரை முதல் value ஜெயிக்கும்); `-0.0 % 1.0` என்பது `0.0`.
- glibc `toupper(-128)` என்பது `128` (அதோட tables signed `char` values-ஐ ஏத்துக்கும்); base 0 வெச்ச `strtol` `077`-ஐ octal-ஆவும்,
  hex digit இல்லாத `0x`-ஐ `0`-ஆவும் படிக்கும்.
- .NET `Encoding.UTF8.GetByteCount(null)` `ArgumentNullException` throw பண்ணும், அதனால `ComputeStringSize(null)` throw பண்ணுது;
  அதைக் காப்பாத்த port `Option<String>` எடுக்குது. UTF-8 bytes-க்குப் பதிலா characters எண்ணிய ஒரு port 123 cases-ல fail ஆச்சு.

### இந்த runs காட்டின limits

- **Buffers pass பண்ற C APIs.** aklomp/base64-ஓட public functions `char *out, size_t *outlen` அல்லது `struct base64_state *`
  எடுக்குது. C bridge scalars மற்றும் `const char *`-ஐ மட்டும் தான் எடுத்துப் போகுது, அதனால காரணத்தோட எல்லாத்தையும் C-லயே வெச்சிக்குது.
  Output-buffer pattern-க்கு support தர்றது C-க்கான அடுத்த படி.
- **C macros.** base64-ஓட 51 files-ல 43 macros (`BASE64_ENC_FUNCTION(arch)`) வழியா functions-ஐ define பண்ணுது; அங்க parser
  errors report பண்ணுது, மேலும் plan அந்த units-ஐ partial-னு mark பண்ணுது. SIMD intrinsics இன்னும் ஒரு risk-ஆ சுட்டிக்காட்டப்படல.
- **Crash ஆகாத undefined behavior.** `ispunct(1000)` glibc-ஓட table தாண்டிப் படிச்சு 1 return பண்ணுது. எந்த port-உம் அதை
  copy பண்ணக் கூடாது; அந்த ஒரு case `cases.jsonl`-ல இருந்து கையால நீக்கப்பட்டுச்சு. ஒரு case-ஐ undefined-னு mark பண்ண built-in வழி இன்னும் இல்ல.
- **Dynamic typing-ஆல அதிக code செலவாகுது.** `shellwords` port எண்கள், nil, arrays மற்றும் hashes-க்காக Ruby-வோட `to_s` மற்றும்
  `inspect`-ஐத் திருப்பி எழுதுது, ஏன்னா `shellescape` எதையும் ஏத்துக்கும். `colorsys` port-க்கு Python-ஓட numeric tower தேவைப்படுது.
  ஒரு typed port சின்னதா இருக்கும், ஆனா சில callers-க்கு behavior மாறும்; எது மாறும்னு `diff` துல்லியமா காட்டும்.
- **Facades.** Java மற்றும் C runs உண்மையான JDK மற்றும் glibc behavior-ஐயும், PHP run உண்மையான `XML_Util` code-ஐயும் test பண்ணுது,
  ஆனா அந்த run-க்காக எழுதப்பட்ட facades வழியாத்தான், library-ஓட சொந்த API வழியா இல்ல. PHP facade அதோட parameters-க்கு `XML_Util`-ஓட
  phpdoc சொல்லுற native types-ஐயும் `XML_Util` constants-க்கான literal defaults-ஐயும் (`XML_UTIL_ENTITIES_XML` என்பது `1`) கொடுக்குது,
  மேலும் `$encoding` parameters-ஐயும் `attributesToString`-ஓட options-array form-ஐயும் விட்டுடுது.
- **ஒரு PHP port-ஓட அளவு.** `gate`-ஓட size check unit கீழ உள்ள எல்லா PHP files-ஐயும் எண்ணுது, இங்க facade மற்றும் முழு `XML/Util.php`
  (440 lines): 381 lines Rust, 0.9x. Port replace பண்ணுற ஏழு methods மற்றும் facade-க்கு (185 lines) எதிரா இது 2.1x, ஏன்னா port
  PHP built-ins-ஐ (`htmlentities` மற்றும் ISO-8859-1-க்கான `html_entity_decode`, `ksort`-ஓட key comparison, float to string) திருப்பி எழுதுது.
- **JSON கொண்டு போக முடியாத PHP values.** ஒரு `array` அல்லது untyped argument உள்ள இருக்கிற NaN, infinities மற்றும் `-0.0`
  port-க்கு number-ஆ இல்லாம codec-ஓட `{"$num": "NaN"}` marker-ஆப் போய்ச் சேருது; port அந்த marker-ஐப் படிக்கணும் (`XML_Util` port attribute
  values-க்கு அப்படிப் படிக்குது).
- **PHP shadow இல்ல.** Original file load ஆனதும் PHP-ஆல ஒரு function-ஐ redefine பண்ண முடியாது, அதனால `shadow` PHP units-ஐ refuse
  பண்ணுது; original files-க்குப் பதிலா generate ஆன `php/<crate>.php` require பண்ணப்படுது.
- **C#-ல lone surrogates.** ஒரு .NET string-ல lone UTF-16 surrogate இருக்கலாம் (`ComputeStringSize("\ud800")` 4 ஆகும்: encoder U+FFFD எழுதும்);
  ஒரு Rust `String`-ல இருக்க முடியாது. C# bridge அப்படிப்பட்ட string-ஐ `{"$utf16": [...]} `-ஆ அனுப்புது, ஒரு `String` parameter அதை refuse பண்ணும்,
  அதனால lone surrogates கொண்ட எழுதப்பட்ட ரெண்டு cases fail ஆகி அந்தக் காரணத்தோட `known-diffs.jsonl`-ல list பண்ணப்பட்டிருக்கு. வழியில
  அவற்றை U+FFFD-ஆ மாத்தினா இந்த ரெண்டு pass ஆயிடும், ஆனா மத்த எல்லா இடத்துலயும் இருக்கிற வித்தியாசத்தை மறைச்சிடும்.

## ஒவ்வொரு மொழியும் எப்படி run ஆகுது

| | Record | Diff | Bridge | Shadow |
| --- | --- | --- | --- | --- |
| Go | generate ஆன driver, original-க்கு ஒரு `replace` வெச்சு சொந்த module-ஆ build ஆகுது | cgo wrapper மேல அதே driver | binary wire உடன் typed cgo + original API உடன் package | original API கொண்ட package, ரெண்டையும் run பண்ணும் |
| Ruby | generate ஆன driver original files-ஐ load பண்ணுது | அதே driver magnus extension-ஐ load பண்ணுது | அதே modules-ஐ define பண்ற magnus extension | original-க்கு அப்புறம் require பண்ண ஒரு file: ரெண்டையும் `prepend` பண்ணும் |
| Java | original sources கூட compile ஆன reflection driver | JNI wrapper classes கூட compile ஆன அதே driver | binary wire உடன் typed JNI + original static methods கொண்ட wrapper classes | `<Class>Shadow` classes |
| Python | in-process driver original-ஐ import பண்ணுது | அதே driver PyO3 package-ஐ import பண்ணுது | PyO3 | original API கொண்ட module |
| PHP | generate ஆன `driver.php` original files-ஐ require பண்ணுது (இருந்தா `vendor/autoload.php`-க்கு அப்புறம்) | அதே driver generate ஆன wrapper-ஐ require பண்ணுது | `ext-ffi` மேல JSON dispatcher + original parameters-ஓட functions-ஐ அவற்றோட namespaces-ல redeclare பண்ற file | இல்ல: `shadow` PHP-ஐ refuse பண்ணுது |
| C | original-ஓட `cc -shared`, ctypes வழியா call ஆகுது, ஒரு case-க்கு ஒரு fork | Rust `cdylib` மேல ctypes | original names கொண்ட `extern "C"` functions மற்றும் ஒரு header | `-D` renames கொண்ட shadow `.c`; crate-ஓட `shadow` feature `python_anything_` names மட்டும் export பண்ணும் |
| PowerShell | generate ஆன `driver.ps1` `.psm1`-ஐ import பண்ணுது (அல்லது `.ps1`-ஐ dot-source பண்ணுது) மற்றும் record ஆன arguments-ஐ name-ஆல் splat பண்ணி ஒவ்வொரு function-ஐயும் call பண்ணுது | அதே driver generate ஆன wrapper-ஐ dot-source பண்ணுது | wrapper load ஆகும்போது Reflection.Emit வெச்சு declare ஆன P/Invoke மேல JSON dispatcher + ஒவ்வொரு function-ஐயும் அதோட original `param()` block-ஓட redeclare பண்ற `.ps1` | இல்ல: `enable` original file-ஓட கடைசியில wrapper-ஐ dot-source பண்ணுது |
| C# | project-ஓட sources கூட compile ஆன reflection driver (`dotnet build`) | P/Invoke wrapper கூட compile ஆன அதே driver | C ABI மேல JSON dispatcher + original static methods கொண்ட `<namespace>.Rust` classes | இன்னும் இல்ல: C# compile time-ல calls-ஐ bind பண்ணுது; `.Rust` classes-ஐ call பண்ணுங்க அல்லது `using` வெச்சு alias பண்ணுங்க |
