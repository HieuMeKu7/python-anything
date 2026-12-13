# A Python port of one TypeScript or JavaScript unit

Run `python-anything analyze . --json`. Choose a unit in `start_here` order, not by clock time.
`python-anything go .` prepares the next candidate, records the original, and writes
`python/<unit>-py/TASK.md`. A fresh port stops at `waiting_for_port`. A later run **can
modify the original** to switch it on after verification. For review without switching,
use the individual commands instead:

```sh
python-anything bridge . src/text.ts --kind py-worker
cd python/text-py
python-anything record .
python-anything brief .
# Implement text_py/port.py, preserving the signatures and class methods.
python-anything build .
python-anything diff .
python-anything gate .
python-anything report .
```

Use Node 22.6+ with TypeScript support, Python 3.10+ and POSIX FIFOs. Install ruff, pytest
and mypy in the selected Python environment (`PYTHON_ANYTHING_PYTHON`). Use the same
interpreter for local checks. Preserve `async def` and class state, including mutations.
`number` maps to `float`; use the bundled `_pyjs` for JS-specific values, including
`pyjs.UNDEFINED` (not `None`), typed errors, UTF-16 string offsets, dates, typed arrays
and the supported RegExp subset. A worker failure is not an intentional JS error.
Consult the actual typed stubs for the precise parameter and result types.

Do not edit generated files, recordings or gate policy to get a pass. Missing mypy or
a type error fails `types`. The `generated` check compares four protected files against
known templates for that protocol and pyjs version. For an unknown version, review the
migration, run `refresh`, then rebuild, diff and gate. Do not edit the digests by hand.
A clean diff covers only the recorded cases; inspect the held-out checks and failures.
The Python report shows replay counts, accepted differences, fallback and switch state,
not native timing. Use `shadow` to compare calls before rollout. Only when ready, use
`enable` to switch or `disable` to remove the switch. Check `map`, `log` and `rules`
from the project root. A marked Python workspace keeps its history under `python/`
and reads older files from `rust/` while migrating.
