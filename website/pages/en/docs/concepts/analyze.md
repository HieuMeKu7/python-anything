---
title: Profile and analyze
description: Choose TS/JS units by readiness or by observed calls in a real Node workload.
---

# Profile and analyze

Run `python-anything analyze . --json` and review `start_here` in order. The default
[Python loop](/docs/concepts/go) uses this order. To see which units a trusted workload
actually uses, run:

```sh
python-anything profile . --json -- node workload.mjs
```

`profile` runs a real workload in the repository, outside a sandbox, with
`PYTHON_ANYTHING_MODE=old`. It ranks analyzed TS/JS units by observed Node function calls
(including internal calls), not by time. Python, Go, Java, Ruby, C, Kotlin, PHP, C#,
PowerShell and Swift have no call-count mode. The report does not change `go` or record cases.

Run the original sources directly. The JSON lists calls by unit and function, units with
no observed calls and repository scripts outside the analysis. It does not map bundles back
to source. A failed workload, missing or invalid V8 coverage, or no attributed calls stops
the command. No observed calls does not mean the unit is unused.

## Native timing

When the goal is speed, measure before choosing anything:

```sh
python-anything profile <repo> --timing -- node bench.mjs      # or: python3 bench.py, ruby bench.rb,
                                                    #     java -cp out Main, go test -run X -bench . ./pkg
```

`profile --timing` runs a real workload under the language's profiler (node, cProfile, `go test` pprof, JFR, a Ruby tracer) and lists hot functions by inclusive time, their callers, and which loops to batch. It runs TS/JS, Python, Go, Java and Ruby workloads; Go profiles only through `go test`. For the others it stops and names the profiler to use instead: Instruments' Time Profiler on macOS or `perf record -g` on Linux for C, JFR (`jfr print --stack-depth 256`) for Kotlin, SPX or Xdebug's profiler for PHP, `dotnet-trace` for C#, `Measure-Command` for PowerShell (time one `pwsh` start first: when a tool starts a shell per command, start-up is the slow part), and Instruments' Time Profiler (or `perf record -g` on Linux) for Swift.

- A small function called once per item is **not** worth porting alone: one call into Rust costs more than its work, and JITs (V8, the JVM, Go) run it in nanoseconds. Port it together with its callers, or [batch it](/docs/concepts/batches). The advice line says which, with the exact command.
- Code that is already compiled (numba `@njit`, Cython, `@jax.jit`) runs as machine code: a Rust port gains little speed. `profile --timing` lists it under "Already compiled".

## Analyze: plan the port

```sh
python-anything analyze <repo> -o plan.md        # for people
python-anything analyze <repo> --json            # for agents: schema python-anything/analyze@1
python-anything analyze <repo> --whole-app       # plus entry points, shape, dependencies, decisions
```

`analyze` lists units, the port order, risks with `file:line`, the bridge per unit, how well each dependency maps to a crate, and `start_here`: the best first ports. `--whole-app` adds the app's shape (CLI, server or library) and entry points, every dependency (imported or declared) with its crate, pieces (units that import each other move together) and numbered decisions with a recommended answer. See [Port a whole app](/docs/whole-apps/overview).

A function whose only side effect is logging is still ported, and its unit's notes (`notes` in `--json`, also in the MCP `analyze` result and in `bridge`'s notes) warn about it by name. A Python function that logs through `logging` (`logging.info(...)` and the other level calls, or a logger from `logging.getLogger(...)`, including a module-level `logger = logging.getLogger(__name__)`) gets: "`parse_config` logs through `logging`: the port's log lines won't reach Python's logging handlers unless you forward them." A Python `warnings.warn(...)` gets a stronger note, since a project running with `-W error` (or a warnings filter set to `"error"`) turns the warning into an exception. A TS/JS `process.emitWarning(...)` gets the same kind of note: `process.on('warning')` listeners never see the port's call, and under `--throw-deprecation` a `DeprecationWarning` is thrown as an uncaught exception. Anything else such a function does that the recording cannot see (printing to standard error, `console.warn`, reading the environment, global state) still keeps it in the original, as before.

<!-- include: docs/how-it-works.md#what-analyze-looks-at -->

## Crates for dependencies

`analyze` names the Rust crate for each library the code imports, with a fit of `good`, `partial` or `none`. A library missing from its table is reported as `unknown`; the table never guesses a crate. To add one, see [Contributing](/docs/project/contributing#add-a-crate-mapping).
