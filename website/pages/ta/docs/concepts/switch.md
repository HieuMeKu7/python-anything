---
title: "On மற்றும் off பண்ணுங்க"
description: "app-குள்ள port-ஐ மாற்றி மாற்றி போட enable மற்றும் disable, எல்லா kill switches-உம் ஒரே இடத்துல, மற்றும் எல்லா ports-உம் பகிர்ந்துக்கிற build cache."
---

# On மற்றும் off பண்ணுங்க

Switch பண்ற எல்லா வழிகளும், ஒரே இடத்துல:

| எது | On | Off |
| --- | --- | --- |
| ஒரு TS/JS, Python அல்லது PowerShell unit, அதே இடத்தில் | `python-anything enable <crate>`: ஒவ்வொரு original file-லயும் இருக்குற ஒரு marked block, port பண்ணின functions-ஐ Rust module-க்கு rebind பண்ணும்; அதனால எல்லா callers-க்கும் Rust கிடைக்கும், எந்த import-உம் மாறாது. ஒரு record ஆன case வேறுபட்டாக்கூட இது மறுக்கும் (`--force` அந்த check-ஐ skip பண்ணும்); diff மற்றும் gate pass ஆனதுக்கு அப்புறம் தான் `go` இதை run பண்ணும் | `python-anything disable <crate>`: `enable` சேர்த்த அதே lines-ஐ அப்படியே நீக்கிடும், அதனால files byte-க்கு-byte பழைய மாதிரியே இருக்கும் |
| அந்த unit, ஒரே ஒரு run-க்கு | (enable பண்ணினதும் default-ஆ on-ல இருக்கும்) | `PYTHON_ANYTHING_UNIT_<NAME>=original` (`<NAME>` என்பது `-rs` இல்லாத crate பெயர், upper case-ல, `-`-உம் எழுத்தோ எண்ணோ இல்லாத மற்ற எந்த character-உம் `_` ஆக எழுதப்படும்: `dedupe-rs` என்றால் `PYTHON_ANYTHING_UNIT_DEDUPE`, `fast-slug-rs` என்றால் `PYTHON_ANYTHING_UNIT_FAST_SLUG`), இல்லன்னா எல்லா units-க்கும் `PYTHON_ANYTHING_MODE=old` |
| ஒரு shadow module (எந்த மொழிக்கும்) | original-ஐ app எங்க import பண்ணுச்சோ அங்க இதை import பண்ணுங்க; `PYTHON_ANYTHING_MODE=new` Rust-ஐ மட்டும் run பண்ணும் | `PYTHON_ANYTHING_MODE=old`; default-ஆன `shadow`, original-ஓட result-ஐ return பண்ணி Rust கூட compare பண்ணும் |
| ஒரு front door-ல wire பண்ணின unit (`app wire`) | Wire பண்ணின units Rust-ல பதில் சொல்லும் | `PYTHON_ANYTHING_UNIT_<NAME>=original` அந்த unit-ஓட commands-ஐ original-க்கு அனுப்பும் |
| Install பண்ணின package (`package`) | அந்த platform-ஓட binary | `PYTHON_ANYTHING_MODE=old` அது depend பண்ணியிருக்குற original-ஐ run பண்ணும் |

`enable` block source file-க்கு relative-ஆன path வச்சு crate-ஐக் குறிப்பிடும்; அதனால அதுல உங்க machine-ஓட எந்த path-உம் இருக்காது. மேலும் module load ஆகலைன்னா original-க்கு fallback ஆகும் (`PYTHON_ANYTHING_MODE=new` வச்சா அதுக்கு பதிலா error வரும்). `record`, `diff`, `bench` மற்றும் `fuzz` ஆகியவை original பக்கத்துக்கு அந்த unit-ஓட switch-ஐ `original`-ஆ set பண்ணும்; அதனால enable பண்ணின unit-உம் original கூட தான் அளக்கப்படும். மத்த மொழிகள் shadow module வழியா switch ஆகும்.

ஒவ்வொரு switch-உம் log பண்ணப்படும். `enable`, `disable`, `app wire`, `app lift` மற்றும் `go` (அது ஒரு unit-ஐ on பண்ணும்போது) ஆகியவை `rust/audit.jsonl`-ல ஒரு line சேர்க்கும்; அதே மாதிரி pass ஆனாலும் fail ஆனாலும் ஒவ்வொரு `gate`-உம் சேர்க்கும்: UTC நேரம், command, unit மற்றும் crate, switch பண்ணின functions, gate-ஓட check மற்றும் case எண்ணிக்கை, python-anything version மற்றும் repository-யின் commit. `enable --force` என்பது `"forced": true` (`python-anything log`-ல `FORCED`) எனக் குறிக்கப்படும், கூடவே அது skip பண்ணின கடைசி diff-உம் இருக்கும். இந்த file-ல append மட்டும் தான் நடக்கும்; இதுல எந்த user பெயர், email அல்லது absolute path-உம் இருக்காது, இதை port கூடவே commit பண்ணலாம். `python-anything log <repo>` இதை print பண்ணும் (entries-க்கு `--json`), மேலும் `map` ஒவ்வொரு port-ஓட கடைசி switch-ஐக் காட்டும்.

## ஒரே build cache

முதலில் `python-anything clean --help` பார்க்கவும். பழைய பதிப்புகளில் இந்தக் கட்டளை
Cargo build cache-ஐ நீக்கும். இப்போது `python-anything clean --dry-run` மூலம் `python-anything/venvs` cache-ஐ
மட்டும் பார்க்கலாம். `--dry-run` இல்லாமல் இயக்கினால் அதிலுள்ள virtual environment-கள்
நீக்கப்படும். இந்தக் கட்டளை project-இன் `.venv` அல்லது Cargo build folder-ஐ நீக்காது.
தற்போதைய `build` இந்த cache-ஐ உருவாக்குவதில்லை.

Ports மற்றும் bridges ஒரே cargo target folder-ல build ஆகும்: `CARGO_TARGET_DIR` set பண்ணியிருந்தா அதுல, இல்லன்னா உங்க cache folder-ல இருக்குற `python-anything/target`-ல (macOS-ல `~/Library/Caches`, Linux-ல `$XDG_CACHE_HOME` அல்லது `~/.cache`, Windows-ல `%LOCALAPPDATA%`). napi-rs, PyO3, serde மற்றும் மத்த எல்லாம் ஒவ்வொரு crate-க்கும் தனித்தனியா compile ஆகுறதுக்கு பதிலா, எல்லா crates-க்கும் சேர்த்து ஒரே தடவை compile ஆகும்.

Cargo ஒரு crate-ஓட library-க்கு அதோட package பெயரை மட்டும் வச்சுப் பெயர் வைக்கும்; அதனால ஒரே பெயர்ல ரெண்டு crates இருந்தா, shared folder-ல ஒன்னோட library-ஐ இன்னொன்னு replace பண்ணிடும் (`docs/pitfalls.md` பாருங்க). அங்க ஒவ்வொரு package பெயரும் ஒரு crate folder-க்குச் சொந்தமானது (`owners.json`, lock-க்குக் கீழ எழுதப்படும்); அதே பெயர்ல இருக்குற இன்னொரு crate வழக்கம் போல அதோட சொந்த `target/`-ல build ஆகும், முதல் folder போனதும் அந்தப் பெயர் திரும்ப அதுக்குக் கிடைக்கும். ஒவ்வொரு crate-ஓட libraries-உம் அதோட சொந்த `target/release`-க்கு copy செய்யப்படும், அங்க இருந்து தான் எல்லா loaders-உம் படிக்கும். Front doors (`rust/app`) மட்டும் அதோட சொந்த `target/`-ஐ வச்சுக்கும், ஏன்னா எல்லா app-ஓட binary-க்கும் ஒரே பெயர் தான் இருக்கும்.
