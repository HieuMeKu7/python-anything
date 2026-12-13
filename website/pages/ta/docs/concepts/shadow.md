---
title: "Shadow"
description: "original-ஐயும் Rust-ஐயும் பக்கத்துல பக்கத்துல run பண்ணி, mismatches-ஐ report பண்ற drop-in module-ஐ shadow உருவாக்கும்."
---

# Shadow

```sh
python-anything shadow <crate>
```

`shadow` original-ஓட API கொண்ட ஒரு drop-in-ஐ உருவாக்கும்: ஒரு TS அல்லது Python module, ஒரு Go package, ஒரு Ruby file, Java classes அல்லது ஒரு C file. App எங்க original-ஐ load பண்ணுச்சோ அங்க இதை load பண்ணுங்க. நீங்க production-ல நம்பிக்கையை வளர்த்துக்கிறப்போ, இது ரெண்டையும் run பண்ணி, original-ஓட result-ஐ return பண்ணி, Rust mismatches-ஐ report பண்ணும்.

| `PYTHON_ANYTHING_MODE` | Behavior |
| --- | --- |
| `shadow` (default) | ரெண்டையும் run பண்ணும், original-ஓட result-ஐ return பண்ணும், mismatches-ஐ report பண்ணும் |
| `new` | Rust-க்கு மாறும் |
| `old` | Rust-ஐ off பண்ணும் |

Public API மாறாது. Callers அதே functions-ஐ, இல்லன்னா அதுக்குப் பதிலா shadow module-ஐ import பண்ணுவாங்க.
