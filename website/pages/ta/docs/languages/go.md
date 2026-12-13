---
title: "Go"
description: "original API கொண்ட package-ல typed cgo calls மற்றும் generate செய்யப்பட்ட binary wire வழியா ஒரு Go package-ஐ Rust-க்கு port பண்ணுங்க."
---

# Go

| | |
| --- | --- |
| Unit | ஒரு package |
| Bridge | original API கொண்ட package-ல typed cgo calls மற்றும் generate செய்யப்பட்ட binary wire |
| Record மற்றும் replay செய்றது | தனியா ஒரு module-ஆ build பண்ணப்பட்ட generate ஆன Go driver |
| தேவைப்படுவது | Go 1.22+ |
| நிலை | Go 1.24-ல இருந்து `path`-ல verify செய்யப்பட்டது: 2,642/2,642 (542 Go-வோட சொந்த test tables-ல இருந்து), gate pass ஆகுது |

`profile` `go test` வழியா வேலை செய்யும்: `python-anything profile <repo> -- go test -run X -bench . ./pkg`. Batches என்பது `NewFnBatch(items)`; முடிஞ்சதும் அதை close பண்ணுங்க.

## ஒரு port சரியா செய்ய வேண்டியவை

- `path.Clean`: Go-வோட `lazybuf` பின்னாடி நகர்ந்த பிறகு write index-ல உள்ள byte-ஐ படிக்குது, கடைசியா வச்சிருந்த byte-ஐ இல்ல (Go-வோட சொந்த test table-ல இருந்து 9 cases).
- `strings.ToLower` ஒவ்வொரு rune-ஐயும் தனியா lower பண்ணும்: `ΣΊΣΥΦΟΣ` என்பது `σίσυφοσ` ஆகும், ஆனா Rust-ஓட `to_lowercase` final-sigma rule-ஐ apply பண்ணும். Go `İ`-ஐயும் `i`-ஆ map பண்ணும், ஆனா Rust `i̇` கொடுக்கும்.
- Go strings-ஐ bytes மூலமா slice பண்ணும்; ஒரு rune நடுவே வெட்டப்படும்போது JSON-க்கு ஒரு byte-க்கு ஒரு U+FFFD-ஆ போய் சேரும்.

## வேகம்

Go leaf functions-ஐ சில nanoseconds-ல run பண்ணும், மேலும் ஒரு cgo call மட்டுமே சுமார் 80 ns எடுக்கும். `path`-ல, `bench` port-ஐ ஒரு call-க்கு 0.04x-ஆ அளந்தது: பெரிய units-ஐ port பண்ணுங்க. ஒரு batch-ஆ, வேலை எல்லா cores-லயும் Rust-க்கு நகரும்: 50,000 strings மேல `Slugify` Go-ல 49 ms எடுத்தது, batch **4x வேகமா** run ஆச்சு (per-call port: 0.93x). Batch crates mimalloc கூட allocate பண்ணும்: system allocator கூட Go batch ஒரு thread-ஐ விட மெதுவா இருந்துச்சு.

விவரங்கள்: [ஆறு மொழிகள்](/docs/real-world/six-languages).
