---
title: "Front door மற்றும் wire"
description: "app front-door original-க்கு முன்னாடி ஒரு Rust binary-ஐ வைக்கும்; ஒரு unit gate pass ஆனதும் app wire அதோட commands-ஐ Rust port-க்கு கொடுக்கும்."
---

# Front door மற்றும் wire

முதல்ல entry point-ஐ Rust-க்கு நகர்த்துங்க, அப்புறம் ஒரு நேரத்துல ஒரு unit-ன்னு commands-ஐ அதுகிட்ட கொடுங்க:

```sh
python-anything app front-door .                            # rust/app: ஒவ்வொரு command-உம் original-ஐ run பண்ணும்
python-anything app wire . textkit --command upper          # textkit-rs gate pass ஆனதுக்கு அப்புறம்
# rust/app/src/units/textkit.rs-ல glue எழுதுங்க, அப்புறம்:
python-anything app wire . textkit                          # மறுபடியும் 100%, குறைஞ்ச fallback rate
```

## Front door

`app front-door` app பெயர்லயே ஒரு Rust binary-ஆ `rust/app`-ஐ scaffold பண்ணும்: record ஆன cases-ல இருக்கிற commands மற்றும் flags-க்கான ஒரு clap parser; இதுல ஒவ்வொரு command-உம் அதே argv, stdin மற்றும் environment-ஓட original-ஐ run பண்ணி, அதோட output மற்றும் exit code-ஐ அப்படியே கொடுக்கும். ஒவ்வொரு fallback-உம் எண்ணப்படும், அதனால புது front door-ஐ replay பண்ணா 100% fallback-ல 100% passed கிடைக்கும் (அதைக் காட்டவே இது build ஆகி replay பண்ணும்). இது எப்பவுமே `rust/app`-ஐ overwrite பண்ணாது: அதுக்கு அப்புறம் அந்த code உங்களோடது.

## ஒரு unit-ஐ wire பண்ணுங்க

`app wire <repo> <unit> --command <name>`:

1. unit crate மேல `gate` run பண்ணும் (அது இப்போதான் pass ஆச்சுன்னா `--skip-gate`);
2. அதை `rust/app`-ல ஒரு library-ஆ சேர்க்கும்;
3. நீங்களோ உங்க agent-ஓ fill பண்றதுக்காக `src/units/<unit>.rs`-ஐ ஒரு தடவை எழுதும்: arguments-ஐ parse பண்ணுங்க, `<crate>::port` call பண்ணுங்க, original print பண்றதை print பண்ணுங்க;
4. commands-ஐ அதுக்கு route பண்ணி, அப்புறம் build பண்ணி replay பண்ணும்.

Glue எழுதினதுக்கு அப்புறம் மறுபடியும் run பண்ணுங்க: 100% passed மற்றும் குறைஞ்ச fallback rate. Lift வரைக்கும் wire பண்ண ஒரு unit-ஐத் திருப்பி original-க்கு அனுப்ப `PYTHON_ANYTHING_UNIT_<NAME>=original` use பண்ணலாம்.

Command பெயர் எதுவும் இல்லாத argv-க்கு (arguments இல்லாதது, தெரியாத commands, usage errors) app-ஓட சொந்த பெயரையே ஒரு command-ஆ wire பண்ணுங்க (`--command mytool`).

## எதுவுமே original-க்குத் திருப்பி call பண்ணாது

Front door original-ஐ ஒரு தனி process-ஆ run பண்ணும் (இல்ல HTTP-ஐ அதுக்கு forward பண்ணும்), bridge பண்ண units-ஐ original தான் call பண்ணுமே தவிர எதிர்மாறா எப்பவும் நடக்காது, அப்புறம் callbacks source language-லயே இருக்கும்.

Servers commands-க்குப் பதிலா routes use பண்ணும்: [Servers](/docs/whole-apps/servers) பாருங்க. Libraries அதோட public API-ஐ use பண்ணும்: [Libraries](/docs/whole-apps/libraries) பாருங்க.
