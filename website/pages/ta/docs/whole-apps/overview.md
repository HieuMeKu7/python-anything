---
title: "முழு app-ஐயும் port பண்ணுங்க"
description: "முதல் recording-ல இருந்து pure Rust binary வரைக்கும். Original-ஐ reference-ஆ வச்சுட்டு, அதே மாதிரி வேலை செய்யுற Rust app உருவாக்குறதுதான் இலக்கு."
---

# முழு app-ஐயும் port பண்ணுங்க

Original-ஐ reference-ஆ வச்சுட்டு, அதே மாதிரி வேலை செய்யுற pure Rust app உருவாக்குறதுதான் இலக்கு. உங்க agent Rust எழுதும்; python-anything வேலையை வரிசைப்படுத்தி, scaffold பண்ணி, ஒவ்வொரு step-ஐயும் நிரூபிக்கும். CLIs, HTTP servers மற்றும் libraries.

```
analyze --whole-app ──> app record ──> app front-door ──> per unit: the loop, then app wire ──> app lift
 shape, every           what the app    Rust owns the       gate passes, so the unit answers in    pure Rust,
 dependency, the        does from the   entry point; the     Rust: replay 100%, fallback rate down proved by
 decisions to make      outside         original answers                                           replay
```

## 1. Plan

```sh
python-anything analyze . --whole-app
```

`--whole-app` app-ஓட வடிவம் (CLI, server இல்ல library) மற்றும் entry points, ஒவ்வொரு external dependency-யும் (import பண்ணது இல்ல declare பண்ணது) அதோட Rust crate மற்றும் பொருத்தத்தோட, port பண்ண வேண்டிய வரிசையை pieces-ஆ (ஒண்ணுக்கொண்ணு import பண்ற units ஒண்ணா நகரும்), அப்புறம் recommended பதிலோட எண்ணிட்ட முடிவுகளைச் சேர்க்கும்: keep பண்ண வேண்டிய units, block ஆன units, crate இல்லாத இல்ல partial crate இருக்கிற dependencies.

## 2. முழு app-ஐயும் record பண்ணுங்க, அப்புறம் entry point-ஐ நகர்த்துங்க

1. [`app record` மற்றும் `app replay`](/docs/whole-apps/record-replay) program-ஐ வெளியில இருந்து, ஒரு black box-ஆ நிரூபிக்கும்.
2. [`app front-door`](/docs/whole-apps/front-door) original-க்கு முன்னாடி ஒரு Rust binary-ஐ வைக்கும்; ஒவ்வொரு command-உம் இன்னும் original-ஐத் தான் run பண்ணும்.
3. ஒவ்வொரு unit-உம் [the loop](/docs/concepts/the-loop) வழியா போகும், அப்புறம் `app wire` அதோட commands-ஐ Rust-க்குக் கொடுக்கும்.
4. Fallback rate 0-ல replay pass ஆகி, எல்லா unit-உம் gate pass ஆனதும் [`app lift`](/docs/whole-apps/lift) original மீதான சார்பை (proxy மற்றும் fallback-ஐ) நீக்கி ஒரு தனி pure Rust app-ஐக் கொடுக்கும் — original code-ஐ delete பண்ணவோ மாற்றவோ செய்யாது.

[Servers](/docs/whole-apps/servers) மற்றும் [libraries](/docs/whole-apps/libraries) இதே commands-ஐத் தான் use பண்ணுது.

## Agent இதை எப்படி step by step செய்யும்

[whole-app skill](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/whole-app.md) agent-ஐ வழிநடத்தும், முதல்ல உங்களால மட்டும் எடுக்க முடியுற முடிவுகள்ல இருந்து ஆரம்பிக்கும்:

- **Grilling**: port எதைச் சார்ந்திருக்கோ அந்த எல்லா முடிவும் settle ஆகுற வரைக்கும் agent சுற்றா கேள்விகள் கேட்கும், ஒவ்வொரு கேள்விக்கும் அதோட recommended பதிலோட, அப்புறம் ஒவ்வொரு முடிவையும் `rust/DECISIONS.md`-ல ஒரு ADR-ஆ எழுதும்; original-ஓட terms-ஐ Rust பெயர்களோட map பண்ற `rust/GLOSSARY.md`-உம் இருக்கும்.
- **Research**: background agents ஒவ்வொரு dependency-யோட primary sources-ஐயும் படிச்சு, அவங்க கண்டுபிடிச்ச எல்லா semantic trap-ஓடவும் `rust/research/<topic>.md` எழுதும்.
- **Sessions தாண்டி**: `rust/MAP.md` ஒவ்வொரு unit-ஐயும் அதோட state-ஓட list பண்ணும்; ஒரு session ஆரம்பிக்கிறதுக்கு முன்னாடி ஒரு unit-ஐ claim பண்ணும், ஒவ்வொரு checkpoint-உம் அடுத்த session-க்காக ஒரு `rust/HANDOFF.md` விட்டுப் போகும். ஒரே wave-ல இருக்கிற units-ஐ subagents parallel-ஆ port பண்ணலாம்.
- **Cutover**: agent தன்னால முடிஞ்சதைப் பண்ணிட்டு, உங்களால மட்டும் செய்ய முடியுற steps-க்கு (deploys, DNS, secrets) ஒவ்வொரு step-லயும் திரும்பப் போற வழியோட `rust/cutover.sh` என்ற interactive script-ஐ எழுதும்.

Grilling, research மற்றும் இந்தப் பழக்கங்கள் [Matt Pocock's skills](https://github.com/mattpocock/skills)-ல இருந்து எடுக்கப்பட்டது.

## இது Rust-ஐ பழைய design-க்குள்ளயே lock பண்ணிடாதா?

ரெண்டும் பக்கத்து பக்கத்துல ஓடுற வரைக்கும் மட்டும் தான். Recordings app-ஓட விளிம்புகள்ல நடக்குற behavior-ஐத் தான் check பண்ணும் (ஒரு CLI-யோட output, ஒரு server-ஓட responses, ஒரு module-ஓட exported functions), அதோட internals-ஐ இல்ல. Units இன்னும் bridge தாண்டி போற வரைக்கும் பழைய structure-ஐ mirror பண்ணுங்க; `app lift` original மீதான சார்பை நீக்கினதும் (original-ஐத் தொடாம) Rust-ஐத் தாராளமா restructure பண்ணுங்க, `app replay` இன்னும் அந்த behavior-ஐ நிரூபிக்கும்.

## ஒரு real உதாரணம்

[json-server](/docs/real-world/json-server) எல்லா step-ஐயும் கடந்துச்சு: 514 record ஆன HTTP cases, 99.8% fallback-ல ஒரு front door, முதல்ல reads wire ஆச்சு (22.6% fallback), அப்புறம் எல்லா route-உம் (0%), கடைசியா 514/514 pass ஆகுற pure Rust binary-ஆ lift ஆச்சு.
