---
title: "Servers"
description: "அதே commands தான் HTTP servers-ஐயும் நிரூபிக்கும். --http, --fresh, --arg மற்றும் --pace, அப்புறம் எந்த unit-உம் பதில் சொல்லாத எல்லா route-ஐயும் proxy பண்ற ஒரு axum front door."
---

# Servers

அதே commands தான் HTTP servers-ஐயும் நிரூபிக்கும். `--http` அந்த command ஒரு server-ஐ start பண்ணுதுன்னு சொல்லும்; இது அதோட port-ஐ `PORT` இல்ல command-ல இருக்கிற `{port}`-ல இருந்து எடுக்கும் (எப்பவும் ஒரே port-ல listen பண்ற ஒண்ணுக்கு `--port`):

```sh
python-anything app record . --http -- node server.js
python-anything app replay .
python-anything app front-door .                                    # axum: எல்லா route-உம் proxy ஆகும்
python-anything app wire . api --route 'GET /users/{id}' --route '*'
python-anything app lift .
```

- Requests app-ஓட docs-ல இருக்கிற `curl` வரிகள் (`curl -X POST -d ... http://localhost:8080/x`,
  `--data-binary @file` raw bytes-ஆ அனுப்பப்படும், `-F`/`--form` ஒரு `multipart/form-data` upload-ஆ),
  `--inputs` (`{"name", "method", "path", "headers", "body" | "body_base64" | "body_file"}`,
  inputs file-க்கு இல்ல repository-க்கு relative-ஆ இருக்கிற `body_file`) மற்றும் traps-ல இருந்து வருது: path segments மற்றும் query
  values CLI arguments-க்குப் போடுற அதே traps-க்கு மாற்றப்படும், bodies text மற்றும் JSON traps-க்கு, அப்புறம் ஒரு
  தெரியாத route. ஒவ்வொரு run-உம் server-ஐ புதுசா start பண்ணி பெயர் வரிசையில requests அனுப்பும், அதனால requests-க்கு இடையில
  state தக்கவைக்கப்படும், முன்னாடி வந்த request-ஐத் திரும்பச் செய்யுற ஒரு input (ஒரு write-க்கு அப்புறம் ஒரு read)
  அதுக்கே உரிய தனி case ஆகும்.
- Files-ல state வச்சிருக்கிற ஒரு server-க்கு ஒவ்வொரு start-க்கும் ஒரு புது copy கிடைக்கும்: `--fresh db.json` (ஒரு file
  இல்ல folder, திரும்பத் திரும்பக் கொடுக்கலாம்) `http/files/`-ல snapshot செய்யப்பட்டு original, front door இல்ல ஒரு build
  start ஆகுற ஒவ்வொரு தடவையும் ஒரு புது working directory-ல copy ஆகும்; `--arg db.json` என்பது ஒவ்வொரு start-க்கும்
  அதோட command-க்கு அப்புறம் கிடைக்குற ஒரு argument, அதனால Rust binary-யும் original மாதிரியே start ஆகும்.
  `--pace 50` ஒவ்வொரு response-க்கு அப்புறமும் 50 ms காத்திருக்கும், server பதில் சொன்னதுக்கு அப்புறம் செய்யுற வேலைக்காக (அது இப்போ
  எழுதினதை ஒரு file watcher reload பண்றது போல). Connections ஏற்க ஒரு server-க்கு 60 seconds கிடைக்கும்;
  `--ready-timeout 180` மெதுவா start ஆகுற ஒண்ணுக்கு (ஒரு JVM, .NET) அதிக நேரம் கொடுக்கும், மற்றும் `--ready-timeout 5` எப்பவுமே
  listen பண்ணாத ஒரு build-ஐ வேகமா fail பண்ணும். Routes வேலை செய்யுறதுக்கு முன்னாடியே port திறக்குற ஒரு framework-க்கு
  `--ready "GET /health"` கொடுக்கலாம்: port திறந்ததுக்கு அப்புறம், அது 2xx பதில் சொல்லுற வரைக்கும் record, replay மற்றும் front door
  மூலமா அதே காத்திருப்பு நேரத்துக்குள்ள அந்த request அனுப்பப்படும்.
- Cases எல்லாமே `rust/app-cases/http/<case>.toml` (request, status மற்றும் முக்கியமான headers)
  மற்றும் `<case>.body` (ரெண்டு runs வித்தியாசப்பட்ட இடத்துல `[..]`-ஓட response body). Date, server மற்றும்
  மத்த per-response headers விட்டுடப்படும்; உங்களுக்குத் தேவையில்லாத எந்த header வரியையும் delete பண்ணிரலாம்.
- Front door என்பது original-ஐ அதுக்கே உரிய ஒரு port-ல start பண்ணி, எந்த unit-உம் பதில் சொல்லாத எல்லா route-ஐயும் proxy பண்ற
  ஒரு axum server. `wire --route` axum routes எடுக்கும்: `METHOD /path/{param}`, எந்த method-க்குமான `/path`,
  மத்த எல்லாத்துக்கும் `*`; glue-க்கு route, அதோட parameters மற்றும் request கிடைக்கும். `lift` proxy-ஐ நீக்கிரும்;
  HTTP cases அப்புறம் `app replay` கூட CI-ல run ஆகும்.

## Live traffic-ஐ shadow பண்ணுங்க

Record ஆன cases docs, `--inputs` மற்றும் traps யோசிச்சதை cover பண்ணும். `app shadow` ஒரு build-ஐ
நிஜ requests மேலயும் check பண்ணும்: ஒரு proxy ஒவ்வொரு request-ஐயும் original-க்கு அனுப்பி, அதோட பதிலை client-க்கு
byte-க்கு-byte அப்படியே திருப்பி அனுப்பிட்டு, அப்புறம் அதே request-ஐ build-க்கு அனுப்பி ரெண்டு பதில்களையும்
(status, ஒரு recording விட்டுடுற per-response headers தவிர மத்த headers, body) save பண்ண normalizers கூட ஒப்பிடும்:

```sh
python-anything app shadow . --build rust/app/target/release/app --listen 8080
python-anything app shadow . --build ./server-rs --upstream 127.0.0.1:3000 --keep
```

- Clients-க்கு எப்பவுமே original-ஓட பதில் தான் கிடைக்கும்; requests ஒரு நேரத்துல ஒண்ணு தான் handle ஆகுறதால, build கூட நடக்குற பரிமாற்றமும் ஒப்பீடும் முடியுற வரைக்கும் அடுத்த request காத்திருக்கும்.
- Original நிஜமாவே run ஆகும்: save பண்ண command அதை start பண்ணும் (அதோட save பண்ண `--arg`s-ஓட), இல்ல `--upstream HOST:PORT` ஏற்கனவே ஓடிக்கிட்டு இருக்கிற ஒண்ணைக் காட்டும். ஒவ்வொரு side effect-உம் அங்க ஒரு தடவை நடக்கும்.
- Build அதுக்கே உரிய ஒரு port-ல எப்பவும் on-ல இருக்கிற `--effects`-ஓட HTTP மற்றும் mail sinks கூட run ஆகும் (`HTTP_PROXY`, `SMTP_HOST`, `SMTP_PORT` மற்றும் save பண்ண எந்த `--effect-env`-உம்), அப்புறம் `--fresh` paths அது start ஆகும்போது repository-ல இருந்து அதுக்கே உரிய ஒரு working directory-ல copy ஆகும். ஆனா HTTP மற்றும் mail sinks இந்த proxy மற்றும் SMTP variables-ஐப் பயன்படுத்துற traffic-ஐ மட்டும் தான் கவர் பண்ணும்; நேரடி network connections block செய்யப்படாது, அவை உண்மையான services-ஐ அடையக்கூடும். அதனால `app shadow` run பண்றதுக்கு முன்னாடி external endpoints-ஐ isolated targets-க்கு point பண்ணுங்க (`--db-reset` மற்றும் `--db-dump` run ஆகாது, network வழியா build அடையுற ஒரு database isolate ஆகாது). Build-ஓட effects விடப்படும், ஒப்பிடப்படாது.
- Record பண்ணும்போது original-ஓட சொந்த runs-க்கு இடையிலயே value மாறின ஒரு header இருக்குதான்னு மட்டும் check ஆகும்.
- ஒவ்வொரு mismatch-உம் `rust/app-cases/shadow/mismatches.jsonl`-ல method, path-ஓட ஒரு hash மற்றும்
  வேறுபட்ட ஒவ்வொரு field-க்கும் (`body`, `status`, `header content-type`) `app replay --redact` எழுதுற மாதிரி அதோட shape-ஓட ஒரு வரியா இருக்கும்:
  எங்க முதல்ல வேறுபடுது, kind, line மற்றும் column, lengths — எப்பவும் values இருக்காது. Terminal-உம் அதையே காட்டும்,
  கடைசியில தனித்துவமான differences எத்தனை requests-ஐ cover பண்ணுதுன்னு காட்டும். `--keep` அந்த request-ஐயே
  `rust/app-cases/shadow/inputs.jsonl`-ல append பண்ணும், இதை `app record --inputs` ஒரு case-ஆ மாத்திரும், அதனால
  live-ல பார்த்த ஒரு mismatch அதுக்கப்புறம் முழு diff-ஓட replay ஆகும்.
- இது Ctrl-C அழுத்துற வரைக்கும் ஓடும்; `--requests 100` என்பது 100 requests-க்கு அப்புறம் நின்னுட்டு எதுவும் mismatch ஆனா exit 1 தரும்.
  CLIs இன்னும் cover ஆகல, இது நிறுத்துற வரைக்கும் ஓடுறதால இதுக்கு MCP tool எதுவும் இல்ல.

## ஒரு real உதாரணம்

[json-server](/docs/real-world/json-server)-க்கு `--fresh`, `--arg` மற்றும் `--pace` தேவைப்பட்டுச்சு: அது ஒவ்வொரு write-லயும் அதோட database-ஐத் திருப்பி எழுதும், அப்புறம் அதோட file watcher வேகமா அடுத்து வர்ற ஒரு write-ஐ undo பண்ணிடும்.
