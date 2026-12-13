> **python-anything** is a fork of [rust-anything](https://github.com/erkamyaman/rust-anything)
> by Erkam Yaman (MIT). It keeps the same loop (record the original, port one unit, diff, gate,
> switch over) but writes each port in pure Python. Work in progress: see
> [HANDOFF.md](HANDOFF.md) for what works today and [docs/python-anything/PLAN.md](docs/python-anything/PLAN.md) for the plan.
> Everything below is the upstream README with the names changed; its feature list still describes
> Rust ports until the docs are rewritten (M6).

<p align="center">
  <a href="https://rustanything.ai/">
    <img src="docs/assets/logo.png" width="140" height="140" alt="The Python Anything crab">
  </a>
</p>

<h1 align="center">Python Anything</h1>

<p align="center"><b>Check a Rust port against the program it replaces.</b></p>

<p align="center">
<a href="https://crates.io/crates/python-anything"><img src="https://img.shields.io/crates/v/python-anything?style=flat&colorA=111111&colorB=b34a1a&label=crates.io" alt="crates.io version"></a>
<a href="https://www.npmjs.com/package/python-anything"><img src="https://img.shields.io/npm/v/python-anything?style=flat&colorA=111111&colorB=b34a1a&label=npm" alt="npm version"></a>
<a href="https://github.com/erkamyaman/rust-anything/stargazers"><img src="https://img.shields.io/github/stars/erkamyaman/rust-anything?style=flat&colorA=111111&colorB=b34a1a&label=stars" alt="GitHub stars"></a>
<a href="https://discord.gg/FXhUEA8eBR"><img src="https://img.shields.io/badge/discord-join-111111?style=flat&colorA=111111&colorB=b34a1a" alt="Discord"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-MIT-111111?style=flat&colorA=111111&colorB=b34a1a" alt="MIT license"></a>
<a href="https://rustanything.ai/"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Frustanything.ai%2Fbadge-downloads.json&style=flat" alt="Total downloads, crates.io and npm"></a>
</p>

Your coding agent writes Rust. Python Anything records how the original behaves, replays the same inputs against the port and shows you where the two differ. It runs locally, with no account or telemetry.

**What a pass means.** `diff` compares the port with the recording under the selected rules. A passing `gate` means the port cleared the configured checks for behavior, build quality and tests. Where supported, `gate` also tries new inputs. Check the report for [accepted differences, known failures and skipped inputs](docs/how-it-works.md#what-loosens-a-verdict). Untested inputs can still behave differently.

## Install

With Cargo installed, run these commands one at a time in a project you trust.

```sh
cargo install python-anything
python-anything doctor
python-anything analyze .
```

`doctor` checks your tools. If it reports only missing agent setup, you can still run `analyze` and try the example below. `analyze` ranks what to port and flags risks without using a model or changing your code.

[npm, Homebrew, Scoop, Debian and Nix](docs/install.md) · [Connect your coding agent](docs/install.md#agents) · [Documentation](https://rustanything.ai/) · [Agent reference](https://rustanything.ai/llms.txt)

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

[Why](#why) · [Results](#results) · [How it works](#how-it-works) · [Migration checklist](#migration-checklist) · [How Shopify did it](#how-shopify-did-it) · [Languages](#languages) · [Commands](#commands) · [Security and privacy](#security-and-privacy) · [Consulting](#consulting) · [Sponsors](#sponsors) · [License](#license) · [Community](#community)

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

A Rust front door can send a request back to the original program. That request can still match the recording. **Rust only** counts runs completed without that fallback.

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

For a CLI or server, `app record` captures real interactions. Include the side effects you care about, such as [webhooks, mail or database changes](docs/whole-apps.md#side-effects-email-webhooks-and-databases). `app front-door` lets Rust handle some requests and forward the rest. Use `app replay` to track both matches and fallbacks as you migrate each route.

Run `python-anything obligations . --check` to find gaps and review any proposed waivers. Once replay passes with zero fallbacks and each unit passes its gate, `app lift` can produce a standalone Rust app. [Whole-app guide](docs/whole-apps.md) · [Rollout and rollback](docs/rollout.md) · [Limits of verification](docs/how-it-works.md#what-it-cant-catch)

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
| `python-anything profile <repo> -- <workload>` | What is hot under a real workload, and what to port or batch |
| `python-anything bridge <repo> <unit>` | Rust crate with bindings for one unit, stubs in `src/port.rs` |
| `python-anything record <crate>` | Record what the original returns, throws and prints (`--inputs`, `--from-tests`, `--pin-clock`) |
| `python-anything explore <crate>` | Every state a class reaches, each by its shortest call sequence (`--dot` draws the graph) |
| `python-anything diff <crate>` | Compare the port with the recording and show differences |
| `python-anything bench <crate>` | Time the original and Rust on the recorded cases, bridge included; names the load average and Node version and warns when either is off |
| `python-anything fuzz <crate>` | Fresh inputs through both sides: what the recording did not cover |
| `python-anything gate <crate>` | Check the recording, behavior, build, tests and review decisions |
| `python-anything selftest` | Plant wrong ports in a scratch folder and check that `diff` and `gate` refuse each |
| `python-anything enable` / `disable <crate>` | Switch callers to Rust, or back |
| `python-anything report <crate>` | `REPORT.md` and a card for a pull request |
| `python-anything app record` / `front-door` / `wire` / `replay` / `lift` / `drift` | Port a whole CLI or server |
| `python-anything obligations <repo>` | What the original offers, and with `--check` what still blocks `app lift` |
| `python-anything result <id>` | Read part of a result too large to give whole (`--detail summary` or `auto` keeps it), by JSON pointer, `--match` and pages |
| `python-anything rules <repo> --add "<rule>"` | Behavior you corrected, kept by every later port |
| `python-anything map <repo>` | Every unit, its crate, cases and last diff |
| `python-anything cases <crate>` | Per function: cases, share that threw, top errors; `--stats` adds value kinds per argument and result; `--minimize` lists cases that add nothing new |
| `python-anything log <repo>` | Every switch on or off, wire, lift and gate result, from `rust/audit.jsonl` |
| `python-anything setup` / `doctor` / `mcp` | Install for agents, check runtimes, MCP server |

</details>

## Security and privacy

Recording runs the original's real code. Work on a copy, and point a server at a test database.
`record --sandbox` and `app record --sandbox` run it with no network, the repository read-only
and a CPU limit (sandbox-exec on macOS, bubblewrap on Linux; `doctor` checks for it). There is no
memory limit on macOS, and the Linux path has not been run yet (see [STATUS](docs/STATUS.md)).

python-anything runs on your machine. The CLI, its local MCP server and the bundled skill send none of your code, recordings or results anywhere, collect no telemetry, and need no account. What reaches the network is what you or your agent run: Cargo, the package managers your original needs, and the RustSec database when `gate` runs `cargo deny` or `cargo audit`. Details: [Privacy](docs/privacy.md).

## Consulting

Moving a codebase to Rust? I offer consulting for Rust migrations: [hello@rustanything.ai](mailto:hello@rustanything.ai)

## Sponsors

<p align="center">
  Made in Türkiye 🇹🇷 by <a href="https://github.com/erkamyaman">erKam Yaman</a><br>
  X: <a href="https://x.com/PythonAnything">@PythonAnything</a> · <a href="https://x.com/erkamyaman_ng">@erkamyaman_ng</a><br>
  Python Anything is free and open source. If it helps your work, sponsoring keeps it going.
</p>

<p align="center"><sub>Your safety comes first: sponsors get a logo and a link here, and a shout-out on social media. No paid recommendations and no setup guides for third-party AI API resellers, so nothing here steers your code, keys or data somewhere you didn't choose.</sub></p>

<p align="center"><sub><b>There is no Python Anything coin or token.</b> Anyone offering or selling one is not affiliated with this project or with me, so don't trust anything shady or dodgy that uses these names.</sub></p>

<p align="center">
  <a href="https://coderabbit.link/er-kam">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/sponsors/company-dark.svg">
      <img src="docs/assets/sponsors/company-light.svg" width="800" alt="Company sponsor: CodeRabbit">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://contextmode.ai">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/sponsors/partner-dark.svg">
      <img src="docs/assets/sponsors/partner-light.svg" width="800" alt="Partner: Context Mode">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://www.atakdomain.com/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/sponsors/domain-dark.svg">
      <img src="docs/assets/sponsors/domain-light.svg" width="800" alt="Domain sponsor: Atak Domain">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://github.com/sponsors/erkamyaman">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/sponsors/sponsors-dark.svg">
      <img src="docs/assets/sponsors/sponsors-light.svg" width="800" alt="Sponsors: Santosh Yadav, Hakan Soytürk, Ali Yilmaz, Ashley Hunter, Fatih Uzuntaş, bugrcvi, starwish.ing, omerrgoren">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://github.com/sponsors/erkamyaman"><img src="https://img.shields.io/badge/Become_a_sponsor-%E2%9D%A4-db61a2?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Become a sponsor"></a>
  <a href="https://buymeacoffee.com/erkamyaman"><img src="https://img.shields.io/badge/Buy_me_a_coffee-%E2%98%95-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy me a coffee"></a>
</p>

<p align="center">Sponsoring as a company, or anything else? <a href="mailto:hello@rustanything.ai">hello@rustanything.ai</a></p>

## License

Licensed under [MIT](./LICENSE-MIT). © [Erkam Yaman](https://github.com/erkamyaman). Ports and generated code in your repository are yours.

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in python-anything is licensed under MIT, without any additional terms or conditions.

## Community

Questions and ideas on [Discord](https://discord.gg/FXhUEA8eBR). Bugs and requests in [issues](https://github.com/erkamyaman/rust-anything/issues).

Every contributor gets a badge and share cards in their own language: [find yours](https://github.com/erkamyaman/rust-anything/discussions/1508).

<p align="center">
<a href="https://trendshift.io/repositories/363468" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/trendshift/repositories/363468/daily?language=Rust" alt="Daily Rust ranking on Trendshift" width="250" height="55"/></a>
<a href="https://trendshift.io/repositories/363468" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/trendshift/repositories/363468/weekly?language=Rust" alt="Weekly Rust ranking on Trendshift" width="250" height="55"/></a>
</p>
