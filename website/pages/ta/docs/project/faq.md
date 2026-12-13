---
title: "FAQ"
description: "என் code-ஐ தானா மாற்றி எழுதுமா? Rust எப்பவுமே வேகமா இருக்குமா? என் floats match ஆகுமா? பொதுவான கேள்விகளுக்கான பதில்கள்."
---

# FAQ

python-anything பத்தி மக்கள் கேட்குற கேள்விகள். [README](/)-க்குத் திரும்பிப் போங்க.

## FAQ

**இது என் code-ஐ தானா மாற்றி எழுதுமா?** இல்ல. எதை நகர்த்தணும்னு கண்டுபிடிக்கும், bridge-ஐ generate பண்ணும், original என்ன செய்யுதுன்னு record பண்ணும், அதுக்கு எதிரா Rust-ஐ check பண்ணும். நீங்களோ உங்க agent-ஓ `port.rs`-ல Rust எழுதுவீங்க; `diff`-உம் `gate`-உம் அது எப்போ சரின்னு முடிவு பண்ணும்.

**Output-ஐ மட்டும் இல்லாம side effects-ஐயும் ஒப்பிடுமா?** Stdout, stderr, exit code, app எழுதுற files மற்றும் HTTP responses எப்பவுமே ஒப்பிடப்படும். நீங்க கேட்டா outgoing HTTP calls (webhooks, APIs), email மற்றும் database-உம் ஒப்பிடப்படும்: `app record --effects http,smtp` local fakes-ஐ run பண்ணி, ஒவ்வொரு case-லயும் எது அவற்றை எட்டுச்சுன்னு வரிசையா record பண்ணும்; `--db-reset` மற்றும் `--db-dump` ஒவ்வொரு case-க்கு முன்னாடியும் database-ஐ reset பண்ணி, அப்புறம் அதன் state-ஐ record பண்ணும். Replay அதையும் ஒப்பிடும், அதனால அதே JSON-ஐ return பண்ணாலும் ரெண்டு தடவை email அனுப்புற, இல்ல வேற rows எழுதுற rewrite அந்த case-ல fail ஆகும். [Side effects](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#side-effects-email-webhooks-and-databases) பாருங்க.

**Rust code fail ஆனா என்ன ஆகும்?** Caller-ஓட மொழியில ஒரு சாதாரண error-ஆ திரும்பி வரும், ஒருபோதும் crash ஆகாது. ஒரு port `Result`-ஐ return பண்ணும், மொழி அனுமதிக்கிற இடத்துல `Err("TypeName: message")` அந்த type-ஐ raise பண்ணும்:

| மொழி | `TypeName` என்பது | தேடப்படுவது | இல்லன்னா |
| --- | --- | --- | --- |
| Python | ஒரு dotted class path | module import செய்யப்படும் (`mypkg.errors.ParseError`) | `ValueError` |
| Ruby | ஒரு constant அல்லது `::`-ஆல் பிரிக்கப்பட்ட class path | `::` path வழியா `Object` கீழே (`Errors::ParseError`) | `RuntimeError` |
| JavaScript | ஒரு built-in error பெயர் | `globalThis` (`TypeError`, `RangeError`, …) | `Error` |
| Go | ஒரு type அல்ல: அந்த string தான் `error` value | — | — |
| Java, Kotlin | ஒரு bare அல்லது package-qualified class | JDK packages, அப்புறம் அதோட சொந்தம் | `RuntimeException` |
| C# | ஒரு முழு .NET type பெயர் | load ஆன ஒவ்வொரு assembly-யும் (`Acme.Errors.ParseError`, ஒரு nested type `Acme.Parser+ParseException`-ஆக) | `InvalidOperationException` |
| PHP | `\` separators கொண்ட ஒரு class பெயர் | `class_exists`, மேலும் அது ஒரு `Throwable`-ஆ இருக்கணும் | `RuntimeException` |
| PowerShell | ஒரு .NET type பெயர் | `-as [type]`, மேலும் அது ஒரு `Exception`-ஆ இருக்கணும் | `RuntimeException` |

Message-ஐத் தாண்டிப் பெயர்களும் முக்கியம்: பல drivers text கூட சேர்த்து error type-ஐயும் ஒப்பிடும், அதனால `Acme.Errors.ParseError` raise பண்ற original-க்கு எதிரா `Err("ParseError: bad")` text match ஆனாலும் அந்த cases-ல fail ஆகும். எப்படியும் Rust code panic ஆனா, bridge அதை boundary-லயே பிடிச்சு ஒரு error-ஆ return பண்ணும் ("Rust panic: ..."). Original throw பண்ற இடத்துல `unwrap`, `expect` அல்லது `panic!` use பண்ற port-ஐ `gate` fail பண்ணும், மேலும் ஒவ்வொரு error path-க்கும் record ஆன ஒரு failing case தேவை, அதனால மத்த எந்த output-ஐயும் போலவே errors-உம் original-க்கு எதிரா check செய்யப்படும்.

**என் app-ஓட API மாறுமா?** இல்ல. Callers அதே functions-ஐத் தான் import பண்ணும் (இல்லன்னா நீங்க நம்பிக்கை வளர்க்கிற வரை ரெண்டையும் run பண்ணி original-ஓட result-ஐத் தர்ற shadow module-ஐ).

**Rust எப்பவுமே வேகமா இருக்குமா?** இல்ல, python-anything அதை வெளிப்படையா சொல்லும். ஒரு item-க்கு ஒரு தடவை call செய்யப்படுற சின்ன function Rust-ல அடிக்கடி மெதுவா இருக்கும், ஏன்னா ஒவ்வொரு call-உம் ஒரு bridge-ஐத் தாண்டிப் போகணும்; V8, JVM மற்றும் Go அந்த மாதிரி functions-ஐ nanoseconds-ல run பண்ணும். `profile` அதைச் சுத்தி இருக்குற loop-ஐக் கண்டுபிடிக்கும், `--batch` முழு loop-ஐயும் நகர்த்தும், நீங்க ship பண்றதுக்கு முன்னாடி `bench` ஒரு தீர்ப்பு தரும். ஏற்கனவே numba, Cython அல்லது JAX-ஆல compile ஆன code-உம் machine code-ஆகத் தான் run ஆகுது: அதை port பண்றதால பெரிய speed கிடைக்காதுங்கிறதால `profile`-உம் `analyze`-உம் அதைக் குறிச்சுக் காட்டும்.

**என் எல்லா tools-க்கும் இதை காட்டி எல்லாத்தையும் Rust-ல பெற முடியுமா?** ஒரே step-ல முடியாது. `go` நீங்க run பண்ற command-ல நேரம் எடுக்குற அந்த ஒரு function-ஐ நகர்த்திட்டு அங்கேயே நின்னுரும்; அடுத்ததுக்கு மறுபடியும் run பண்ணுங்க. ஒரு முழு app front door பின்னாடி பகுதி பகுதியா நகரும் ([முழு app-ஐயும் port பண்ணுங்க](/docs/whole-apps/overview)), ஒவ்வொரு பகுதியும் on ஆகுறதுக்கு முன்னாடி recordings கூட check செய்யப்படும். Recording-ஆல check பண்ண முடியாத எதுவுமே மாற்றி எழுதப்படாது.

**Shell commands (PowerShell, bash) run பண்ற ஒரு tool-ஐ இது வேகப்படுத்துமா?** பொதுவா இல்ல, அதுக்குக் காரணம் அரிதாகத்தான் மொழியா இருக்கும். ஒரு tool ஒவ்வொரு command-க்கும் `powershell.exe` அல்லது `bash`-ஐ start பண்ணும்போது, நேரம் அந்த process-ஐ start பண்ணவே போகுது, அடிக்கடி அந்த command-ஐ விட அதிகமா, மேலும் Rust-ல அதே command-உம் அந்த start-க்காகக் காத்திருக்கும். ஒரு shell-ஐத் திறந்து வச்சு commands-ஐ அதுக்கு அனுப்புங்க, ஒரு call-ல batch பண்ணுங்க, இல்லன்னா அந்த command wrap பண்ற API-ஐ (file system, registry, HTTP) உங்க code-ல இருந்தே நேரடியா call பண்ணுங்க. ஒரு Apple M4-ல, `pwsh -NoProfile -c 1` 0.24 முதல் 0.45 s எடுக்குது, அது run பண்ணக்கூடிய பெரும்பாலான commands-ஐ விட அதிகம்.
Shell scripts (bash) support செய்யப்படுற மொழி இல்ல. PowerShell modules மற்றும் scripts support செய்யப்படுது: அவற்றோட functions-ஐ மத்த எந்த unit-ஐயும் போல bridge, record மற்றும் switch on பண்ணலாம், ஆனா அது அதோட சொந்த logic மெதுவா இருக்குற functions-க்கு மட்டுமே பலன் தரும், ஏன்னா Rust-க்குள்ள போற ஒவ்வொரு call-க்கும் PowerShell பக்கத்துல encoding-க்கு சுமார் 0.1 ms அல்லது அதுக்கு மேல செலவாகும். `profile` இன்னும் PowerShell workloads-ஐ run பண்ணல, ஆனா Node மற்றும் Python workloads-க்கு call site வாரியா child processes-க்காகக் காத்திருந்த நேரத்தை அது ஏற்கனவே report பண்ணுது ([issue #208](https://github.com/erkamyaman/rust-anything/issues/208)). அந்தக் காத்திருப்பு start-up-ஐயும் child-ஓட சொந்த வேலையையும் சேர்த்துக் கணக்கிடும்; ரெண்டையும் பிரிச்சுக் காட்டாது. அந்த calls-ஐச் சுத்தி இருக்குற code-ஐ (ஒரு Electron main process, ஒரு Node அல்லது Python tool runner) வழக்கம்போல port பண்ணலாம்.

**என் code numeric; floats துல்லியமா match ஆகுமா?** அடிக்கடி ஆகாது: operation order, fused multiply-add மற்றும் math library compilers-க்கு இடையே மாறுபடும். `--float-tolerance 1e-9` கூட record பண்ணுங்க (`record` அல்லது `app record`), பெரிய value-ல அந்தப் பங்குக்குள்ள (1-க்குக் கீழே absolute) floats match ஆகும். Integers, text மற்றும் structure இன்னும் துல்லியமா தான் match ஆகணும். App எழுதுற raw floats கொண்ட ஒரு file-உம் (numpy `tofile`, `.f32` exports) நீங்க அதைப் பெயரிடும்போது value வாரியா ஒப்பிடப்படும்: `app record --float-file out.f32=f32le` (அல்லது `f64le`).

**APK, JAR அல்லது .exe-ஆ மட்டும் என் கையில இருக்குற ஒரு app-ஐ (இல்ல Windows-ஐயே) இதால port பண்ண முடியுமா?** முடியாது. இது source code-ஐப் port பண்ணும்: functions-ஐ parse பண்ணி, ஒவ்வொண்ணும் என்ன செய்யுதுன்னு record பண்ணி, ஓடுற original-க்கு எதிரா Rust-ஐ check பண்ணும். ஒரு compiled app-ல வேலை செய்ய அது எதுவுமே இல்ல, அதை `analyze` சொல்லிரும். ஒரு binary-யோட வெளிப்படையான behavior-ல இருந்து புது Rust app எழுதுறது வேற ஒரு project.

**நல்லா test ஆகி உறுதியான C code-ஐ நான் port பண்ணணுமா?** அடிக்கடி வேண்டாம், எங்கன்னு `analyze` உங்களுக்குச் சொல்லும். Hardware registers-ஐத் தொடுற, compiler-ஓட type sizes அல்லது memory layout-ஐ நம்பியிருக்குற, இல்லன்னா inline assembly use பண்ற C (`volatile`, bitfields, packed structs, `__asm__`, addresses-ஆ cast செய்யப்படுற integers) "keep in C"-ன்னு குறிக்கப்படும்: உங்க machine-ல எடுத்த ஒரு recording target பத்தி எதையும் நிரூபிக்காது, நிலையான driver அல்லது firmware code-ஐ மாற்றி எழுதுறதால பெரிய லாபம் இல்ல. அதைச் சுத்தி இருக்குற portable logic (parsing, protocols, data handling) தான் நல்லா நகரும்.

**என் Electron app-ஐ இதால port பண்ண முடியுமா?** Logic-ஐப் பண்ணலாம்; windows web pages-ஆகவே இருக்கும். `analyze --whole-app` Electron-ஐ அடையாளம் கண்டு, renderer அப்படியே இருக்கும்போது main process-ஐப் பகுதி பகுதியா plan பண்ணும். Logic Rust ஆனதும் UI-ஐ Tauri-க்கு (Rust backend மேல அதே web UI) நகர்த்துறது ஒரு தனி step.

**C#, Kotlin அல்லது Swift பத்தி என்ன?** P/Invoke வழியா `public static` methods கொண்ட units-க்கும் முழு apps-க்கும் C# support செய்யப்படுது (verified), top-level functions மற்றும் `@JvmStatic` methods கொண்ட Gradle modules-க்கு (மற்றும் Android JNI-க்கு) Kotlin support செய்யப்படுது (tested), மற்றும் SwiftPM top-level function units-க்கு Swift tested நிலைல இருக்கு: macOS arm64-ல `analyze`, `bridge`, `record`, `build`, `diff` மற்றும் `gate` C ABI (module map) வழியா வேலை செய்யும், மேலும் முழு apps-உம் (`app record`/`app replay`) support செய்யப்படுது. Swift வரம்புகள்: methods, extensions, closures, `inout`, generics, `async`, `Set` மற்றும் project types Swift-லயே இருக்கும்; print ஆகுற output capture ஆகாது; `shadow`, `--batch` அல்லது `profile` இல்ல; `swiftc` `PATH`-ல தேவை ([Status](/docs/project/status) மற்றும் [Overview](/docs/languages/overview) பாருங்க). ஆதரவு இல்லாத மத்த மொழிகளுக்கான (C++, Dart, CUDA, Assembly) கோரிக்கைகள் issues-ல track செய்யப்படுது.

**Original-ஐ விட Rust ரொம்பப் பெருசா ஆகிடாதா?** ஆகக்கூடாது. `gate` port-ஓட lines-ஐ original-ஓடது கூட ஒப்பிட்டு, 3x-க்கு மேல (imports மற்றும் signatures-க்கான 50 lines சேர்த்து) போனா fail பண்ணும்: அது வழக்கமா ஒரு crate ஏற்கனவே செய்யுறதைக் கையால எழுதுறது, இல்லன்னா cases-ஐ ஒவ்வொண்ணா கையாள்றதுன்னு அர்த்தம். எந்த crates use பண்ணணும்னு `analyze` பட்டியலிடும்.

**பகுதி பகுதியா port பண்றது பழைய app-ஓட design-லயே Rust-ஐக் கட்டிப் போடாதா?** ரெண்டும் பக்கத்துல பக்கத்துல ஓடுற வரை மட்டும்தான். Recordings app-ஓட விளிம்புகள்ல இருக்குற behavior-ஐத் தான் check பண்ணும் (ஒரு CLI-ஓட output, ஒரு server-ஓட responses, ஒரு module-ஓட exported functions), அதன் உள் அமைப்பை இல்ல. Units இன்னும் bridge தாண்டுற வரை பழைய structure-ஐப் பிரதிபலிங்க; `app lift` original மீதான சார்பை நீக்கினதும், Rust-ஐச் சுதந்திரமா மறுசீரமைப்பு பண்ணுங்க, `app replay` அப்பவும் behavior-ஐ நிரூபிக்கும். எதுவும் original-ஐத் திருப்பி call பண்ணாது: front door அதை ஒரு தனி process-ஆ run பண்ணும் (இல்ல HTTP-ஐ அதுக்கு forward பண்ணும்), bridge ஆன units original-ஆல call செய்யப்படும், ஒருபோதும் எதிர் திசையில இல்ல, மேலும் callbacks source மொழியிலேயே இருக்கும்.

**என் code என் machine-ஐ விட்டு வெளியே போகுமா?** இல்ல: python-anything local-ஆ run ஆகுது, உங்க code எதையும் எங்கயும் அனுப்பாது. Cargo வழக்கம்போல crates download பண்ணும், உங்க agent-ஓட model provider அதுக்கு உங்க agent அனுப்புறதை அதோட சொந்த policy கீழ பார்க்கும்.

**என்னென்ன install ஆகி இருக்கணும்?** Rust, கூடவே நீங்க port பண்ற மொழியோட runtime, மற்றும் சில மொழிகளுக்கு மட்டும் தேவைப்படுற சில extras — ஒவ்வொண்ணையும் install பண்ற command-ஓட `python-anything doctor` அவற்றைப் பட்டியலிடும்:

| பகுதி | எதுக்குத் தேவை |
| --- | --- |
| Ruby 3.0+ (macOS-ஓட 2.6 அல்ல), Java 17+ | Ruby மற்றும் Java bridges; பழைய versions-ல magnus மற்றும் JNI build ஆகாது |
| `kotlinc` | Kotlin units, மற்றும் ஒரு host JVM-ல `record`/`diff` |
| Android NDK, `adb`, `d8`, `kotlinc` மற்றும் மூணு Rust Android targets | `build`/`record`/`diff --profile android` |
| `wasm32-unknown-unknown` மற்றும் பொருத்தமான `wasm-bindgen` CLI | `bridge --kind wasm`, மற்றும் wasm demo |
| `NODE_OPTIONS`-ல `--cpu-prof`-ஐ அனுமதிக்குற Node (22.23 மற்றும் 24 அனுமதிக்கும், 22.14 அனுமதிக்காது) | `npx` அல்லது `npm run` வழியா `profile` (22.6+ `profile -- node ...` உட்பட மத்த எல்லாத்தையும் run பண்ணும்) |
| FFI extension (`ext-ffi`) கொண்ட PHP 8+ | PHP units (record, diff மற்றும் generate ஆன `php/` wrapper), மற்றும் PHP whole-app path |
| .NET SDK (`dotnet`) | C# units (record, diff மற்றும் generate ஆன `cs/` wrapper), மற்றும் C# whole-app path |
| PowerShell 7.4+ (`pwsh`) | PowerShell units (record, diff மற்றும் generate ஆன `pwsh` driver) |

ஒரு optional runtime இல்லன்னா அதன் tests fail ஆகுறதுக்குப் பதிலா skip ஆகும்; `PYTHON_ANYTHING_REQUIRE` அவற்றை fail பண்ண வைக்கும். [Install](/docs/introduction/install) பாருங்க.

**ஒரு command ரொம்ப நேரம் ஓடினதால நிறுத்தப்பட்டுச்சு. அது எந்த limit?** ரெண்டு environment variables வினாடிகள்ல limits-ஐ set பண்ணும் (பூஜ்ஜியத்துக்கு மேல ஒரு எண்; வேற எதுவும் புறக்கணிக்கப்பட்டு default பொருந்தும்):

- `PYTHON_ANYTHING_COMMAND_TIMEOUT` உங்களுக்காக python-anything run பண்ற ஒவ்வொரு command-ஐயும் கட்டுப்படுத்தும்: உங்க test runner, உங்க build மற்றும் சின்ன helper commands. Defaults tests மற்றும் builds-க்கு 30 நிமிஷங்களும், சின்ன commands-க்கு 60 வினாடிகளும். ஒரு command limit-ஐத் தாண்டினா அது நிறுத்தப்பட்டு error இந்த variable-ஐக் குறிப்பிடும். Watch mode-ல இருக்குற ஒரு test runner ஒருபோதும் முடியாது, அதனால limit-ஐ உயர்த்துறதுக்குப் பதிலா ஒரு தடவை run பண்ணுங்க (உதாரணமா `vitest run`).
- `PYTHON_ANYTHING_CASE_TIMEOUT` original run ஆகும்போது record ஆன ஒரு case-ஐக் கட்டுப்படுத்தும், default 10 வினாடிகள். Original-ஐ எப்பவுமே loop ஆகவோ allocate பண்ணவோ வைக்குற ஒரு input நிறுத்தப்பட்டு recording-ல இருந்து வெளியே வைக்கப்படும், மத்தவை தொடரும்; output அது வெளியே விட்ட inputs-ஐப் பட்டியலிடும்.

```sh
PYTHON_ANYTHING_COMMAND_TIMEOUT=3600 python-anything gate        # allow a slow test suite an hour
PYTHON_ANYTHING_CASE_TIMEOUT=60 python-anything record           # allow slower cases 60 s each
```

**ஏதோ உடைஞ்சு போச்சு.** Command, அதன் output மற்றும் உங்க platform-ஓட ஒரு issue திறங்க.
