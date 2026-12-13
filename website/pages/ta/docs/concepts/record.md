---
title: "Record"
description: "generated edge cases, semantic traps, original-ஓட சொந்த tests மற்றும் உங்க inputs-ல record run ஆகி, முடிவுகளை cases.jsonl-ல save பண்ணும்."
---

# Record

```sh
python-anything record <crate>
python-anything record <crate> --from-tests -- npx jest      # அல்லது: -- pytest
python-anything record <crate> --inputs extra.jsonl
```

`record` original functions-ஐ run பண்ணி, ஒவ்வொண்ணும் return பண்றதையும் throw பண்றதையும் crate பக்கத்துல `cases.jsonl`-ல save பண்ணும்: இது தான் port match பண்ண வேண்டிய behavior. அப்புறமா ஒரு mismatch வந்தா அது behavior வித்தியாசம்: port-ஐ சரி பண்ணுங்க, எப்பவும் recording-ஐ மாத்தாதீங்க.

## Cases எங்க இருந்து வருது

- **Generated edge cases**: non-ASCII, emoji, `-0`, `NaN`, floats எதிர்பார்க்கிற இடத்துல ints மற்றும் பல (ஒரு function-க்கு எத்தனை வேணும்னு `--count` சொல்லும்).
- **ஒவ்வொரு parameter-லயும் semantic traps**: string length மற்றும் case, signed division, overflow edges, float printing, map மற்றும் sort order.
- **Regex traps** — regexes பயன்படுத்துற ஒரு file-ல உள்ள ஒவ்வொரு function-க்கும்: Turkish dotless `ı`, Kelvin sign, long s, Arabic-Indic digits, line separators, final sigma, zero-width joiners.
- **Original-ஓட சொந்த tests**: `--from-tests -- <test command>` அந்த unit-ஓட exported functions-க்கு test suite செய்யற ஒவ்வொரு call-ஐயும் record பண்ணும் (எந்த runner உடனான TS/JS, pytest அல்லது unittest உடனான Python). பிறகு source பழையபடியே restore ஆயிடும். vercel/ms-ல இது 167 Jest tests-ல இருந்து 340 calls-ஐப் பிடிச்சுது.
- **உங்க inputs**: ஒரு வரிக்கு ஒரு `{"fn": name, "args": [...]}` வீதம் `--inputs cases.jsonl`. உண்மையான inputs-ஐச் சேருங்க (production samples, bug reports); prod-ஐ உடைக்கிற user input-ஐ ஒரு generator யோசிக்கிறது ரொம்ப அபூர்வம்.

Python callers `1.0` கொடுக்கிற அளவுக்கு அடிக்கடி `1`-ஐயும் pass பண்ணுவாங்க, அதனால ஒவ்வொரு நாலாவது Python case-லயும் முழு எண்களை ints-ஆ record பண்ணும்.

## cases.jsonl-ல உள்ள markers

JSON-ஆல `undefined`, NaN, Infinity, -0 அல்லது lone surrogates-ஐக் காட்ட முடியாது. Structured values markers-ஐ எடுத்துட்டுப் போகும்; generate ஆன `index.cjs` crate-ஓட `js.rs`-ல இருக்கிற helpers வச்சு அவற்றை translate பண்ணும்:

| Marker | அர்த்தம் |
| --- | --- |
| `{"$undefined": true}` | JavaScript `undefined` |
| `{"$num": "NaN"}` | JSON வச்சுக்க முடியாத எண் (`NaN`, `Infinity`, `-0`) |
| `{"$utf16": [...]}` | Lone surrogates-க்காக UTF-16 code units-ஆ கொடுக்கப்பட்ட string |

ஒரு function-ஓட contract-க்கு வெளிய இருக்கிற C inputs original-ஐ crash பண்ணலாம். C driver ஒவ்வொரு case-ஐயும் ஒரு forked child-ல run பண்ணி `crash: SIGSEGV`-ன்னு record பண்ணும்; அங்க C-ஓட behavior undefined என்பதால `diff` எந்த port behavior-ஐயும் ஏத்துக்கும்.

## ஒவ்வொரு case-க்கும் ஒரு run

`record` ஒவ்வொரு case-க்கும் original-ஐ ஒரு தடவை run பண்ணி கிடைச்ச value-ஐ save பண்ணும். ஒவ்வொரு run-லயும் மாறுற result (clock, random numbers) வந்தபடியே save ஆகும், எந்த port-உம் அதோட match ஆக முடியாது: `record --pin-clock` வச்சு record பண்ணுங்க (napi bridge உள்ள TS/JS, மற்றும் Python), அது record, diff மற்றும் gate நேரத்துல time-ஐயும் random numbers-ஐயும் fix பண்ணும்; இல்லன்னா time-ஐயும் seed-ஐயும் parameters-ஆ pass பண்ணுங்க. ஒவ்வொரு case-ஐயும் ரெண்டு தடவை run பண்ணி, மாறுனதை wildcards ஆக்குறது முழு app-க்கு `app record` பண்ற வேலை: [Record மற்றும் replay](/docs/whole-apps/record-replay) பாருங்க.

## Original code-ஐ recording நினைவில் வச்சுக்கும்

`record` unit-ஓட files-க்கான ஒரு fingerprint-ஐ (`recorded-from.json`) save பண்ணும். அப்புறம் original மாறுனா, பழையபடி original என்ன செஞ்சுதோ அதை வச்சு pass ஆகுறதுக்குப் பதிலா, நீங்க திரும்ப record பண்ற வரைக்கும் `diff` stale recording-ஐ report பண்ணி exit code 1-ஓட முடியும் (எல்லா cases-உம் match ஆனாலும்), `gate` fail ஆகும். பார்க்க: [Diff](/docs/concepts/diff#stale-recordings).

## TypeScript-க்கான சிறப்பு விஷயங்கள்

`record` TS source files-ஐ அப்படியே run பண்ணும்: ஒரு Node resolve hook bundler-style imports-ஐ (`./errors` முதல் `./errors.ts` வரை) பின்பற்றும், repo-ல npm packages install ஆகலன்னா `--resolve-from` அவற்றை வழங்கும், மேலும் transform தேவைப்படுற TS (enums, parameter properties) `--experimental-transform-types` வச்சு மறுபடி முயற்சி செய்யப்படும். Node-ல நேரடியா run ஆக முடியாத TS-ஐ `--module dist/x.mjs` வச்சு build ஆன output-ல இருந்து, அல்லது `--node-arg=--import=tsx` வச்சு record பண்ணலாம்.

## Numeric code

Floats அரிதா மட்டும் bit-க்கு-bit match ஆகுற code-க்கு `--float-tolerance` வச்சு record பண்ணுங்க. பார்க்க: [Float tolerance](/docs/concepts/float-tolerance).
