> **python-anything** is a fork of [rust-anything](https://github.com/erkamyaman/rust-anything)
> by Erkam Yaman (MIT). It keeps the same loop (record the original, port one unit, diff, gate)
> but writes pure Python for TS/JS and, on request, supported Python, C, Go, Ruby, Java, Kotlin, PHP, C#, PowerShell and Swift functions.
> Work in progress: see
> [HANDOFF.md](HANDOFF.md) for what works today and
> [docs/python-anything/PLAN.md](docs/python-anything/PLAN.md) for the plan.

<h1 align="center">Python Anything</h1>

<p align="center"><b>Check a Python port against the original TS/JS, Python, C, Go, Ruby, Java, Kotlin, PHP, C#, PowerShell or Swift.</b></p>

Your coding agent writes Python. Python Anything records how the original behaves, replays the same
inputs against the port and shows you where the two differ. It runs locally, with no account or
telemetry.

**What a pass means.** `diff` compares the port with the recording under the selected rules. A
passing `gate` means the port cleared the configured checks for behavior, Python quality (ruff,
pytest and strict mypy) and for not repeating the original or its recording. Values the bridge cannot carry yet
are refused by name instead of passed on changed. Untested inputs can still behave differently.

## Python quickstart for TS/JS

Use Rust to build the CLI, Node 22.6+ and Python 3.10+. The TS/JS worker runs on Windows,
Linux and macOS. For older ports that use `mkfifo`, see the [worker guide](docs/python-anything/worker.md).
`gate` also uses ruff, pytest and mypy. Nothing is published to crates.io, npm or PyPI; build it
from this repository:

```sh
cargo install --git https://github.com/HieuMeKu7/python-anything
python-anything doctor
python-anything bridge . src/text.ts        # writes python/text-py/
python-anything record python/text-py       # runs the original on generated inputs
# fill in python/text-py/text_py/port.py
python-anything build python/text-py && python-anything diff python/text-py
python-anything gate python/text-py
```

`bridge` writes into `python/` only when the folder is new or already holds its ports; a
repository with its own `python/` folder needs `--out`. The marked `python/` workspace also
holds the audit log, project rules, map and obligations. Until a file exists there, the CLI
reads its previous copy in `rust/`. The first append preserves that history and leaves the
old file alone. A custom `--out` does not claim the repository’s `python/` folder.

For a trusted port, `python-anything package python/text-py` runs gate again and writes
`python/text-py/package/text_py-0.1.0-py3-none-any.whl` with the import package and its
pinned `_pyjs`. [Install the wheel locally](docs/packaging.md#pure-python-py-worker)
without the worker, Node or the original project. Nothing is published.

To choose a TS/JS unit by use, run `python-anything profile . --json -- node workload.mjs`
with a trusted workload. It ranks analyzed units by observed function calls in the original,
not CPU time. [How counts work](docs/python-anything/profile.md) explains what is included.

## Check a replacement for a Python function

`python-anything bridge . arithmetic.py --kind py-worker` verifies an independent
Python implementation of supported annotated functions. Record the original
before editing the port. Distinguish bool, int and float results, signed zero,
and the exact class and arguments of built-in exceptions. The default remains
PyO3; the Python worker does not switch callers. See the
[example and limits](docs/python-anything/worker.md#python-source-verify-an-independent-replacement).

## Check a supported unit on Windows

Use the native Windows toolchain for the source language and the Python gate
tools above. The examples below verify the same limited signatures on Windows
as on Unix. They do not switch callers or change the native Rust defaults.
See the [worker guide](docs/python-anything/worker.md) for runtime requirements.

## Check a Ruby module function

Use Ruby 3+, Python 3.10+ and the same Python gate tools. Request
`python-anything bridge . lib/arithmetic.rb --kind py-worker` explicitly. Without
`--kind`, Ruby still builds a native magnus bridge. The Python path uses standard
input and output, not Node or `mkfifo`. Try `python-anything selftest --lang ruby`.
This first slice verifies supported functions; it does not switch callers. See the
[Ruby example and limits](docs/python-anything/worker.md#ruby-module-functions).

## Check a typed PHP function

For a typed top-level function, use
`python-anything bridge . src/totals.php --kind py-worker`. This verifies the
Python port without switching callers. You need 64-bit PHP 8+ CLI with
`proc_open`, Python 3.10+ and the Python gate tools. Windows also needs local
loopback streams. PHP FFI is only needed
for the native default. Try `python-anything selftest --lang php --strict`
or follow the [PHP example](docs/python-anything/worker.md#typed-php-functions).

## Check a PowerShell success pipeline

With PowerShell 7.4+ and the Python gate tools, use
`python-anything bridge . lib/Labels.ps1 --kind py-worker` for supported
functions with typed scalar inputs. Make a **fresh** recording: a native
recording cannot distinguish no output from one null. This path verifies
without switching callers. Try `python-anything selftest --lang powershell --strict`
or follow the [PowerShell example](docs/python-anything/worker.md#powershell-success-streams).

## Check Go results and error identity

Request `--kind py-worker` for pure exported Go functions taking
and returning `int64` values, with an optional trailing error. Make a fresh
recording: the worker checks result slots even when the error is non-nil.
Try `python-anything selftest --lang go --strict` or follow the
[Go example](docs/python-anything/worker.md#go-result-tuples).
The default bridge remains native cgo.

## Check Java text methods

Use `--kind py-worker` for pure public static Java methods that
take one non-null `String` and return `int`. Java counts UTF-16 code units:
😀 has length two. Try `python-anything selftest --lang java --strict`
or follow the [Java example](docs/python-anything/worker.md#java-text-methods).
Omit `--kind` to keep the native JNI bridge.

## Check a Kotlin nullable integer

For one pure `@JvmStatic` method on a Kotlin object, check
`(Int?) -> Int?` with `--kind py-worker`. An explicit null is not zero, and
addition wraps at 32 bits. Try `python-anything selftest --lang kotlin --strict`
or follow the [Kotlin example](docs/python-anything/worker.md#kotlin-nullable-integers).
The default bridge remains JNI.

## Check a C# method that raises on overflow

With the .NET SDK, use `--kind py-worker` for pure public static
methods taking and returning `int` or `int?`. Preserve a zero argument even when
the default is one. For `checked` addition, raise `OverflowError` rather than
wrapping an out-of-range result. Try `python-anything selftest --lang csharp --strict`
or follow the [C# example](docs/python-anything/worker.md#checked-integer-addition).
Omitting `--kind` keeps the native P/Invoke bridge.

## Check a fixed-width C function

For pure C functions with `int32_t` or `uint32_t` parameters and results,
request `--kind py-worker` (on Windows, use x64 MinGW-w64 GCC).
Try `python-anything selftest --lang c --strict`
or follow the [C example](docs/python-anything/worker.md#fixed-width-c-integers).
The port must wrap unsigned arithmetic explicitly. An out-of-range return
is a failure, not a converted value. The native C ABI remains the default.

## Check a Swift function that throws

For the [Swift scores example](docs/python-anything/worker.md#swift-scores),
use `--kind py-worker` on 64-bit Unix or Windows. The verifier distinguishes `nil` from
zero and checks the integer inside `ScoreError.tooHigh`, even with
`--no-messages`. A trap or a missing reply is a failure. Try
`python-anything selftest --lang swift --strict`. Omit `--kind` for native FFI.

## Choose how to roll out a TS/JS Python port

Run `python-anything analyze . --json` and read `start_here`. For a guided port, run
`python-anything go .` without a workload. It creates a package, records the original
and stops at `waiting_for_port`. Read its `TASK.md` and inspect the original and Python
signatures with `python-anything brief python/text-py`. Implement the typed functions,
then run the same command **only if ready to switch callers**. A mismatch leaves the
original active. A successful match must also pass the gate, including strict mypy,
before the automatic switch. Use the individual commands above to review without switching.

`python-anything report python/text-py` writes a replay report and SVG card, not a
benchmark. `python-anything disable python/text-py` removes the switch. For the file
layout, supported values, `shadow`, `map`, `rules` and `log`, see the
[Python worker guide](docs/python-anything/worker.md) or run `python-anything explain worker`.

## Legacy Rust targets

**Everything below is the upstream README with the names changed.** It describes the Rust targets,
which the fork keeps (`--kind napi` or `wasm` for TS/JS, and every other source language).

## Install

With Cargo installed, run these commands one at a time in a project you trust.

```sh
cargo install --git https://github.com/HieuMeKu7/python-anything
python-anything doctor
python-anything analyze .
```

`doctor` checks your tools. If it reports only missing agent setup, you can still run `analyze` and try the example below. `analyze` ranks what to port and flags risks without using a model or changing your code.

[Connect your coding agent](docs/install.md#agents) · [Porting guide](skills/python-anything/SKILL.md)

## Try it

A TypeScript function checks whether a string contains `@`. The first Rust port uses `starts_with`. It compiles and correctly rejects `"plain"`, but misses `"a@b"`.

```text
comparison: exact
1/2 cases match
- hasAt("a@b"): expected {"ok":true}, got {"ok":false}
  at return $ (value): expected true, got false
  from inputs (inputs.jsonl:1)
```

Change one line and replay the **same recording**.

```diff
-    Ok(text.starts_with('@'))
+    Ok(text.contains('@'))
```

```text
2/2 cases match
pass  held-out    50 fresh and 50 perturbed inputs match the original
Gate passed.
```

[Run the example from scratch](docs/examples/first-port.md) without an agent. The excerpts above show the two recorded calls and the 100 additional comparisons from one gate run.

For your own project, `python-anything setup` connects your agent. If you benchmark with `node bench.mjs`, for example, `python-anything go -- node bench.mjs` profiles that workload and prepares a porting task. Add `--agent codex` before `--` to [run the full workflow](docs/how-it-works.md#the-loop), which can switch callers to Rust on supported projects.

[Why](#why) · [Results](#results) · [How it works](#how-it-works) · [Migration checklist](#migration-checklist) · [How Shopify did it](#how-shopify-did-it) · [Languages](#languages) · [Commands](#commands) · [Security and privacy](#security-and-privacy) · [License](#license)

> [!IMPORTANT]
> **No crypto token.** This project has no coin or token, and never will. Any token using its name or mine (for example on pump.fun) is not mine: I did not create it, I don't endorse it, and I take no money from it. Don't buy it.

## Why

The two calls above exercised every line of the TypeScript function. Replace `"a@b"` with `"@ab"` and the wrong port passes both cases with the same line coverage. The hard part of a migration is deciding **which behavior must stay the same** and choosing inputs that will catch a change.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-dark.svg">
    <img src="docs/assets/how-it-works-light.svg" width="880" alt="Analyze the project, record the original, port a unit and check the result">
  </picture>
</p>

## Results

A Rust or Python front door can send a request back to the original program. That request can still match the recording. **Rust only** counts runs completed without that fallback.

| Project | Recorded matches | Rust only | Fallback to original |
| --- | ---: | ---: | ---: |
| [Prettier](docs/real-world.md#prettier) | 17,224 / 17,224 | 15,861 (92.1%) | 1,363 (7.9%) |
| [ESLint](docs/real-world.md#eslint) | 10,585 / 10,585 | 10,204 (96.4%) | 381 (3.6%) |
| [json-server](docs/real-world.md#json-server) | 514 / 514 | 514 (100%) | 0 (0%) |

Prettier produced byte-identical output. ESLint matched stdout, stderr and exit codes. The final json-server binary served all 514 recorded HTTP requests without Node.

**Speed depends on the workload.** The Prettier CLI took 0.20 s versus 3.63 s on 59 repository files (**18×**). Most of that gain came from avoiding Node startup. In a separate warmed-up benchmark over 2,360 files, the median speedup per file was about **7×**. With 50 connections, json-server served 115,000 versus 19,700 `GET /posts` requests per second in one run.

| Library | Matched / recorded | What the runs showed |
| --- | ---: | --- |
| [ffmpeg libavutil](docs/real-world.md#ffmpeg) | 225,980 / 226,447 | The remaining 467 calls had undefined C behavior. The driver skipped them and included them in its pass count. |
| [Fuse.js](docs/real-world.md#fusejs) | 3,414 / 3,414 | Fuzzy search over 50,000 strings was **32×** faster on all cores and 5.3× on one. |
| [vercel/ms](docs/real-world.md#vercelms) | 975 / 975 | Parsing a batch of 100,000 strings was **18×** faster on all cores, 3.4× including the initial transfer. |
| [Maskito](docs/real-world.md#maskito) | 16,256 / 16,256 | Another 964 held-out inputs matched. A number mask was **7.6×** faster per call. A phone pattern (0.52×) and `parseDate` (0.72×) were slower than JavaScript. |

Use `bench` to measure the cost of crossing the language boundary. For small functions, batching calls can matter more than the speed of one call. [Full runs, commands and limitations](docs/real-world.md)

## How it works

For a single unit, `bridge` creates the Rust crate and its bindings. Run `record` against the original, implement `src/port.rs`, then run `build`, `diff` and `gate`. Use `bench` to check whether callers actually benefit. [See the commands in order](docs/how-it-works.md#the-loop).

### Migration checklist

1. **Record the original first.** Start with integration tests, golden files or sanitized examples of real requests. Use `record --from-tests` where supported. Include failures and [observable side effects](docs/how-it-works.md#what-a-call-is-compared-on).
2. **Move one slice at a time.** Pick a module and its endpoints that you can roll back independently. Keep both versions running. Where supported, `shadow` compares calls while the original still answers.
3. **Make the interface explicit.** Use language bindings, a C ABI or a shared request and response schema. Run the same contract tests against both implementations.
4. **Automate repeatable edits.** For recurring changes like renaming symbols, review a deterministic script once, test it on fixtures and replay its output in CI. [Project rules](docs/how-it-works.md#port-rules) guide agents. Tests enforce the behavior.
5. **Choose when to use AI.** Let a generator handle bindings. Ask an agent to draft unfamiliar code or suggest edge cases when that helps. You can write the port and run every check without a model.
6. **Review before rollout.** Have a person review generated code, unexplained differences and proposed exceptions. For a service, [test the rollback](docs/rollout.md#exercise-the-kill-switch-before-anything-moves), then use your proxy to send a small share of traffic to Rust and compare results.
7. **Set a retirement date.** Name the owner and agree on the evidence needed to delete the old path. Check real traffic, resolve remaining fallbacks and confirm the rollback plan before the cutover.

**Upgrading an existing port?** If the last gate stored only the number of `known-diffs.jsonl` entries, review those entries once. If you still accept them, rerun `gate` with the `--accept-known-diffs N` it prints. Replacing a reviewed exception now requires a new review even if the count stays the same.

### Whole apps

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/how-it-works-app-dark.svg">
    <img src="docs/assets/how-it-works-app-light.svg" width="880" alt="Record real requests, move units to Rust and check for remaining fallbacks before removing the original">
  </picture>
</p>

For a CLI or server, `app record` captures real interactions. Include the side effects you care about, such as [webhooks, mail or database changes](docs/whole-apps.md#side-effects-email-webhooks-and-databases). `app front-door` creates a Python 3.10+ entry point that forwards to the original until you wire a command or route. Use `--target rust` for a native door; libraries keep their Rust crate. Use `app replay` to track both matches and fallbacks as you migrate each route.

Run `python-anything obligations . --check` to find gaps and review any proposed waivers. Once replay passes with zero fallbacks and each unit passes its gate, `app lift` checks a standalone copy before replacing the mixed front door. [Python CLI and HTTP guide](docs/python-anything/whole-apps.md) · [Whole-app guide](docs/whole-apps.md) · [Rollout and rollback](docs/rollout.md) · [Limits of verification](docs/how-it-works.md#what-it-cant-catch)

## How Shopify did it

Shopify rewrote its Storefront Renderer from Ruby to Rust in about 90 days, in time for Black Friday, with agents writing the Rust and saved examples of the Ruby behavior (they call them specs) judging every change: [90 days to Black Friday](https://shopify.engineering/rust) (Logan Martel, December 2026). In the article's numbers:

- 20 specs passing on day one, more than 34,000 by the end;
- nearly 20,000 pull requests merged by Black Friday;
- half the CPU and half the median response time of Ruby, with median server response time down 48%;
- about 350 billion requests over the five days of Black Friday and Cyber Monday, without a single incident.

Shopify did not use Python Anything. It is the same approach, packaged for your app: recorded cases are the specs, `diff`, `gate` and `app replay` judge every change locally, `fuzz --keep`, `shadow` and `app shadow --keep` find the cases nobody wrote, and the front door moves one unit at a time with a kill switch. What their write-up teaches, and which command does each part: [porting guide](docs/porting-guide.md) and [rollout](docs/rollout.md).

## Languages

| Language | Status | Checked on |
| --- | --- | --- |
| TypeScript/JavaScript | Verified | ESLint, Prettier, json-server, Fuse.js, vercel/ms, Maskito |
| Python | Verified | CPython's `colorsys` (2,400/2,400 cases) |
| Go | Verified | Go's `path` (2,642/2,642) |
| Ruby | Verified | `shellwords` from Ruby 3.3 (1,617/1,617) |
| Java | Verified | JDK 21 behind a facade (4,492/4,492) |
| C | Verified | ffmpeg's libavutil, glibc |
| C# | Verified | Google.Protobuf (2,941/2,941) |
| PHP | Verified | PEAR `XML_Util` (1,838/1,838) |
| Kotlin | Tested | this repository's fixtures; Android on one TV, 279 of 291 cases matched, 12 not investigated |
| PowerShell | Tested | this repository's fixtures |
| Swift | Tested | this repository's fixtures |

**Verified** means ported end to end on real code someone else wrote; **Tested** means covered by this repository's tests on fixtures. Every run, with dates and how it was checked: [docs/STATUS.md](docs/STATUS.md).

## Commands

<details>
<summary>Show the command reference</summary>

| Command | What it does |
| --- | --- |
| `python-anything go -- <workload>` | Profile a workload and prepare a port. Add `--agent` to run an agent through verification and benchmarking. |
| `python-anything analyze <repo>` | Ranked migration plan: units, readiness, risks, dependencies |
| `python-anything profile <repo> -- node workload.mjs` | TS/JS units by observed calls. Add `--timing` before `--` for the legacy native timing report |
| `python-anything bridge <repo> <unit>` | Rust crate with bindings for one unit, stubs in `src/port.rs` |
| `python-anything record <crate>` | Record what the original returns, throws and prints (`--inputs`, `--from-tests`, `--pin-clock`) |
| `python-anything explore <crate>` | Every state a class reaches, each by its shortest call sequence (`--dot` draws the graph) |
| `python-anything diff <crate>` | Compare the port with the recording and show differences |
| `python-anything bench <crate>` | Time the original and Rust on the recorded cases, bridge included; names the load average and Node version and warns when either is off |
| `python-anything fuzz <crate>` | Fresh inputs through both sides: what the recording did not cover |
| `python-anything gate <crate>` | Check the recording, behavior, build, tests and review decisions |
| `python-anything package <crate>` | Gate a Python worker and build a local pure-Python wheel |
| `python-anything selftest` | Plant wrong ports in a scratch folder and check that `diff` and `gate` refuse each |
| `python-anything enable` / `disable <crate>` | Switch callers to Rust, or back |
| `python-anything report <crate>` | `REPORT.md` and a card for a pull request |
| `python-anything clean --dry-run` | Preview the tool's [shared virtual environment cache](docs/how-it-works.md#one-build-cache). Omit `--dry-run` to clear its entries, not project environments or Cargo targets. |
| `python-anything app record` / `front-door` / `wire` / `replay` / `lift` / `drift` | Port a whole CLI or server |
| `python-anything obligations <repo>` | What the original offers, and with `--check` what still blocks `app lift` |
| `python-anything result <id>` | Read part of a result too large to give whole (`--detail summary` or `auto` keeps it), by JSON pointer, `--match` and pages |
| `python-anything rules <repo> --add "<rule>"` | Behavior you corrected, kept by every later port |
| `python-anything map <repo>` | Every unit, its crate, cases and last diff |
| `python-anything cases <crate>` | Per function: cases, share that threw, top errors; `--stats` adds value kinds per argument and result; `--minimize` lists cases that add nothing new |
| `python-anything log <repo>` | Every switch on or off, wire, lift and gate result, from `python/audit.jsonl` or `rust/audit.jsonl` |
| `python-anything setup` / `doctor` / `mcp` | Install for agents, check runtimes, MCP server |

</details>

## Security and privacy

Recording runs the original's real code. Work on a copy, and point a server at a test database.
`record --sandbox` and `app record --sandbox` run it with no network, the repository read-only
and a CPU limit (sandbox-exec on macOS, bubblewrap on Linux; `doctor` checks for it). There is no
memory limit on macOS, and the Linux path has not been run yet (see [STATUS](docs/STATUS.md)).

python-anything runs on your machine. The CLI, its local MCP server and the bundled skill send none of your code, recordings or results anywhere, collect no telemetry, and need no account. What reaches the network is what you or your agent run: Cargo, the package managers your original needs, and the RustSec database when `gate` runs `cargo deny` or `cargo audit`. Details: [Privacy](docs/privacy.md).

## License

Licensed under [MIT](./LICENSE-MIT). © [Erkam Yaman](https://github.com/erkamyaman). Ports and generated code in your repository are yours.

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in python-anything is licensed under MIT, without any additional terms or conditions.
