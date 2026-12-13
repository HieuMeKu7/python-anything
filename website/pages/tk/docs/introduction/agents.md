---
title: Agentiňizi sazlaň
description: python-anything setup MCP serweri we workflow skill-ini Claude Code, Codex, Cursor we Gemini CLI bilen hasaba alýar.
---

# Agentiňizi sazlaň

```sh
python-anything setup
```

`setup` tapan her agentine MCP serweri goşýar we workflow skill-ini agentiň skill-leri okaýan ýerine gurnaýar. Ol beýleki sazlamalaryňyzy saklaýar, ony gaýtadan işletmek howpsuz, `--remove` bolsa ony yzyna gaýtarýar.

## Haýsy agentler bilen işleýär

| Agent | `python-anything setup` näme goşýar |
| --- | --- |
| Claude Code | `~/.claude.json` içinde MCP serwer, `~/.claude/skills/` içinde skill |
| Codex | `~/.codex/config.toml` içinde MCP serwer, `~/.codex/skills/` içinde skill |
| Cursor | `~/.cursor/mcp.json` içinde MCP serwer, `~/.cursor/skills/` içinde skill |
| Gemini CLI | `~/.gemini/settings.json` içinde MCP serwer |
| Islendik başga MCP müşderi | `python-anything mcp` buýrugyny stdio serwer hökmünde el bilen goşuň (aşakda) |

Bar bolan faýly üýtgetmezden öň `setup` onuň nusgasyny ýanynda saklaýar (`<file>.python-anything.bak`). `setup --remove` diňe python-anything-iň ýazgylaryny aýyrýar; onuň saklan nusgalary siz olary pozýançaňyz galýar.

## MCP serwer

`python-anything mcp` her ädimi stdio arkaly MCP guraly hökmünde hödürleýär: `profile`, `analyze`, `bridge`, `refresh`, `record`, `build`, `diff`, `bench`, `shadow`, `gate`, tutuş programma üçin bolsa `app_record`, `app_replay`, `app_front_door`, `app_wire`, `app_lift`. Her gural, onuň parametrleri we onuň nämä degip biljekdigi: [MCP gurallary](/docs/reference/mcp-tools). Serwer şeýle hem skill-den gurlan iki prompt hödürleýär: `port_unit` we `port_whole_app`.

MCP serweri ýeke taslama el bilen goşmak üçin:

**.mcp.json**
```json
{ "mcpServers": { "python-anything": { "command": "python-anything", "args": ["mcp"] } } }
```

## Skill

Workflow skill-i ([`skills/python-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/SKILL.md)) agente aýlawy nähili işletmelidigini aýdýar: profillemek, meýilleşdirmek we tassyklama üçin saklanmak, bir birligi geçirmek, ony subut etmek, ony shadow arkasynda çykarmak we diňe `gate` geçende işi tamamlanan hasaplamak. Tutuş programma üçin ol [`whole-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/whole-app.md) faýlyna eýerýär; [Tutuş programmany geçirmek](/docs/whole-apps/overview) sahypasyna serediň.

## Claude Code plugin-i

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install python-anything@python-anything
```

Plugin MCP serweri we skill-i getirýär; CLI siziň `PATH` içiňizde bolmaly.
