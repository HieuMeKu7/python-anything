# Choose a TS/JS unit by observed calls

Run a trusted workload against the original source. For example, if your project has a
workload script or a Node test file:

```sh
python-anything profile . -- node workload.mjs
python-anything profile . --json -- node --test test/text.test.mjs
```

Use the same Node flags the project needs to run its source. The command after `--` runs
once from the repository root with its normal permissions, **not in a sandbox**. Its output
goes to stderr. The profiler sets `PYTHON_ANYTHING_MODE=old` so the generated switches use
the original. It puts `NODE_V8_COVERAGE` in a temporary directory and removes it after the
run. It does not read or rewrite recorded cases. The workload itself can have side effects.

## Interpret the ranking

The first unit is the one with the most observed function entries. A file with one call
that spends a second in a loop ranks below a file called ten times in a millisecond.
These counts include internal helpers, callbacks and recursion, not just public APIs.
Module loads, class field initializers and branch or loop counters are not calls.

Use `analyze` to check readiness, dependencies and risks before choosing a unit. A
frequently called unit may still be blocked or have no bridgeable exports. Profiling
does not change `go`'s order, switch a port, verify correctness or measure a speedup.

The CLI's `--json` and the `profile` tool with `root` and `command` return
`python-anything/profile@2`:

- `units` lists called units in descending `calls` order, with ties by unit ID. Each
  lists its `analyze` status, number of bridgeable exports, and function counts by file,
  runtime name and UTF-16 start offset in the executed script. Anonymous names can be empty.
- `total_calls` sums those counts across Node processes that wrote coverage.
- `unobserved_units` means no calls were attributed **in this run**, not unused code.
  `unmapped_files` lists repository scripts outside the analyzed units, such as tests,
  excluding `node_modules`.

Only direct file URLs matching analyzed TS/JS files count. Run the source, not bundled
output: the profiler does not guess a mapping through source maps, generated helpers or
virtual modules. A harness file inside an analyzed unit counts too; prefer a separate
test file. A child that clears the coverage environment or outlives the workload may not
report calls. Do not combine this with another tool that controls V8 coverage.

A failed workload, missing or invalid coverage, or zero attributed calls is an error, not
a synthetic ranking. Other languages are not supported for call counts. For the older
native time report (`python-anything/profile@1`), use `profile . --timing -- node workload.mjs`
or set `timing: true` on the tool. CPU samples are never used as invocation counts.
