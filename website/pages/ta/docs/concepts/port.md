---
title: "Port"
description: "நீங்களோ உங்க agent-ஓ எழுதுற ஒரே file-ஆன port.rs-ஐ எழுதுறதும், அதை original கூட match ஆக வைக்குற rules-உம்."
---

# Port

நீங்களோ உங்க agent-ஓ `src/port.rs`-ல port-ஐ எழுதுவீங்க. Crate-ல இருக்கிற மத்த எல்லாமே generate ஆகுறவை. `port.rs`-ல ஒரு signature மாத்துன பிறகு `python-anything refresh <crate>` run பண்ணுங்க.

## ஒரு round diff-ஐ மிச்சப்படுத்துற rules

- Code எழுதுறதுக்கு முன்னாடி, அந்த unit-க்கு plan list பண்ற ஒவ்வொரு risk-ஐயும் அதோட `file:line`-ல படிங்க.
- **String offsets**: JS மற்றும் Java UTF-16 code units-ஐ index பண்ணும், Rust UTF-8 bytes-ஐ index பண்ணும். Generate ஆன `src/utf16.rs`-ஐ use பண்ணுங்க.
- **Errors**: `Err("TypeName: message")` return பண்ணுங்க. இது Python, Ruby மற்றும் Java-ல அந்த exception-ஆவும், Go-ல `error` text-ஆவும் மாறும். ஒரு Rust panic எப்பவும் record ஆன error கூட match ஆகாது.
- **Python மற்றும் Ruby-ல எண்கள்**: original அப்படியே pass பண்ற ints திரும்பவும் ints-ஆவே வரணும். Python ports-ல int-or-float-க்கு `serde_json::Value` இல்லாம `crate::pynum::Num` use பண்ணுங்க.
- **C**: `crash:`-ன்னு record ஆன inputs undefined behavior; எந்த result-உம் pass ஆகும்.
- **Ordered maps மற்றும் object keys**: வரிசை output வரைக்கும் போகுற இடங்கள்ல `indexmap` use பண்ணுங்க.
- **Regex lookaround அல்லது backreferences**: `regex` இல்லாம `fancy-regex` use பண்ணுங்க. எதுவா இருந்தாலும், `\w`, `\b`, `\d` மற்றும் case-insensitive matching non-ASCII text-ஐ source language-ஓட engine-ல இருந்து வித்தியாசமா கையாளும். Original-ஓட `\w` ASCII-only-ஆ இருந்தா (`u` இல்லாத JS, Java), `unicode(false)` set பண்ணுங்க அல்லது ASCII classes (`[A-Za-z0-9_]`) வெளிப்படையா எழுதுங்க.
- **`unsafe` வேண்டாம்.** உண்மையில தேவைப்பட்டா: ரொம்பக் குறைவா, தனியா பிரிச்சு, ஒரு `// SAFETY:` comment கூட எழுதுங்க.
- **Helpers-ஐ private-ஆ வச்சுக்கோங்க.** Unit-ஓட exports மட்டும் தான் `pub`; ஒரு `pub` helper bridged API-ஓட பகுதியாயிடும்.
- நீங்க யோசிச்ச cases-க்காக `port.rs`-ல Rust unit tests சேருங்க.

Generate ஆன `js.rs` Rust மாறுபடுற இடங்கள்ல JavaScript-ஐ அப்படியே கொண்டு வர்ற `js::number_to_string` (JS `String(n)`) மற்றும் `js::math_round` (`Math.round`) மாதிரியான helpers-ஐ வச்சிருக்கும்.

## ஒரு உதாரணம்: position-ஐ மாத்துன emoji

[x18n](https://github.com/x18n-dev/x18n)-ல இருந்து `packages/core/src/fuzzy.ts`, [`demo/`](https://github.com/erkamyaman/rust-anything/tree/main/demo)-ல ரெண்டு வழியிலயும் port பண்ணப்பட்டிருக்கு:

```sh
python-anything analyze ../x18n                                      # fuzzy.ts: ready, wasm-bindgen (core browsers-ல ஓடும்)
python-anything bridge ../x18n packages/core/src/fuzzy.ts --out demo/fuzzy-rs
python-anything record demo/fuzzy-rs --count 2000
# src/port.rs எழுதுங்க
python-anything gate demo/fuzzy-rs
```

Rust `char` வச்சு index பண்ணின முதல் port சாதாரண tests-ல pass ஆச்சு, ஆனா `diff`-ல fail ஆயிடுச்சு:

```
198/200 cases match
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
```

JS `indexOf` UTF-16 code units-ஐ எண்ணும், அதனால ஒரு emoji ரெண்டு positions எடுக்கும். `demo/*/src/port.rs`-ல இருக்கிற port generate ஆன `utf16` helpers-ஐ use பண்ணி 2000/2000 cases-லயும் gate-லயும் pass ஆகுது — napi-rs (`demo/fuzzy-napi`) ஆகவும் wasm-bindgen (`demo/fuzzy-rs`) ஆகவும்.

முழு x18n-க்காக python-anything எழுதுற plan: [`docs/examples/x18n.md`](https://github.com/erkamyaman/rust-anything/blob/main/docs/examples/x18n.md).

## இது எவ்வளவு பெருசா இருக்கலாம்?

`gate` port-ஓட lines-ஐ original-ஓட lines கூட ஒப்பிட்டு, 3x-க்கு மேல (கூடவே imports மற்றும் signatures-க்காக 50 lines) போனா fail பண்ணிடும். அதுக்கு மேல போகுதுன்னா, வழக்கமா ஒரு crate ஏற்கனவே செய்யற வேலையைக் கையால எழுதுறீங்கன்னு அர்த்தம், இல்ல ஒவ்வொரு case-ஆ தனித்தனியா கையாளுறீங்கன்னு அர்த்தம். எந்த crates use பண்ணணும்னு `analyze` list பண்ணும்.
