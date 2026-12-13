---
title: Настройка агента
description: python-anything setup регистрирует MCP-сервер и навык рабочего процесса в Claude Code, Codex, Cursor и Gemini CLI.
---

# Настройка агента

```sh
python-anything setup
```

`setup` добавляет MCP-сервер в каждый найденный агент и устанавливает навык рабочего процесса туда, откуда агент читает навыки. Остальные настройки сохраняются, повторный запуск безопасен, а `--remove` отменяет изменения.

## Поддерживаемые агенты

| Агент | Что добавляет `python-anything setup` |
| --- | --- |
| Claude Code | MCP-сервер в `~/.claude.json`, навык в `~/.claude/skills/` |
| Codex | MCP-сервер в `~/.codex/config.toml`, навык в `~/.codex/skills/` |
| Cursor | MCP-сервер в `~/.cursor/mcp.json`, навык в `~/.cursor/skills/` |
| Gemini CLI | MCP-сервер в `~/.gemini/settings.json` |
| Любой другой MCP-клиент | добавьте `python-anything mcp` как stdio-сервер вручную (см. ниже) |

Перед изменением существующего файла `setup` сохраняет копию рядом с ним (`<file>.python-anything.bak`). `setup --remove` удаляет только записи python-anything; сохранённые копии остаются, пока вы их не удалите.

## MCP-сервер

`python-anything mcp` предоставляет каждый шаг как MCP-инструмент через stdio: `profile`, `analyze`, `bridge`, `refresh`, `record`, `build`, `diff`, `bench`, `shadow`, `gate`, а для целого приложения `app_record`, `app_replay`, `app_front_door`, `app_wire`, `app_lift`. Все инструменты, их параметры и то, что они могут затронуть: [Инструменты MCP](/docs/reference/mcp-tools). Сервер также предлагает два промпта, `port_unit` и `port_whole_app`, собранных из навыка.

Чтобы вместо этого добавить MCP-сервер вручную в один проект:

**.mcp.json**
```json
{ "mcpServers": { "python-anything": { "command": "python-anything", "args": ["mcp"] } } }
```

## Навык

Навык рабочего процесса ([`skills/python-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/SKILL.md)) объясняет агенту, как проходить цикл: профилировать, составить план и остановиться для одобрения, портировать один модуль, доказать его корректность, выкатить за теневым режимом и считать работу завершённой, только когда проходит `gate`. Для целого приложения он следует [`whole-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/python-anything/whole-app.md); см. [Портирование целого приложения](/docs/whole-apps/overview).

## Плагин для Claude Code

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install python-anything@python-anything
```

Плагин приносит MCP-сервер и навык; CLI должен быть в вашем `PATH`.
