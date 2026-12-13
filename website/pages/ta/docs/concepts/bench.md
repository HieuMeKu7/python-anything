---
title: "Bench"
description: "bridge உட்பட, record ஆன cases-ஐ original மற்றும் Rust-ல bench நேரம் அளந்து ஒரு verdict கொடுக்கும். Rust எப்பவுமே வேகமா இருக்கும்னு இல்ல."
---

# Bench

```sh
python-anything bench <crate>
```

`bench` bridge உட்பட, record ஆன cases-ஐ original மற்றும் build ஆன Rust module-ல நேரம் அளந்து, rows கூட ஒரு verdict மற்றும் ஆலோசனையையும் கொடுக்கும்: ship பண்ணுங்க, மெதுவா இருக்கிற functions-ஐ source language-லயே வச்சுக்கோங்க, அல்லது பெரிய unit-ஆ port பண்ணுங்க. 1-க்குக் கீழ இருக்கிற speedup-ன்னா, callers call பண்ற விதத்துல port மெதுவா இருக்குன்னு அர்த்தம். `--min-ms` ஒரு function மற்றும் side-க்கான குறைந்தபட்ச அளவிடப்பட்ட நேரத்தை set பண்ணும் (default 200).

Verdict-ஐப் பின்பற்றுங்க. Callers-ஐ மெதுவாக்குற ஒரு port-ஐச் சொல்லாம ship பண்ணாதீங்க.

## ஒரு port ஏன் மெதுவா இருக்கலாம்

ஒவ்வொரு item-க்கும் ஒரு தடவை call ஆகுற port, ஒவ்வொரு item-க்கும் ஒரு தடவை bridge செலவைக் கொடுக்கும். எது இதை முடிவு பண்ணுது:

- **Interpreted originals (Python, Ruby)**: Rust-க்குள்ள call பண்றதுக்கு சுமார் 100-300 ns செலவாகும், மேலும் Rust code interpreter-ஐ விட ரொம்ப வேகமானது, அதனால சின்ன functions கூட ஜெயிக்கும்.
- **Compiled originals (JIT-க்குப் பிறகான Go, Java)**: original leaf function 4-90 ns எடுக்கும்; ஒரு cgo call மட்டுமே சுமார் 80 ns செலவாகும், strings உடனான ஒரு JNI call இன்னும் அதிகம். இந்த மொழிகள் ஒரு call பெரிய வேலையைச் செய்யும்போது மட்டும் தான் லாபம் அடையும்: ஒரு function-ஐ அதோட callers கூட சேர்த்து port பண்ணுங்க.
- **C**: அங்க எந்த boundary crossing-உம் இல்ல; Rust code நேரடியா C code கூட ஒப்பிடப்படுது.

உண்மையான code-ல ஒரு call-க்கு அளந்தது ([ஆறு மொழிகள்](/docs/real-world/six-languages)):

| மொழி | Original vs Rust (`bench`, geometric mean) | Verdict |
| --- | --- | --- |
| Ruby | **4.4x வேகம்** (ஒரு function-க்கு 3.6-7x) | ship பண்ணுங்க |
| Python | **1.35x வேகம்** (பெரும்பாலான calls-ல 1.5-1.9x) | ship பண்ணுங்க |
| C | 0.87x: ctype 1.1-1.4x வேகம், glibc-ஓட tune ஆன `strtod`, `strspn`, `strcmp` 0.5-0.7x | optimize பண்ணுங்க இல்ல மெதுவானவற்றை அங்கேயே வச்சுக்கோங்க |
| Java | 0.18x | பெரிய units-ஆ port பண்ணுங்க |
| Go | 0.04x | பெரிய units-ஆ port பண்ணுங்க |

API மாற்றம் இல்லாம நகர்த்த முடிஞ்ச x18n core-ஓட 29 functions-உம் port பண்ணப்பட்டுச்சு: எல்லா gate-உம் pass ஆச்சு மற்றும் 7,925 record ஆன cases சரியா match ஆச்சு, ஆனா JS-ல இருந்து call பண்ணும்போது bridge-ஓட செலவு வேலையை விட அதிகமா இருந்ததால அந்த ports TS-ஐ விட மெதுவா இருக்குன்னு `bench` காட்டுச்சு ([report](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-core/README.md)). vercel/ms அதோட record ஆன cases-ல ஒரு call-க்கு 0.56x வேகத்துல ஓடுச்சு ([case study](/docs/real-world/vercel-ms)).

## எது ஜெயிக்கும்: loop-ஐ நகர்த்துறது

`profile` ஒரு hot function-ஐச் சுத்தி இருக்கிற loop-ஐக் கண்டுபிடிக்கும், `--batch` அந்த முழு loop-ஐயும் எல்லா cores-லயும் ஓடுற மாதிரி Rust-க்குள்ள நகர்த்தும். பார்க்க: [Batches மற்றும் hot paths](/docs/concepts/batches).

::: tip அமைதியான machine-ல அளந்து பாருங்க
`bench`-ஐ ஒரு அமைதியான machine-ல run பண்ணுங்க, ரெண்டு தடவை run பண்ணுங்க, மேலும் வெளியிடுற ஒவ்வொரு நம்பர் பக்கத்துலயும் hardware மற்றும் core எண்ணிக்கையைக் குறிப்பிடுங்க.
:::
