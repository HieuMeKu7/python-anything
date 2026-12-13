---
title: Set up your agent
description: python-anything setup registers the MCP server and the workflow skill with Claude Code, Codex, Cursor, Gemini CLI and OpenCode.
---

# Set up your agent

```sh
python-anything setup
```

`setup` adds the MCP server to each agent it finds and installs the workflow skill where the agent reads skills. It keeps your other settings, is safe to run again, and `--remove` undoes it.

## First assignment

> Use `analyze` to choose the first suitable TypeScript unit in `start_here`. Record
> the original, read `brief` and `explain worker`, and implement the typed Python stubs.
> Show me the diff and gate results. Leave the switch off until I approve.

For this review, use the separate [loop steps](/docs/concepts/the-loop): `go` can
switch a unit on. For TS/JS, the MCP `bridge` tool accepts `kind: "py-worker"`.
Port commands use `crate` for the port directory, including Python packages.

## Works with

| Agent | `python-anything setup` adds |
| --- | --- |
| Claude Code | MCP server in `~/.claude.json`, skill in `~/.claude/skills/` |
| Codex | MCP server in `~/.codex/config.toml`, skill in `~/.codex/skills/` |
| Cursor | MCP server in `~/.cursor/mcp.json`, skill in `~/.cursor/skills/` |
| Gemini CLI | MCP server in `~/.gemini/settings.json` |
| OpenCode | MCP server in `~/.config/opencode/opencode.json`, skill in `~/.config/opencode/skills/` |
| Any other MCP client | add `python-anything mcp` as a stdio server by hand (below) |

Before changing a file that exists, `setup` saves a copy beside it (`<file>.python-anything.bak`). `setup --remove` takes out only python-anything's entries; the copies it saved stay until you delete them.

## The MCP server

`python-anything mcp` serves every step as an MCP tool over stdio: `go`, `brief`, `explain`, `profile`, `analyze`, `bridge`, `refresh`, `record`, `explore`, `build`, `diff`, `bench`, `shadow`, `gate`, `enable`, `disable`, `report`, `rules`, `fuzz`, `map`, `log`, `cases`, `package` and `selftest`; for a whole app `app_record`, `app_replay`, `app_front_door`, `app_wire`, `app_lift` and `app_drift`; for the obligation registry `obligations`, `obligations_check` and `obligations_fallbacks`; and for a new app `new` and `spec_check`. An answer over the delivery budget (32,768 bytes) comes as a summary with `delivery` facts, and `result` reads the rest of it by JSON pointer, `match` and pages. Every tool, its parameters and what it may touch: [MCP tools](/docs/reference/mcp-tools). The server also offers two prompts, `port_unit` and `port_whole_app`, built from the skill.

To add the MCP server to one project by hand instead:

**.mcp.json**
```json
{ "mcpServers": { "python-anything": { "command": "python-anything", "args": ["mcp"] } } }
```

## The skill

The workflow skill ([`skills/python-anything/SKILL.md`](https://github.com/HieuMeKu7/python-anything/blob/main/skills/python-anything/SKILL.md)) tells the agent how to run the loop: choose by readiness, record, implement, replay and review the gate before switching. For a legacy whole-app Rust rewrite it follows [`whole-app.md`](https://github.com/HieuMeKu7/python-anything/blob/main/skills/python-anything/whole-app.md); see [Port a whole app](/docs/whole-apps/overview). For a new app, with nothing to port, it follows [`new-app.md`](https://github.com/HieuMeKu7/python-anything/blob/main/skills/python-anything/new-app.md): `python-anything new` starts the app with a spec, the user approves its cases with `spec approve`, and `spec check` decides when it is done.

## Claude Code plugin

```text
/plugin marketplace add HieuMeKu7/python-anything
/plugin install python-anything@python-anything
```

The plugin brings the MCP server and the skill; the CLI must be on your `PATH`.
