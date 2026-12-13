---
title: "Agent set up பண்ணுங்க"
description: "python-anything setup MCP server-ஐயும் workflow skill-ஐயும் Claude Code, Codex, Cursor மற்றும் Gemini CLI-ல register பண்ணும்."
---

# Agent set up பண்ணுங்க

```sh
python-anything setup
```

`setup` அது கண்டுபிடிக்கிற ஒவ்வொரு agent-லயும் MCP server-ஐ சேர்த்து, agent skills படிக்கிற இடத்துல workflow skill-ஐ install பண்ணும். இது உங்க மத்த settings-ஐ அப்படியே வச்சுக்கும், மறுபடியும் run பண்ணாலும் safe தான், மேலும் `--remove` இதை undo பண்ணிரும்.

## எது கூட வேலை செய்யும்

| Agent | `python-anything setup` சேர்க்கிறது |
| --- | --- |
| Claude Code | `~/.claude.json`-ல MCP server, `~/.claude/skills/`-ல skill |
| Codex | `~/.codex/config.toml`-ல MCP server, `~/.codex/skills/`-ல skill |
| Cursor | `~/.cursor/mcp.json`-ல MCP server, `~/.cursor/skills/`-ல skill |
| Gemini CLI | `~/.gemini/settings.json`-ல MCP server |
| வேறு எந்த MCP client-உம் | `python-anything mcp`-ஐ ஒரு stdio server-ஆ நீங்களே manually சேருங்க (கீழே) |

**Community integrations** (Python Anything-ஆல maintain செய்யப்படல): [@lonyness](https://github.com/lonyness) உருவாக்கிய [dsh-python-anything](https://github.com/lonyness/dsh-python-anything) DeepSeek Harness-க்குள்ள Python Anything-ஐ run பண்ணுது. இது engine-ஓட சொந்த pinned copy-ஐ (தற்போது 3.3.0) ship பண்ணுது.

ஏற்கனவே இருக்கிற ஒரு file-ஐ மாத்துறதுக்கு முன்னாடி, `setup` அது பக்கத்துலயே ஒரு copy-ஐ save பண்ணும் (`<file>.python-anything.bak`). `setup --remove` python-anything-ஓட entries-ஐ மட்டும் நீக்கும்; அது save பண்ண copies நீங்க delete பண்ற வரை அங்கயே இருக்கும்.

## MCP server

`python-anything mcp` ஒவ்வொரு step-ஐயும் stdio வழியா ஒரு MCP tool-ஆ serve பண்ணும்: `profile`, `analyze`, `bridge`, `refresh`, `record`, `build`, `diff`, `bench`, `shadow`, `gate`, மற்றும் ஒரு முழு app-க்கு `app_record`, `app_replay`, `app_front_door`, `app_wire`, `app_lift`. ஒவ்வொரு tool, அதோட parameters மற்றும் அது எதைத் தொடலாம்னு தெரிஞ்சுக்க: [MCP tools](/docs/reference/mcp-tools). இந்த server skill-ல இருந்து உருவாக்கப்பட்ட `port_unit` மற்றும் `port_whole_app` என்ற ரெண்டு prompts-ஐயும் தருது.

அதுக்குப் பதிலா ஒரு project-க்கு மட்டும் MCP server-ஐ நீங்களே manually சேர்க்க:

**.mcp.json**
```json
{ "mcpServers": { "python-anything": { "command": "python-anything", "args": ["mcp"] } } }
```

## Skill

Workflow skill ([`skills/python-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/SKILL.md)) loop-ஐ எப்படி run பண்ணணும்னு agent-க்குச் சொல்லும்: profile பண்ணு, plan போட்டு approval-க்காக நில்லு, ஒரு unit-ஐ port பண்ணு, நிரூபி, shadow பின்னாடி ship பண்ணு, அப்புறம் `gate` pass ஆகும்போது மட்டும் முடிஞ்சதுன்னு சொல்லு. ஒரு முழு app-க்கு இது [`whole-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/whole-app.md)-ஐப் பின்பற்றும்; [முழு app-ஐயும் port பண்ணுங்க](/docs/whole-apps/overview) பாருங்க.

## Claude Code plugin

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install python-anything@python-anything
```

இந்த plugin MCP server-ஐயும் skill-ஐயும் கொண்டுவரும்; CLI உங்க `PATH`-ல இருக்கணும்.
