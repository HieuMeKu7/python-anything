---
title: "Diff மற்றும் known diffs"
description: "record ஆன ஒவ்வொரு case-ஐயும் diff Rust மேல replay பண்ணும். வேண்டுமென்றே வச்ச வித்தியாசங்களை known-diffs.jsonl record பண்ணும்; பழசான recordings gate-ஐ fail பண்ணும்."
---

# Diff மற்றும் known diffs

```sh
python-anything build <crate>
python-anything diff <crate>                     # N/N ஆக இருக்கணும்
python-anything diff <crate> --json
```

`diff` build ஆன Rust module மேல, original-ஓட callers call பண்ற அதே முறையில call பண்ணி `cases.jsonl`-ஐ replay பண்ணி, mismatches-ஐ list பண்ணும். ஒரு mismatch என்பது behavior வித்தியாசம்: port-ஐ சரி பண்ணுங்க, எப்பவும் recording-ஐ மாத்தாதீங்க.

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

`comparison:` வரி முதல்ல வரும்; results எவ்வளவு கண்டிப்பா compare பண்ணப்பட்டுச்சுன்னு அது சொல்லும். ஒவ்வொரு distinct difference-உம் ஒரே இடத்துல முதல்ல வேறுபடுற fail ஆன cases-ஐ ஒண்ணா சேர்க்கும், எத்தனை cases-ன்னும் ஒரு சின்ன id-உம் காட்டும்; அதனால ஒரு fix பல cases-ஐ சரி பண்ணிடும். ஒரு mismatch-க்கு கீழ இருக்குற `at` வரி result-ல எங்க முதல்ல வேறுபடுதுன்னு சொல்லும்.

## Known diffs

சில நேரம் port மாறுபடணும்னு வேண்டுமென்றே நினைப்போம்: original-ல இருக்கிற ஒரு bug-ஐ இது fix பண்ணணும்னு user விரும்புவாங்க. முதல்ல கேட்டுட்டு, அப்புறம் `<crate>/known-diffs.jsonl`-ல ஒரு case-க்கு ஒரு line சேருங்க:

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

`diff --json`-ல இருந்து `fn`, `args` மற்றும் `actual`-ஐ copy பண்ணுங்க. அப்போ அந்த case சரியா அந்த result வந்தா மட்டும் தான் pass ஆகும், மேலும் அது இனிமேலும் மாறுபடாம போயிடுச்சுன்னா `gate` fail ஆயிடும், அதனால அப்போ அந்த line-ஐ remove பண்ணிருங்க.

## பழசான (stale) recordings {#stale-recordings}

`record` original unit-ஓட files-க்கான ஒரு fingerprint-ஐ `recorded-from.json`-ல save பண்ணும். அப்புறம் original மாறுனா, பழையபடி original என்ன செஞ்சுதோ அதை வச்சு pass ஆகுறதுக்குப் பதிலா, நீங்க திரும்ப record பண்ற வரைக்கும் `diff` stale recording-ஐ report பண்ணி exit code 1-ஓட முடியும் (எல்லா cases-உம் match ஆனாலும்), `gate` fail ஆகும். Recording stale-ஆ இருக்குன்னு `gate` சொன்னா, மேற்கொண்டு port பண்றதுக்கு முன்னாடி திரும்ப record பண்ணுங்க.

## Port முன்னேறாம நின்னுட்டா (stalled)

`diff` builds முழுக்க முன்னேற்றத்தை track பண்ணும். Port stall ஆயிடுச்சுன்னு அது சொன்னா (அதோட `trend.stalled`: `port.rs`-ல தொடர்ந்து மூணு மாற்றங்கள் செஞ்சும் ஒரு matching case கூட கூடல), edit பண்றதை நிறுத்துங்க. மிச்சமிருக்கிற mismatches-க்கு user-க்கு மட்டும் தெரிஞ்ச ஒரு rule தேவைப்படலாம், இல்லன்னா அந்த functions இப்போதைக்கு original-லயே இருக்கலாம்.

## Float tolerance

Crate `--float-tolerance` வச்சு record செய்யப்பட்டிருந்தா `diff` அதைப் பயன்படுத்தும்; `diff` மேல `--float-tolerance` கொடுத்தா அந்த ஒரு run-க்கு மட்டும் அதை override பண்ணும். பார்க்க: [Float tolerance](/docs/concepts/float-tolerance).
