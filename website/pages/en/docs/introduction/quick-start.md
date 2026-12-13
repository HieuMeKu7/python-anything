---
title: Quick start
description: Record a tiny TypeScript module, implement its Python port and verify it before switching.
---

# Quick start

After [installing from source](/docs/introduction/install), work in a new directory.
Use the same shell for the steps below. No agent, credentials or benchmark required.

## Record the original

```sh
mkdir text-example && cd text-example
printf '%s\n' '{"name":"text-example","type":"module"}' > package.json
printf '%s\n' 'export function double(n: number): number { return n * 2; }' > text.ts
python-anything analyze . --json
python-anything bridge . text.ts --kind py-worker
cd python/text-py
python-anything record .
python-anything brief .
```

## Write one function

Open `text_py/port.py`. Keep the generated signature and replace the
`NotImplementedError` in `double` with:

```python
    return n * 2
```

## Replay, then decide

```sh
python-anything build .
python-anything diff .
python-anything gate .
python-anything report .
```

Try `return n * 3` in the port to see a mismatch. Correct the port and rerun the four commands **without recording again**.
Read `report/REPORT.md` for replay counts and switch state. If a check fails, inspect
its details before proceeding.

These steps leave callers on the original. See [switching and rollback](/docs/concepts/switch)
to try the Python version, or [set up your agent](/docs/introduction/agents) for the next unit.
