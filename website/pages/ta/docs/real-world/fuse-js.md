---
title: "Fuse.js"
description: "Rust-ல Fuse.js string-list search. 3,414/3,414 record ஆன cases match ஆகுது, byte-identical results, 50,000 strings-ல 32x வேகம்."
---

# Fuse.js

[Fuse.js](https://github.com/krisk/Fuse) (20k stars, வாரத்துக்கு சுமார் 20 million npm downloads,
commit `edf2fb6`) எண்ணற்ற search boxes பின்னாடி இருக்கிற fuzzy-search library. python-anything 1.6 (unreleased)
வெச்சு port பண்ணப்பட்டது; crate [`demo/real-world/fuse-rs`](https://github.com/erkamyaman/rust-anything/tree/main/demo/real-world/fuse-rs)-ல இருக்கு.

`analyze` `src/`-ஓட எல்லா folder-ஐயும் ஒரே import cycle-ல போட்டுச்சு, அதனால Fuse-ஐ file பை file-ஆ port பண்ண முடியாது.
அதுக்குப் பதிலா ஒரு search அதிக நேரம் செலவிடுற path-ஐ port எடுக்குது: ஒரு 54-line adapter
(`adapter/relevance.ts`) Fuse-ஓட `BitapSearch`, field norm மற்றும் `computeScoreSingle`-ல இருந்து உருவாக்கி, ஒரு string list-ல
இருக்கிற ஒரு string-க்கான Fuse-ஓட சொந்த score-ஐ export பண்ணுது. 50,000 strings மேல நடக்குற search 50,000 தடவை run பண்ணுறது
இந்த function-ஐத்தான். `bridge --batch relevance:text` strings-ஐ Rust-லயே வெச்சுக்கிட்டு எல்லா cores-லயும்
அனைத்து மேலயும் search run பண்ணுது.

| Step | Result |
| --- | --- |
| adapter | எந்த Rust code-உம் எழுதுறதுக்கு முன்னாடியே 81 queries மற்றும் option sets-ல adapter-ஓட ranking `new Fuse(list).search(q)`-க்குச் சமமா இருக்கு |
| `record --inputs` | 3,414 cases: Fuse-ஓட சொந்த fixtures-ல இருந்து titles, non-ASCII, emoji, 32 units-க்கு மேல நீளமான patterns, support பண்ணுற எல்லா option-உம், மற்றும் தப்பான type options (refuse பண்ணப்பட்டது, 149 cases) |
| port | அது replace பண்ணுற 839 lines Fuse code-க்கு 673 lines Rust |
| `diff` | முதல் build-லயே 3,414/3,414 match ஆகுது |
| `gate` | pass ஆகுது |
| drop-in | `withRust(Fuse)` string-list searches-க்கு Rust-ல பதில் சொல்லும், மத்த எல்லாத்தையும் Fuse-க்கு அனுப்பிடும்; 360 searches-ல (12 option sets, 15 queries, `limit` உடன் மற்றும் இல்லாம) Fuse-க்கு byte-identical results தருது |

ஒரு query-க்கான search நேரம், Apple M4 (10 cores), Node 24, நேரம் அளக்குறதுக்கு முன்னாடி results ஒரே மாதிரி இருக்கான்னு check பண்ணப்பட்டது:

| List | Fuse.js | Rust | Speedup |
| ---: | ---: | ---: | ---: |
| 1,000 strings | 1.9 ms | 0.1 ms | 18x |
| 10,000 strings | 19.1 ms | 0.7 ms | 27 to 30x |
| 50,000 strings | 91.2 ms | 2.8 ms | **32x** |
| 50,000 strings, ஒரே core | 92.0 ms | 17.5 ms | 5.3x |

Port சரியா செய்ய வேண்டியிருந்த விஷயங்கள்:

- Bitap 32-bit JS integers-ல run ஆகுது: `1 << 31` negative-ஆகும், `(1 << 31) - 1` ஒரு double-ஆக இருந்து அடுத்த shift-ல
  `2147483647`-ஆ மாறும். JS வெச்சிருக்கிற மாதிரியே அந்த values-ஐ port-உம் வெச்சிருக்கு.
- Text UTF-16 code units-ல index ஆகுது, அதனால Fuse-ல இருக்கிற மாதிரியே ஒரு emoji ரெண்டு positions எடுக்கும்.
- `ignoreDiacritics` என்பது NFD கூட combining-mark ranges பட்டியலும் தனிப்பட்ட முறையில் குறிப்பிட்ட சில எழுத்துக்களும்
  (`ł`, `ß`, `ı`); port அதே list-ஐப் பயன்படுத்துது.
- எந்த strings-ஐ Fuse skip பண்ணும்னு `String.prototype.trim` முடிவு பண்ணுது: Rust-ஓட `char::is_whitespace` (இது U+0085-ஐச் சேர்த்துக்கிட்டு
  U+FEFF-ஐ விட்டுடும்) இல்லாம JS whitespace.

Tool-ல கண்டுபிடிச்சு, fix பண்ணப்பட்டது: string items வெச்சிருந்த ஆனா string results இல்லாத batch crates-ல ஒரு unused helper
வந்து `clippy -D warnings` fail ஆச்சு; மேலும் `gate`-ஓட size check அது import பண்ணுற Fuse files-க்குப் பதிலா adapter-ஐ மட்டும்
(54 lines, அதனால 12.5x "ரொம்ப பெருசு") எண்ணிச்சு.

இது எதை cover பண்ணல: `keys` கொண்ட object lists, extended மற்றும் token search, logical queries,
`includeMatches`, custom `sortFn` அல்லது `getFn`. Drop-in அவற்றையெல்லாம் மாற்றமில்லாம Fuse கிட்டயே கொடுத்துடும்.
இந்த speedup கிடைக்கணும்னா searches நடுவுல list Rust-லயே இருக்கணும்; அதை build பண்ணுறதுக்கு Fuse-ஓட சொந்த index
அளவுக்குத்தான் செலவாகும் (50,000 strings-க்கு 2.8 ms-க்கு எதிரா 3.4 ms).
