---
title: Bench
description: Measure the original and port with the bridge included. Check an optional slowdown limit for TS/JS ports in Python.
---

# Bench

## Python slowdown budgets

For a TS/JS unit ported to Python, run this after recording, implementing and replaying the port:

```sh
python-anything bench python/text-py --max-slowdown 5 --json
```

The example allows **up to five times the original time** for each function or class,
including the bridge. A class measurement covers a whole scenario (construction and calls).
A fast export cannot cancel a slow one. Choose the limit for your own workload. Each side
runs complete passes after warmup for at least `--min-ms` milliseconds (default 200).

- For a persistent policy, set [budgets in gate-settings.json](/docs/concepts/gate#budgets).
  The flag adds a ceiling for this run only. It cannot relax a configured limit.
- A budgeted run prints `rows`, `budget.passed` and `budget.exports` in JSON. Each export
  shows its limit, measured `slowdown` (Python / original) if valid and any problem.
  Exit 1 means a limit failed or a required timing was missing, invalid or did not
  match the recording. Exit 2 means the options, setup or measurement failed.
- Without a budget, JSON stays an array of timing rows. The historical key `rust_ns`
  means time through the port, even for Python. `speedup` is the inverse of slowdown.
- `--baseline` runs the original alone, skips budgets and cannot be used with
  `--max-slowdown`. A baseline never substitutes for a measured comparison.

## Native targets

```sh
python-anything bench <crate>
```

`bench` times the recorded cases on the original and on the built Rust module, bridge included, and returns the rows and a verdict with advice: ship, keep the slower functions in the source language, or port a bigger unit. When the port is slower, `bench` prints it as "N.Nx slower" (the speedup turned round), in each row and in the overall line, never as a number below 1; `--json` gives the raw ratio in `speedup`, below 1 when the port is slower. `--min-ms` sets the minimum measured time per function and side (default 200).

Follow the verdict. Do not ship a port that makes callers slower without saying so.

`bench` saves its rows in `.python-anything/last-bench.json`, stamped with the port version. A budget in the crate's `gate-settings.json` (`{"budgets": {"slugify": {"max_times_original": 1.5}}}`) then makes `gate` fail when the port is slower than allowed. See [Gate](/docs/concepts/gate#budgets).

## Why a port can be slower

A port called once per item pays the bridge once per item. What decides it:

- **Interpreted originals (Python, Ruby)**: the call into Rust costs about 100-300 ns and the Rust code is much faster than the interpreter, so even small functions win.
- **Compiled originals (Go, Java after the JIT)**: the original leaf function takes 4-90 ns; one cgo call alone costs about 80 ns, a JNI call with strings more. These languages gain only when one call does a lot of work: port a function together with its callers.
- **C**: there is no crossing; the Rust code is compared with the C code directly.

Measured per call on real code ([six languages](/docs/real-world/six-languages)):

| Language | Rust vs the original (`bench`, geometric mean) | Verdict |
| --- | --- | --- |
| Ruby | **4.4x faster** (3.6-7x per function) | ship |
| Python | **1.35x faster** (1.5-1.9x on most calls) | ship |
| C | 1.1x slower: ctype 1.1-1.4x faster, glibc's tuned `strtod`, `strspn`, `strcmp` 1.4-2.0x slower | optimize or keep the slower ones |
| Java | 5.6x slower | port bigger units |
| Go | about 25x slower | port bigger units |

All 29 functions of x18n's core that can move without an API change were ported: every gate passes and 7,925 recorded cases match exactly, and `bench` showed the ports are slower than the TS as called from JS, because the bridge costs more than the work ([report](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-core/README.md)). The Rust port of vercel/ms ran at 1.8x slower per call over its recorded cases ([case study](/docs/real-world/vercel-ms)).

## What wins: moving the loop

`profile --timing` finds the loop around a hot function, and `--batch` moves the whole loop into Rust, on all cores. See [Batches and hot paths](/docs/concepts/batches).

::: tip Measure on a quiet machine
Run `bench` on a quiet machine, run it twice, and name the hardware and core count next to every published number.
:::
