---
title: "Bridge"
description: "ஒரு unit-க்கு Rust crate-ஐயும், bindings மற்றும் wrapper-ஐயும் bridge உருவாக்கும், அதனால callers பழைய API-ஐயே use பண்ணலாம்."
---

# Bridge

```sh
python-anything bridge <repo> <unit-id>          # <repo>/rust/<name>-ல crate; ஏற்கனவே இருந்தா overwrite பண்ணாது
python-anything refresh <crate>                  # port.rs-ல ஒரு signature மாத்துன பிறகு
```

`bridge` bindings (`lib.rs`, கூடவே source language load பண்ற wrapper) மற்றும் port பண்ண வேண்டிய stubs (`port.rs`) கொண்ட ஒரு crate-ஐ உருவாக்கும். நீங்க `src/port.rs`-ல மட்டும் தான் port எழுதுவீங்க; `src/lib.rs`-உம் wrappers-உம் generate ஆகுறவை, மேலும் `refresh` `port.rs`-ல உள்ள signatures-ல இருந்து அவற்றைத் திரும்ப generate பண்ணி, புது batch classes எதுவும் இருந்தா சேர்க்கும். அது `port.rs`-ஐத் தொடவே தொடாது.

Options:

- `--batch fn:param` நிறைய `param` values-ஐ Rust-லயே வச்சுக்கிற ஒரு class-ஐச் சேர்க்கும். பார்க்க: [Batches](/docs/concepts/batches).
- `--as-json T` app வெறும் data நிரப்ப மட்டும் பயன்படுத்துற ஒரு type parameter-ஐ (`paginate<T>(items: T[])`-ல `T` மாதிரி) JSON values-ஆ bridge பண்ணும்.
- `--keep "name: reason"` இன்னும் சில exports-ஐ source language-லயே வச்சுக்கும், உதா: `Intl` data-ஐச் சார்ந்த code.
- `--kind` plan தேர்ந்தெடுத்த bridge-ஐ override பண்ணும் (TypeScript-க்கு napi-rs அல்லது wasm).

## ஒவ்வொரு மொழிக்குமான bridge

| மொழி | Bridge |
| --- | --- |
| TypeScript/JavaScript | Generate ஆன binary wire உடனான napi-rs அல்லது wasm-bindgen; classes மற்றும் async உட்பட |
| Python | PyO3 (abi3), நேரடி conversion, typed exceptions |
| C | பழைய பெயர்களோட `extern "C"` functions மற்றும் ஒரு header |
| Go | பழைய API கொண்ட ஒரு package-ல typed cgo calls மற்றும் generate ஆன binary wire |
| Ruby | பழைய modules கீழ ஒரு magnus extension |
| Java | பழைய methods கொண்ட wrapper classes-ல typed JNI மற்றும் generate ஆன binary wire |
| Kotlin | Java bridge வழியா typed JNI மற்றும் generate ஆன binary wire |
| PHP | `ext-ffi` மேல JSON dispatcher; top-level functions மட்டும்; `shadow` மற்றும் `--batch` இல்ல |
| C# | P/Invoke மேல JSON dispatcher; `public static` methods; `shadow` மற்றும் `--batch` இல்ல |
| PowerShell | P/Invoke (Reflection.Emit) மேல JSON dispatcher; `shadow` மற்றும் `--batch` இல்ல |
| Swift | C ABI (module map) மேல JSON dispatcher; top-level functions மட்டும்; `shadow` மற்றும் `--batch` இல்ல |

`src/bridge.rs` விதிகளின்படி: `--kind napi|wasm` TS/JS units-க்கு மட்டுமே பொருந்தும்; C, PHP, C#, PowerShell மற்றும் Swift-க்கு `--batch` support செய்யப்படல; Java, Kotlin மற்றும் C#-ல overloaded methods original-லயே இருக்கும்; `keep` அல்லது `blocked` எனக் குறிக்கப்பட்ட units-ஐ bridge பண்ண `--force` தேவை. பார்க்க: [PHP](/docs/languages/php) மற்றும் [C#](/docs/languages/csharp).

## bridge என்ன முடிவு பண்ணும்

- Bridge தாண்ட முடியாத exports காரணத்தோட source language-லயே இருக்கும், மேலும் shadow module பழைய original-ஐ re-export பண்ணும். TS-க்கு:
  functions-ஐ வாங்குற அல்லது return பண்ற functions, generators மற்றும் iterators, RegExp, `instanceof` checks,
  generics (`--as-json T` app data-க்காக மட்டும் பயன்படுத்துறதை bridge பண்ணும்), மற்றும் imports, re-exports, `extends` வழியா பார்க்கும்போது functions-ஐ வச்சிருக்கிற types கொண்ட values. `--keep "name: reason"` இன்னும் சிலவற்றை (உதா: `Intl` data-ஐச் சார்ந்த code) அங்கேயே வச்சுக்கும்.
- TS types Rust types-ஆ map ஆகும்; type aliases imports வழியா resolve ஆகும், parameter types default values-ல இருந்து கணிக்கப்படும்; structured values generate ஆன binary wire வழியா தாண்டும் (wire மாதிரியாக்க முடியாத shapes-க்கு மட்டும் JSON fallback-ஆ இருக்கும்).
- JSON-ஆல `undefined`, NaN, Infinity, -0 அல்லது lone surrogates-ஐக் காட்ட முடியாது: structured values markers (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$utf16": [...]}`)-ஐ எடுத்துட்டுப் போகும், generate ஆன `index.cjs` crate-ஓட `js.rs`-ல இருக்கிற helpers வச்சு அவற்றை translate பண்ணும்.

`record` TS source files-ஐ அப்படியே run பண்ணும்: ஒரு Node resolve hook bundler-style imports-ஐ (`./errors` முதல் `./errors.ts` வரை) பின்பற்றும், repo-ல npm packages install ஆகலன்னா `--resolve-from` அவற்றை வழங்கும், மேலும் transform தேவைப்படுற TS (enums, parameter properties) `--experimental-transform-types` வச்சு மறுபடி முயற்சி செய்யப்படும்.
