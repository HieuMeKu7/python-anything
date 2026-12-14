---
title: Choose the next unit
description: Choose the next TS or JS unit from analyze, record it and switch only after Python replay and gate pass.
---

# Choose the next unit

```sh
python-anything analyze . --json
python-anything go .
```

Without a workload, `go` uses the order of `start_here` and skips active units.
It prepares `python/<unit>-py/`, records the original and writes `TASK.md`.
Use `--function src/text.ts` to select a specific unit ID in that list.

At `waiting_for_port`, implement the typed stubs in the package's `port.py`.
**Rerunning `go` can change the original:** it reuses the verified recording, checks
the Python implementation and switches callers on success. A mismatch leaves
the unit off. Investigate stale evidence rather than silently replacing it.

No profiler or benchmark runs. `report python/text-py` writes replay counts and switch
state to `python/text-py/report/REPORT.md` and `card.svg`. To undo the switch, run
`python-anything disable python/text-py`. Use the [manual loop](/docs/concepts/the-loop)
when you want to approve the switch separately.

## Legacy native mode with a workload

You don't have to port the whole app. Point `go` at a command that is too slow, and it ports the one function that takes the time:

```sh
python-anything go --agent claude -- python3 app.py
```

| Step | What `go` does |
| --- | --- |
| Profile | Runs the command under the language's profiler ([Profile and analyze](/docs/concepts/analyze)) |
| Pick | The outermost exported function of a portable unit that takes arguments: the loop, not the small call inside it. Where `profile --timing` advises a batch, it bridges with `--batch` ([Batches and hot paths](/docs/concepts/batches)). `--function` picks another |
| Bridge | That function alone, into `rust/<function>-rs`; the unit's other functions stay in the original |
| Record | Generated cases plus the real calls the command makes |
| Port | Writes `TASK.md` and hands `src/port.rs` to the agent: `claude`, `codex`, or any command that reads a prompt on stdin. Failing cases go back to it, up to `--rounds` turns. Without `--agent` it stops here; port it yourself and run the same command again |
| Check | Build, [diff](/docs/concepts/diff), [gate](/docs/concepts/gate) and [bench](/docs/concepts/bench) |
| Switch on | For TS/JS and Python, runs `enable` only when every case matches, gate passes and the port is not slower as its callers call it ([Switch on and off](/docs/concepts/switch)). For Go, Java and Ruby, it stops after every case matches and the gate passes, and names `python-anything shadow` to switch in the shadow module. A small function called once per item usually is slower: then `go` leaves it off and names the batch class to call from the loop, or the caller to port with it |

Then measure it for the pull request:

```sh
python-anything report rust/dedupe-rs     # rust/dedupe-rs/report/REPORT.md and card.svg
python-anything disable rust/dedupe-rs    # back to the original, byte for byte
```

`report` builds, runs `diff` and `bench`, and writes the recorded cases matched, the speedup with the call included, the fallback rate, whether the unit is on, and the machine with its core count.

Try it on [`tests/fixtures/go-fuzzy`](https://github.com/HieuMeKu7/python-anything/tree/main/tests/fixtures/go-fuzzy) (a Python dedupe, where `go` picks the outer `dedupe` over the inner `levenshtein`) or [`tests/fixtures/go-search-ts`](https://github.com/HieuMeKu7/python-anything/tree/main/tests/fixtures/go-search-ts) (a TypeScript leaf called in a loop, which `go` bridges with a batch).
