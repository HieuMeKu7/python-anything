---
title: Install
description: Build this fork from source and set up the Python tools for recording, replay and gate.
---

# Install

## From source

Install Rust 1.97 or later and Cargo. From the repository root use `cargo install --path . --locked`.
To install directly from the fork:

```sh
cargo install --locked --git https://github.com/HieuMeKu7/python-anything
python-anything doctor
```

Use Node 22.6+ for TypeScript and Python 3.10+. Windows needs the TS/JS worker
from protocol 5. Older TS/JS ports use Unix FIFOs; run `python-anything refresh .` in
the port, then rerun `build`, `diff` and `gate` before switching callers.

For an isolated environment on Windows (PowerShell):

```powershell
python -m venv .venv
$env:PYTHON_ANYTHING_PYTHON = (Resolve-Path .\.venv\Scripts\python.exe).Path
$env:Path = "$(Split-Path $env:PYTHON_ANYTHING_PYTHON);$env:Path"
& $env:PYTHON_ANYTHING_PYTHON -m pip install ruff pytest mypy
```

On Linux or macOS:

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install ruff pytest mypy
export PYTHON_ANYTHING_PYTHON="$VIRTUAL_ENV/bin/python"
```

Use the same shell for the [quick start](/docs/introduction/quick-start).
Agent integration is optional: review `python-anything setup --dry-run` first.

For Claude Code, after installing the CLI:

```text
/plugin marketplace add HieuMeKu7/python-anything
/plugin install python-anything@python-anything
```

## Package managers

<!-- include: docs/install.md#package-managers -->

## Update or remove

<!-- include: docs/install.md#update-or-remove -->
