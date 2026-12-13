---
title: "MCP tools"
description: "python-anything MCP server தரும் ஒவ்வொரு tool, அதன் parameters, மற்றும் அது எதைத் தொடலாம்."
---

# MCP tools

`python-anything mcp` ஒவ்வொரு step-ஐயும் stdio வழியா MCP tool-ஆ தரும். `python-anything setup` இதை உங்க agents கூட register பண்ணும் ([Agent set up பண்ணுங்க](/docs/introduction/agents)).

`tests/tools.rs` மூலமா MCP server-ஓட tool list-ல இருந்து `docs/tools.md`-ல generate செய்யப்படுற விவரங்கள் கீழே நேரடியா இணைக்கப்பட்டுள்ளது; கையால edit பண்ணாதீங்க (`UPDATE_TOOLS_DOC=1 cargo test --test tools` இதை மறுபடியும் எழுதும்). ஒவ்வொரு tool-உம் அதே options-ஓட ஒரு CLI command-ஆவும் இருக்கு. Agents-க்கு server அனுப்புற மாதிரியே tool மற்றும் parameter விவரங்கள் ஆங்கிலத்துலயே இருக்கும்.

<!-- include: docs/tools.md -->
