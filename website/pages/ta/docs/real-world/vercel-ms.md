---
title: "vercel/ms"
description: "vercel/ms முழுசா end-to-end port பண்ணப்பட்டது. Record ஆன எல்லா case-லயும் சரியா வேலை செய்யுது, ஒரு call-க்கு மெதுவு, ஒரே நேரத்துல நிறைய durations parse பண்ணும்போது மட்டும் வேகம்."
---

# vercel/ms

[vercel/ms](https://github.com/vercel/ms) (5.5k stars, commit `4ff48ce`) `"2 days"`-ஐ milliseconds-ஆவும்
திரும்பப் பழையபடியும் மாத்துது; பெரும்பாலான Node projects ஏதோ ஒரு dependency வழியா இதை உள்ள கொண்டுவருது.
python-anything 1.5.1 வெச்சு end-to-end port பண்ணப்பட்டது; crate
[`demo/real-world/vercel-ms-rs`](https://github.com/erkamyaman/rust-anything/tree/main/demo/real-world/vercel-ms-rs)-ல இருக்கு.

| Step | Result |
| --- | --- |
| `analyze` | 1 unit (`src/index.ts`), ready, readiness 96 |
| `bridge --kind napi` | `ms`, `parse`, `parseStrict` மற்றும் `format` bridge பண்ணப்பட்டது, எதுவும் TS-ல விடப்படல |
| `record --from-tests -- jest` | 975 cases: generate பண்ணப்பட்டவை, traps, மற்றும் vercel/ms-ஓட 167 Jest tests-ல இருந்து capture ஆன 340 calls (முதல் port அதுல இருந்து கையால copy பண்ணின 149 inputs-ஐப் பயன்படுத்திச்சு) |
| port | 184 lines TS-க்கு 200 lines Rust, ஒரு batch-க்கு ஒரு தடவை `options` படிக்கிற `FormatIndex` உட்பட |
| `diff` | முதல் build-லயே 784/784 match ஆச்சு; capture ஆன calls-ஓட 975/975 |
| `gate` | pass ஆகுது (fmt, clippy, tests, error paths, size, behavior) |
| `bench`, ஒரு call-க்கு | record ஆன cases-ல 0.56x (முதல்ல 0.39x): ஒரு normal string மேல `parse` 79 ns எடுக்குது, JS-க்குச் சமம், ஆனா edge cases மற்றும் throw ஆகுற errors bridge வழியா இன்னும் அதிக செலவு வைக்குது |
| batch, `parse` x100,000 | ஒரு thread-ல JS 11.8 ms, எல்லா cores-லயும் Rust 0.65 ms: **18x**; strings-ஐ ஒரு தடவை handover பண்ணுறதையும் சேர்த்தா 3.4x (strings இணைச்சு அனுப்பப்படுறதுக்கு முன்னாடி 2.1x) |
| batch, `format` x100,000 | ஒரு thread-ல JS 2.1 ms, handover-ஓட எல்லா cores-லயும் Rust 2.5 ms: **0.8x** (முதல்ல 0.2x); `format(x, { long: true })` 1.2x |

Record ஆன cases அல்லது traps மூலமா பிடிச்சு, port சரியா செய்ய வேண்டியிருந்த விஷயங்கள்:

- `u` flag இல்லாத `/.../i` ASCII எழுத்துக்களை மட்டும் தான் case-fold பண்ணும், ஆனா Rust-ஓட `regex` Unicode-ஐ fold பண்ணும், அதனால
  `"1 ſ"` (long s) மற்றும் Kelvin sign எல்லாம் seconds-ஆ parse ஆகியிருக்கும். Port units-ஐ கையால ASCII மட்டும் match பண்ணுது.
- `Math.round` halves-ஐ மேல round பண்ணும் (`-2.5` `-2` தரும்); Rust-ஓட `round` zero-ல இருந்து விலகிப் போகும்.
- `${n}` `1e+21`, `5e-324` மற்றும் `-0`-க்கு `0`-னு print பண்ணும்; port JS number-to-string-ஐ அப்படியே reproduce பண்ணுது.
  அதோட முதல் version-ல ஒரு tie bug இருந்துச்சு (`25.728225708007812` `...813`-னு print ஆச்சு), ஆனா ms-ஓட integer outputs அங்க வரை போகாது.
- `str.length` UTF-16 units-ஐ எண்ணும், அதனால 100-character limit ஒரு emoji-ஐ ரெண்டா எண்ணுது.

Tool-ல கண்டுபிடிச்சு, fix பண்ணப்பட்டது: ஒரு structured parameter (`format`-ஓட `options`) கொண்ட napi batch method compile ஆகல,
ஏன்னா generate ஆன binding ஒரு `serde_json::Value` எடுத்துச்சு, அதை napi அதோட `serde-json` feature இல்லாம convert பண்ண முடியாது.
Batch classes உள்ள crates இப்போ அதை enable பண்ணுது.

இந்த port-ல இருந்து tool-க்குள்ள திரும்ப எடுத்துக்கிட்டவை:

- Generate ஆகுற `js.rs`-ல `js::number_to_string` மற்றும் `js::math_round` இருக்கு, 20,000 random doubles-ல Node கூட
  check பண்ணப்பட்டது; port தன்னோட சொந்த copies-க்குப் பதிலா இவற்றைப் பயன்படுத்துது. `number_to_string` தன்னோட digits-ஐ
  serde_json-ஓட printer-ல இருந்து எடுக்குது: integers-க்கு `format!`-ஐ விட 5x வேகம், fractions-க்கு 3x.
- napi batches string items-ஐ UTF-16 end offsets-ஓட ஒரே joined string-ஆவும், number items-ஐ ஒரே `Float64Array`-ஆவும்
  அனுப்பி, string results-ஐ join பண்ணித் திரும்பக் கொடுக்குது (`index.cjs` `slice` வெச்சு பிரிக்குது): ஒரு item-க்கு ஒரு JS
  value அனுப்புறதை விட strings-க்கு 2x மற்றும் numbers-க்கு 20x வேகம். `new Batch(items)` மற்றும் `run()` அதோட shape-ஐ அப்படியே வெச்சிருக்கு.
- `analyze` `s` அல்லது `k` குறிப்பிடுற `u` இல்லாத `/i` regexes, `Math.round`, மற்றும் `toFixed` ஆகியவற்றை
  ஒவ்வொண்ணுக்கும் வழிகாட்டுதலோட flag பண்ணுது.
- Calls செலவு கம்மியாச்சு: napi-ல ஒவ்வொரு sync function-உம் எந்த napi arguments-உம் இல்லாம binary wire வழியா போகுது
  (ஒரு argument சுமார் 55 ns செலவாகும், முழு call-உம் 22 ns), ஒரு function-க்கு ரெண்டுக்குப் பதிலா ஒரே ஒரு JS wrapper,
  `serde_json::Value` parameters எந்த shape-லயும் tagged values-ஆ cross ஆகுது, மேலும் errors wire buffer-லயே திரும்ப வருது.
  ஒரு call-க்கான `parse` 121-ல இருந்து 79 ns-க்குப் போச்சு.
- `record --from-tests` test inputs-ஐ கையால copy பண்ணுறதுக்கு மாற்றா வந்திருக்கு: tests run ஆகும்போது suite செய்யுற
  ஒவ்வொரு call-ஐயும் இது record பண்ணுது, capture code coverage-க்கு வெளிய வெக்கப்பட்டிருக்கு (ms 100% கட்டாயமாக்குது).

தீர்ப்பு: `ms` ஒரு நல்ல port ஆனா மோசமான speed target. Record ஆன எல்லா case-லயும் சரியா வேலை செய்யுது, ஒரு program
ஒரே நேரத்துல நிறைய durations-ஐ parse பண்ணும்போது மட்டும் தான் வேகமா இருக்கும்.
