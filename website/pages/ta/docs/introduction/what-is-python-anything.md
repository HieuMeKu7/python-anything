---
title: "python-anything-ன்னா என்ன"
description: "உங்க app இப்போ என்ன செய்யுதுன்னு python-anything record பண்ணி, Rust-ல மாற்றி எழுதுற ஒவ்வொரு பகுதியையும் அந்த recording கூட check பண்ணி, முழு app-உம் pure Rust ஆகுற வரை சரிபார்க்கும்."
---

# python-anything-ன்னா என்ன

<p class="lead">உங்க முழு app-ஐயும் கொஞ்சம் கொஞ்சமா Rust-ல மாற்றி எழுதுங்க. உங்க Node.js (TypeScript/JavaScript), Python, C, Go, Ruby இல்ல Java app இப்போ என்ன செய்யுதுன்னு python-anything record பண்ணும்; அப்புறம் அடுத்த பகுதிக்குப் போறதுக்கு முன்னாடி, Rust-ல மாற்றி எழுதுற ஒவ்வொரு பகுதியையும் அந்த recording கூட ஒப்பிட்டு check பண்ணும் — கடைசியில முழு app-உம் pure Rust ஆகுற வரைக்கும்.</p>

இது CLIs, HTTP servers மற்றும் libraries-ல வேலை செய்யும். உங்க coding agent (Claude Code, Codex, Cursor, Gemini CLI) இல்லன்னா நீங்களே Rust எழுதுவீங்க. PHP மற்றும் C# இப்போ [preview](/docs/languages/php)-ல இருக்கு.

## இது என்ன செய்யும், என்ன செய்யாது

python-anything code-ஐ அப்படியே translate பண்ணாது. ஒரு agent-ஆல நம்பகமா guess பண்ண முடியாத விஷயங்களை இது கொடுக்கும்:

- **நேரம் எங்க போகுது**: `profile` ஒரு real workload-ஐ run பண்ணி, அதிக நேரம் எடுக்கிற hot functions-ஐ வரிசைப்படுத்தும்;
- **எதை முதல்ல port பண்ணணும், எந்த வரிசையில**: `analyze` units, waves, risks மற்றும் crates-ஐ plan பண்ணும்;
- **ஒரு bridge**, அதனால மத்த code பழைய API கொஞ்சமும் மாறாம Rust-ஐ call பண்ணும் (`bridge`);
- **port கட்டாயம் match ஆக வேண்டிய துல்லியமான behavior**: `record` original code-ஐ edge cases-ல run பண்ணி, அது return பண்றதையும் throw பண்றதையும் save பண்ணும்;
- **அதை ship பண்ண ஒரு safe-ஆன வழி**: `shadow` ரெண்டையும் பக்கத்து பக்கத்துல run பண்ணும்;
- **ஒரு port எப்போ முடிஞ்சதுன்னு சொல்ற gate**: `gate`.

Original code தான் எப்பவுமே source of truth. `diff` record ஆன ஒவ்வொரு case-ஐயும் Rust மேல replay பண்ணும்; எல்லாம் match ஆகி `gate` pass ஆகுற வரை எதுவுமே ship ஆகாது.

## நாலு steps

| Step | என்ன நடக்கும் |
| --- | --- |
| **Record** | `record` original code-ஐ generate ஆன edge cases, semantic traps மற்றும் உங்க சொந்த inputs-ல run பண்ணி, அது return பண்றதையும் throw பண்றதையும் save பண்ணும். |
| **Port** | `bridge` Rust crate-ஐயும் ஒரு wrapper-ஐயும் உருவாக்கும், அதனால callers பழைய API-ஐயே வச்சுக்கலாம். நீங்களோ உங்க agent-ஓ Rust எழுதுவீங்க. |
| **Check** | `diff` record ஆன ஒவ்வொரு case-ஐயும் Rust மேல replay பண்ணும்; எல்லாம் match ஆகி `gate` pass ஆகுற வரை எதுவுமே ship ஆகாது. |
| **Lift** | Fallback இல்லாம replay pass ஆகி, எல்லா unit-உம் gate pass பண்ணும்போது `app lift` அதை ஒரு pure Rust app-ஆ மாத்திரும். Original code-ஐ தொடவே மாட்டோம். |

## Rust எப்பவுமே வேகமா இருக்குமா?

இல்ல, அதையே python-anything நேரடியா சொல்லிரும். ஒவ்வொரு item-க்கும் ஒரு தடவை call ஆகுற ஒரு சின்ன function Rust-ல மெதுவா இருக்கலாம், ஏன்னா ஒவ்வொரு call-உம் ஒரு bridge-ஐத் தாண்டணும்; V8, JVM மற்றும் Go அப்படிப்பட்ட functions-ஐ nanoseconds-லயே run பண்ணிரும். `profile` அதைச் சுத்தி இருக்கிற loop-ஐக் கண்டுபிடிக்கும், `--batch` முழு loop-ஐயுமே நகர்த்தும், அப்புறம் ship பண்றதுக்கு முன்னாடியே `bench` ஒரு verdict கொடுக்கும். அளந்த நம்பர்களைப் பார்க்க — மெதுவான cases உட்பட — [Batches மற்றும் hot paths](/docs/concepts/batches) படிங்க.

## Recording-ல இருக்கிறதை மட்டும் தான் இதால பிடிக்க முடியும்

Pass ஆச்சுன்னா record ஆன எல்லா cases கூடயும் Rust match ஆகுதுன்னு அர்த்தம், அதுக்கு மேல எதுவும் இல்ல. ஒரு green gate-ஐ நம்புறதுக்கு முன்னாடி [இதால எதைப் பிடிக்க முடியாது](/docs/concepts/limits) படிச்சுப் பாருங்க.

::: warning ஒரு copy-ல run பண்ணுங்க
`record` மற்றும் `app record` உங்க original code-ஐ run பண்ணி, ஒவ்வொரு function-ஐயும் (அல்லது முழு app-ஐயும்) நிறைய generate ஆன inputs-ல call பண்ணும்; `app record` ஒவ்வொரு case-ஐயும் ரெண்டு தடவை run பண்ணும். `diff`, `gate` மற்றும் `app replay` அதே cases-ஐப் port மேலயோ original மேலயோ மறுபடியும் run பண்ணும். Files எழுதுற, database கூட பேசுற இல்ல network-ஐ call பண்ற code ஒவ்வொரு case-க்கும் அதை ஒரு தடவை செய்யும். அதனால இதை project-ஓட ஒரு copy-ல, test database கூட, environment-ல எந்த production credentials-உம் இல்லாம run பண்ணுங்க.
:::

## அடுத்த steps

- [Quick start](/docs/introduction/quick-start): இதை install பண்ணி, உங்க agent கிட்ட முதல் port-ஐக் கேளுங்க.
- [The loop](/docs/concepts/the-loop): ஒரு unit-க்கான ஒவ்வொரு step.
- [முழு app-ஐயும் port பண்ணுங்க](/docs/whole-apps/overview): முதல் recording-ல இருந்து pure Rust binary வரை.
- [Real-world ports](/docs/real-world/overview): json-server, Fuse.js, vercel/ms மற்றும் பல — வேகமான முடிவுகள் பக்கத்துலயே மெதுவான முடிவுகளும்.
