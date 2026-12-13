---
title: "Real-world ports"
description: "உண்மையான code-ஐ python-anything சந்திச்சப்போ என்ன ஆச்சு, வேகமான results பக்கத்துலயே மெதுவான results-உம், இதனால tool-ல என்ன மாறுச்சுன்னும் பாருங்க."
---

# Real-world ports

உண்மையான code-ஐ python-anything சந்திச்சப்போ என்ன ஆச்சு, அதனால tool-ல என்ன மாறுச்சுன்னு இங்க பாக்கலாம். கீழ உள்ள ஒவ்வொரு number-உம் முதல்ல results ஒரே மாதிரி இருக்கான்னு check பண்ணிட்டு எடுத்த benchmark-ல இருந்து வந்தது; வேகமான cases பக்கத்துலயே மெதுவான cases-உம் list பண்ணியிருக்கோம்.

| Port | இது என்ன | Result |
| --- | --- | --- |
| [json-server](/docs/real-world/json-server) | ஒரு முழு Node server, `app record`, `front-door`, `wire` மற்றும் `lift` வெச்சு end-to-end port பண்ணப்பட்டது | 514/514 record ஆன HTTP cases pass பண்ணுற pure Rust binary; ஆறு units `gate` pass பண்ணுது |
| [Fuse.js](/docs/real-world/fuse-js) | fuzzy search, search அதிக நேரம் செலவிடுற path | 3,414/3,414 cases match ஆகுது; 50,000 strings-ல 32x வேகம் (ஒரே core-ல 5.3x) |
| [vercel/ms](/docs/real-world/vercel-ms) | ஒரு சின்ன duration parser, end-to-end port | 975/975 cases match ஆகுது; ஒரு call-க்கு 0.56x, `parse` batch-ஆ 18x, `format` batch-ஆ 0.8x |
| [x18n](/docs/real-world/x18n) | case-study repository | `packages/core`-ல எல்லா gate-உம் pass ஆகுது, bridge வழியா TS-ஐ விட மெதுவு; இதோட search batch-ஆ 18-22x |
| [ஆறு மொழிகள்](/docs/real-world/six-languages) | Go-வோட `path`, Ruby-வோட `shellwords`, Python-ஓட `colorsys`, சின்ன facades பின்னாடி JDK, glibc மற்றும் PHP PEAR `XML_Util`, மற்றும் C# Google.Protobuf `CodedOutputStream.ComputeSize.cs` | எல்லா port-உம் அதோட gate-ஐ pass பண்ணுது (C#-ல ஆவணப்படுத்தப்பட்ட 2 lone-surrogate `known-diffs.jsonl` cases உட்பட), மொத்தம் 17,789 record ஆன cases |
| [Fixtures மற்றும் static runs](/docs/real-world/fixtures) | tool-ஐ stress test பண்ண எழுதின fixtures, மற்றும் run பண்ணாம analyze மட்டும் பண்ணிய libraries | |

உண்மையான ஏதாவது ஒரு project-ஐ port பண்ணீங்களா? அதைப் பத்தி எழுதி அனுப்பலாம்: [Contributing](/docs/project/contributing#share-a-real-port) பாருங்க.
