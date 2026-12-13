---
title: "Lift"
description: "Fallback rate 0-ல replay pass ஆகி, எல்லா unit-உம் gate pass ஆனதும் app lift rust/app-ஐ ஒரு pure Rust app-ஆ மாத்திரும்."
---

# Lift

Fallback rate 0-ல replay pass ஆகி, எல்லா unit-உம் gate pass ஆகும்போது, அதை ஒரு pure Rust app-ஆ மாத்துங்க:

```sh
python-anything app lift .
```

- ரெண்டுமே சரி ஆகுற வரைக்கும் `app lift` மறுத்துரும், எது block பண்ணுதுன்னு சொல்லும்: இன்னும் fallback ஆகுற cases, இன்னும் stub-ஆ இருக்கிற glue, gate fail ஆகுற units.
- Original வழங்குற ஒரு obligation (அதோட source-ல இருந்து படிச்சது: exports, commands, flags, routes, environment variables, error paths) முடிவு பண்ணப்படாம இருக்குற வரைக்கும் அது மறுக்கும்: எந்த recorded case-உம் exercise பண்ணாத ஒன்றை `python-anything obligations waive <id>... --reason "<why>" --repo <repo>` மூலமா waive பண்ணுங்க, ledger முழுசுன்னு நிரூபிக்க முடியாத family-ஐ `python-anything obligations attest <family>... --reason "<why>" --repo <repo>` மூலமா attest பண்ணுங்க; மீதி இருக்கிறதை `python-anything obligations <repo> --check` பட்டியலிடும்.
- முதல்ல ஒரு copy மேல, இது fallback path-ஐயும் kill switches-ஐயும் நீக்கி, ஒவ்வொரு unit crate-ஐயும் `rust/app`-ஓட plain library-ஆ மாத்தி (`cdylib`, bindings இல்ல generate ஆன wrappers இல்லாம), `rust/app/tests/app_cases.rs` சேர்க்கும்; இது `cargo test`-ல trycmd வச்சு `rust/app-cases`-ஐ run பண்ணும், அதனால CI-க்கு cargo தவிர வேற எதுவும் தேவையில்ல.
- அப்புறம் lift checklist-ஐ run பண்ணும்: ஒவ்வொரு unit மேலயும் `rust/app` மேலயும் fmt, clippy `-D warnings` மற்றும் tests, `rust/DECISIONS.md`-ல சொல்லியிருக்கிற ஒவ்வொரு target-உம் install ஆகியுள்ள இடத்துல build இல்ல check ஆகும், run time-ல படிக்கப்படுற files மற்றும் embed ஆகாத asset folders, அப்புறம் pure binary மேல replay. இது எல்லாம் pass ஆனா மட்டும் தான் மாற்றங்கள் திருப்பி எழுதப்படும். Original-ஐத் தொடவே மாட்டோம்.

## Lift-க்கு அப்புறம்

Units-க்கு இனிமேல் எந்த bindings-உம் இருக்காது. json-server-ல, ஒவ்வொரு crate-ஓட `tests/recorded.rs`-உம் அதோட record ஆன cases-ஐ port மேல replay பண்ணுது: 514 HTTP cases பக்கத்துலயே எல்லா 3,399 cases-உம் `cargo test` கூட run ஆகுது.

Original போனதுக்கு அப்புறம், Rust-ஐத் தாராளமா restructure பண்ணுங்க; `app replay` இன்னும் அந்த behavior-ஐ நிரூபிக்கும்.

## அப்புறம் cut over

Workflow skill agent-ஐ தன்னால முடிஞ்சதைப் பண்ண வச்சுட்டு, உங்களால மட்டும் செய்ய முடியுற steps-க்கு (deploys, DNS, secrets) ஒவ்வொரு step-லயும் திரும்பப் போற வழியோட `rust/cutover.sh` என்ற interactive script-ஐ எழுத வைக்கும்.
