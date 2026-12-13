---
title: Агентті баптау
description: python-anything setup MCP серверді және workflow skill-ін Claude Code, Codex, Cursor және Gemini CLI ішінде тіркейді.
---

# Агентті баптау

```sh
python-anything setup
```

`setup` тапқан әр агентке MCP серверді қосады және workflow skill-ін агент skill-дерді оқитын жерге орнатады. Ол басқа баптауларыңызды сақтайды, оны қайта іске қосу қауіпсіз, ал `--remove` барлығын кері қайтарады.

## Үйлесімді агенттер

| Агент | `python-anything setup` қосатыны |
| --- | --- |
| Claude Code | `~/.claude.json` ішінде MCP сервер, `~/.claude/skills/` ішінде skill |
| Codex | `~/.codex/config.toml` ішінде MCP сервер, `~/.codex/skills/` ішінде skill |
| Cursor | `~/.cursor/mcp.json` ішінде MCP сервер, `~/.cursor/skills/` ішінде skill |
| Gemini CLI | `~/.gemini/settings.json` ішінде MCP сервер |
| Кез келген басқа MCP клиент | `python-anything mcp` командасын stdio сервер ретінде қолмен қосыңыз (төменде) |

Бар файлды өзгертпес бұрын `setup` оның көшірмесін қасына сақтайды (`<file>.python-anything.bak`). `setup --remove` тек python-anything жазбаларын алып тастайды; ол сақтаған көшірмелер өзіңіз жоймайынша қала береді.

## MCP сервер

`python-anything mcp` әр қадамды stdio арқылы MCP құралы ретінде ұсынады: `profile`, `analyze`, `bridge`, `refresh`, `record`, `build`, `diff`, `bench`, `shadow`, `gate`, ал бүкіл қолданба үшін `app_record`, `app_replay`, `app_front_door`, `app_wire`, `app_lift`. Әр құрал, оның параметрлері және ол неге қол тигізуі мүмкін: [MCP құралдары](/docs/reference/mcp-tools). Сервер сондай-ақ skill негізінде құрылған екі prompt ұсынады: `port_unit` және `port_whole_app`.

MCP серверді оның орнына бір жобаға қолмен қосу үшін:

**.mcp.json**
```json
{ "mcpServers": { "python-anything": { "command": "python-anything", "args": ["mcp"] } } }
```

## Skill

Workflow skill ([`skills/python-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/SKILL.md)) агентке циклды қалай жүргізу керектігін айтады: профайлдау, жоспарлап, мақұлдау үшін тоқтау, бір бірлікті порттау, оны дәлелдеу, shadow артында шығару және тек `gate` өткенде ғана дайын деп санау. Бүкіл қолданба үшін ол [`whole-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/whole-app.md) файлын ұстанады; [Бүкіл қолданбаны порттау](/docs/whole-apps/overview) бетін қараңыз.

## Claude Code плагині

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install python-anything@python-anything
```

Плагин MCP серверді және skill-ді әкеледі; CLI сіздің `PATH` ішінде болуы керек.
