---
title: "Record மற்றும் replay"
description: "app record முழு app-ஐயும் அதோட documented examples, உங்க inputs மற்றும் traps-ல run பண்ணும்; app replay எந்த build-ஐயும் அந்த cases மேல run பண்ணிப் பார்க்கும்."
---

# Record மற்றும் replay

`record` மற்றும் `diff` ஒரு unit-ஐ நிரூபிக்கும்; `app record` மற்றும் `app replay` எந்த மொழியில இருக்கிற CLIs மற்றும் servers-க்கும் முழு app-ஐ நிரூபிக்கும்: App அதோட command-ஆல run ஆகுற ஒரு black box.

```sh
python-anything app record . -- python3 cli.py          # original-ஐ run பண்ற command
python-anything app replay .                            # original 100% pass ஆகணும்
python-anything app replay . --build "target/release/mytool"
```

## Cases எங்க இருந்து வருது

`app record` original-ஐ இதுல run பண்ணும்:

- app-ஓட சொந்த documented examples: அதோட Markdown மற்றும் shell files-ல இருக்கிற `$ mytool ...` வரிகள், அதுல சொல்லியிருக்கிற files கூட;
- ஒரு `--inputs` JSONL file, ஒரு வரிக்கு ஒரு `{"name", "args", "stdin", "env", "files", "remove"}`; case run ஆகுறதுக்கு முன்னாடி `"remove"` `--fresh` copy-ல இருந்து paths-ஐ delete பண்ணும்;
- அந்த cases-ல இருந்து எடுத்த semantic traps: non-ASCII மற்றும் emoji strings, negative division மற்றும் modulo, overflow, பெரிய மற்றும் சின்ன floats, map order, இல்லாத files.

ஒவ்வொரு case-உம் ரெண்டு தடவை run ஆகும்; ரெண்டு runs-க்கு நடுவுல மாறுறது ஒரு `[..]` wildcard ஆகும். `--normalize timestamps|uuids|key-order` இல்ல `--normalize name=regex` normalizers-ஐச் சேர்க்கும், இது cases கூடவே save ஆகும். என்ன வித்தியாசம் வந்துச்சுன்னு `app record` வகை வாரியா report பண்ணும்: values (இப்போ wildcards), order (எந்த வரிசையிலயும் ஒப்பிடப்படுற lines) மற்றும் lines (எதையும் match பண்ற ஒரு `...`). எல்லாத்தையும் ஒரு தடவை பாருங்க.

## Cases எல்லாமே plain files தான்

Cases எல்லாமே `rust/app-cases/`-ல இருக்கிற [trycmd](https://docs.rs/trycmd) files:

| File | என்ன இருக்கும் |
| --- | --- |
| `<case>.toml` | argv, env, exit code |
| `<case>.stdin` | standard input |
| `<case>.stdout`, `<case>.stderr` | original print பண்ணது |
| `<case>.in/` | உள்ள போற files |
| `<case>.out/` | எழுதப்பட்ட files |
| `<case>.removed` | case delete பண்ணின paths, ஒரு வரிக்கு ஒண்ணு |
| `<case>.effects` | `--effects` sinks-க்கு போய் சேர்ந்தது |

இதைக் கையாலயே படிச்சு edit பண்ணலாம்; port-க்கு ஒரு binary கிடைச்சதும் ஒரு Rust test `trycmd` வச்சு இவற்றை run பண்ணலாம்.

## Replay

- `app replay` எந்த build-ஐயும் cases மேல run பண்ணி, `passed/total` print பண்ணி, fail ஆகுற ஒவ்வொரு case-க்கும் diff-ஓட `rust/app-cases/replay-report.md` எழுதும், ஏதாவது mismatch இருந்தா non-zero exit ஆகும்.
- [Front door](/docs/whole-apps/front-door) செய்யுற மாதிரி, `PYTHON_ANYTHING_FALLBACK_LOG` சொல்லுற file-ல append பண்ற (original-க்கு fallback ஆகுற ஒவ்வொரு தடவைக்கும் ஒரு வரி) ஒரு build-க்கு, அதோட fallback rate-உம் report ஆகும்.
- `app replay --case <name>` report தர்ற பெயரை வச்சு ஒரு case-ஐ மட்டும் திரும்ப run பண்ணும்: எல்லாத்தையும் மறுபடியும் run பண்றதுக்கு முன்னாடி ஒரு mismatch-ஐ சரி பண்ண வேகமான, திரும்பத் திரும்பச் செய்யக்கூடிய loop.

## CI-ல Replay

Report-ல timings இல்ல temporary paths எதுவும் இருக்காது: ஒரே build-ஓட ரெண்டு replays-உம் ஒரே file-ஐத் தான் எழுதும். அதை commit பண்ணிட்டு, CI-ல run பண்ணுங்க:

```sh
python-anything app replay .
git diff --exit-code rust/app-cases/replay-report.md
```

பாதி port ஆன app-ல pass ஆகுறதுல எந்த மாற்றம் வந்தாலும் — நல்லதோ கெட்டதோ — அதோட report update ஆகுற வரைக்கும் CI fail ஆகும்.

## Numeric output

`app record --float-tolerance 1e-9` பெரிய value-வோட அந்த அளவு பங்குக்குள்ள numbers match ஆக அனுமதிக்கும். [Float tolerance](/docs/concepts/float-tolerance) பாருங்க.
