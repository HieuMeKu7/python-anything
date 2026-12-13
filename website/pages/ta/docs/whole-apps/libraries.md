---
title: "Libraries"
description: "ஒரு library-க்கு replay பண்ண process இருக்காது. அதோட public API தான் front door, ஒவ்வொரு unit-ஓட record ஆன cases தான் நிரூபணம்."
---

# Libraries

ஒரு library-க்கு replay பண்ண process இருக்காது: அதோட public API தான் front door, ஒவ்வொரு unit-ஓட record ஆன
cases தான் நிரூபணம்.

```sh
python-anything app front-door .        # rust/app: public API கொண்ட ஒரு Rust crate
# ஒவ்வொரு unit-உம் loop வழியா போகும்: bridge, record, port.rs, build, diff, gate; அப்புறம்:
python-anything app wire . textkit-rs   # rust/app-ல இருந்து re-export ஆகும்; original அதோட shadow-ஐ import பண்ணும்
python-anything app replay .            # wire ஆன ஒவ்வொரு unit-ஓட cases; fallback = இன்னும் original-ல இருக்கிற exports
python-anything app lift .
```

- Repository-ல `main` மற்றும் server இல்லாதபோது `app front-door` public API-ஐ (ஒவ்வொரு unit-ஓட exports) கண்டுபிடிச்சு
  (இல்லன்னா `--library`), `rust/app`-ஐ ஒரு library crate-ஆ scaffold பண்ணும். Wire ஆன ஒவ்வொரு
  unit-உம் அதோட ஒரு module ஆகும்: `pub use textkit_rs::port as textkit;`.
- `app wire` `bridge` உருவாக்கின ஒரு crate-ஐ எடுத்து, `gate` run பண்ணி, அந்த unit-ஓட shadow drop-in-ஐ எழுதும்:
  original package அந்த unit-க்குப் பதிலா அதை import பண்ணும், அதனால அதோட callers பழைய API-ஐயே வச்சுக்கிட்டு
  Rust-ஐ அடையும். `PYTHON_ANYTHING_UNIT_<NAME>=original` அந்த unit-ஐத் திருப்பி அனுப்பும் (C: shadow-ஓட flags இல்லாம build பண்ணுங்க).
- `app replay` wire ஆன ஒவ்வொரு unit-ஓட record ஆன cases-ஐயும் அதோட bindings வழியா run பண்ணும். Fallback rate என்பது
  Rust இன்னும் பதில் சொல்லாத public exports-ஓட பங்கு: wire ஆகாத units, மற்றும் `bridge` original language-லயே
  வச்சிருக்கிற exports.
- `app lift`-க்கு fallback 0 மற்றும் எல்லா unit-உம் `gate` pass ஆகிருக்கணும்; இது units-ல இருந்து bindings, wrappers மற்றும்
  shadows-ஐ நீக்கிட்டு `rust/app`-ஐ ஒரு pure Rust library-ஆ விட்டுப் போகும். இது எந்த `port.rs`-ஐயும் தொடாது,
  அதனால bindings வழியா match ஆன cases இன்னும் அதை விவரிக்கும்; இன்னும் shadows-ஐ import பண்ற original-ஓட files பத்தி checklist
  எச்சரிக்கும்.
