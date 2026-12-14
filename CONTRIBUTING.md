# Contributing to python-anything

Thanks for helping. Bug reports, fixes, new language support and write-ups of real ports are all
welcome, and you don't need to ask before opening a pull request for a bug fix.

## Before you start

- **A bug:** open an [issue](https://github.com/erkamyaman/rust-anything/issues/new/choose) with
  the command you ran, its output, your platform and the python-anything version
  (`python-anything --version`). A tiny repro project helps most.
- **A bigger change** (a new language, a new command, a change to what a unit or a recording is):
  open an issue first so we can agree on the shape before you write it. The reasons behind past
  choices are in [DECISIONS.md](./DECISIONS.md).
- **A security problem:** don't open a public issue; see [SECURITY.md](./SECURITY.md).

## Set up

You need Rust (stable, 1.97 or newer). The tests also run the language each part handles, and
skip a part whose runtime is missing, so install the ones you touch:

| For | Install |
| --- | --- |
| TypeScript/JavaScript | Node 24 (22.6+ works except for `profile`) |
| Python | Python 3.10+ |
| C | Python 3.10+ with `ctypes`; native: `cc` and `fork`; Python worker: C11 (`cc` and `fork` on Unix, x64 MinGW-w64 GCC and x64 Python on Windows), ruff, pytest and mypy |
| Go | Go 1.22+; for the Python worker, Python 3.10+, ruff, pytest and mypy |
| Ruby | Ruby 3.x; the Python worker also needs Python 3.10+, ruff, pytest and mypy |
| Java | JDK 17+; for the Python worker, Python 3.10+, ruff, pytest and mypy |
| Kotlin | `kotlinc` and a JDK 17+; for the Python worker, Python 3.10+, ruff, pytest and mypy. On Windows set `KOTLIN_HOME` or put the compiler's `bin` on `PATH` |
| PHP | 64-bit PHP 8+ CLI; FFI for native ports, or `proc_open`, Python 3.10+, ruff, pytest and mypy for the Python worker |
| C# | the .NET SDK; for the Python worker, SDK 10+ on Windows, Python 3.10+, ruff, pytest and mypy |
| PowerShell | PowerShell 7.4+ (`pwsh`); for the Python worker, Python 3.10+, ruff, pytest and mypy |
| Swift | Xcode or a Swift 5.9+ toolchain (`swiftc`); for the Python worker, 64-bit Unix or [Windows x64 with Swift 6.4.3](docs/python-anything/worker.md#swift-scores), Python 3.10+, ruff, pytest and mypy |
| wasm bridges | `rustup target add wasm32-unknown-unknown` and the matching `wasm-bindgen-cli` |

```sh
git clone https://github.com/erkamyaman/rust-anything
cd python-anything
git config core.hooksPath .githooks
cargo test
```

With [mise](https://mise.jdx.dev), `mise install` gets the same Rust, Node, Python, Go, Ruby and
Java versions CI uses, and installs the [hk](https://hk.jdx.dev) hooks in `hk.pkl` (the secrets
check above, plus `cargo fmt` and `cargo clippy` before each commit). Use it instead of the
`core.hooksPath` line.

`cargo run -- doctor` lists which of these runtimes you have, their versions, and the command
that installs or updates each one. To make a missing runtime fail its tests instead of skipping
them (CI does this), name it in `PYTHON_ANYTHING_REQUIRE`, e.g.
`PYTHON_ANYTHING_REQUIRE=node,python3,go,ruby,java cargo test`.

The hook runs `scripts/check-secrets.sh`, which refuses keys, tokens and personal home-folder
paths in what you commit. CI runs it on every file.

## A fast loop

A full `cargo test` builds and runs every language's suites: about 20 minutes on a 4-core
container. While you work, and when a port you are making needs a fix in python-anything:

- **Build in debug.** `cargo build`, then run `target/debug/python-anything` (or
  `cargo run -- <command>`). The generated glue, drivers and templates are compiled into the
  binary, so a debug build checks a fix against a real port as well as a release build does, and
  builds in a fraction of the time. A port's own crate is built with `--release` either way.
- **Test one area.** `scripts/test-area.sh <area>` runs the suites of one area (`ts`, `python`,
  `record`, `gate`, `app`, `docs`, ...; with no area it lists them), and `cargo test --lib
  <module>::` runs one module's unit tests. Run the whole `cargo test` once before the pull
  request.
- **Know which failures are the machine's.** These fail or skip for reasons outside your change:
  - Run as root (a container): the three tests that need a read-only file to refuse a write skip
    and say so.
  - `JAVA_TOOL_OPTIONS` or `_JAVA_OPTIONS` set (Claude Code's cloud containers set them):
    `java_cli_records_and_replays` and `java_cli_lifts_to_pure_rust` fail, because the JVM's
    "Picked up ..." line is recorded as the program's stderr. Unset both.
  - A POSIX locale (`LANG` unset or `C`): `java_cli_lifts_to_pure_rust` also fails, as the JVM
    reads `héllo` as 6 characters. Run with `LANG=C.UTF-8`.
  - A missing runtime: its tests skip, and say so in the log, unless `PYTHON_ANYTHING_REQUIRE`
    names it.
  - A loaded machine: the Java CLI tests can time out, and pass when run alone.

  When a failure looks unrelated, run the same test on the base commit (a separate worktree)
  before changing anything for it. `docs/STATUS.md` ("Where the tests run") says what CI covers.

## Make the change

- **Every fix comes with a test that fails without it.** Run the test against the old code once to
  be sure it does.
- **Where tests go:**
  - `tests/analyze.rs`: language detection, units, risks, dependencies, `--whole-app`, and the
    warnings for a folder whose source is missing or excluded by ignore rules.
  - `tests/loop.rs`: bridge, record, diff and shadow per language, with stand-ins instead of builds.
  - `tests/py_worker.rs`: Python ports (`py-worker`): bridge, record, diff, a planted bug, and
    `gate` passing a real port and failing ports that run, table or read the original.
  - `tests/windows_worker.rs`: TS/JS workers on Windows and POSIX, with real CLI
    replay and gate, bench, sync/async calls, handles, failure deadlines, cleanup
    and a sibling export kept in JS. Run `cargo test --locked --test windows_worker`.
  - `tests/py_shadow.rs`: Python worker shadow comparisons, guarded switching and rollback,
    and whole-app HTTP replay and shadowing.
  - `tests/py_worker_review.rs`: the review's findings on `py-worker` as planted bugs `diff`
    must refuse (bridge errors, class effects, identity, Set keys), values the wrapper refuses by
    name (holes, typed arrays), instance release and a changed `worker.py` failing `gate`.
  - `tests/native.rs`: bridges built for real, then loaded and replayed.
  - `tests/end_state.rs`: `bridge --end-state` kept in the manifest, and no end state without the
    flag.
  - `tests/state_through_calls.rs`: a function that reaches app state through another stays in the
    original, while the pure rest is bridged.
  - `tests/app.rs` and `tests/http.rs`: whole-app record, replay, front door and lift, for CLIs and
    servers.
  - `tests/app_python.rs`: Python CLI and HTTP entry points, fallback, wiring and standalone lift.
  - `tests/app_fresh.rs`: `app record --fresh`, where each case starts from a snapshot of a project
    folder.
  - `tests/app_stale.rs`: re-recording replaces the case set; a hand-written case is kept and
    named.
  - `tests/library.rs`: whole-library ports.
  - `tests/effects.rs`: side effects (mail sent, rows written) that make a replay fail even when
    the output matches.
  - `tests/mime.rs`: mail headers and parts decoded for recording, in windows-1252, Latin-1 and
    the common charsets, with an unknown label kept as its bytes.
  - `tests/fuzz.rs`: `fuzz` and `record --pin-clock`.
  - `tests/explore.rs`: `record`'s state exploration of TS and Python classes, a port that keeps
    the wrong state failing `diff`, and `explore`'s text, JSON and DOT output.
  - `tests/audit.rs`: the audit log (`rust/audit.jsonl`) that `enable`/`disable` append to, and
    what `log` and the MCP `log` tool read back from it.
  - `tests/sandbox.rs`: `record --sandbox` and `app record --sandbox` (no network, read-only
    source tree); skipped where bubblewrap or sandbox-exec cannot run.
  - `tests/profile.rs`: Node call counts by unit (including `tests/profile/usage.rs`), legacy
    `profile --timing` workloads and hints for a workload the command cannot run.
  - `tests/profile_hotpath.rs`: `profile --hotpath` builds an instrumented copy of a crate and
    replays its recorded cases through hotpath.
  - `tests/js_compat.rs`: `crates/js-compat/src/json.rs` is the generated `src/js.rs`
    (`UPDATE_JS_COMPAT=1` copies it).
  - `tests/switch.rs`: `enable` and `disable` on real source files.
  - `tests/package.rs`: native `package` layouts and an installed napi port.
  - `tests/package_wheel.rs`: local py-worker wheels, installed offline in a disposable venv.
  - `tests/doctor.rs`: `doctor --json` and its exit code.
  - `tests/report.rs`: what the plan says about units you cannot start with.
  - `tests/card.rs`: `report` (`card::report`) end to end on a built N-API crate.
  - `tests/port_map.rs`: the port map, upstream changes, unreadable manifests and `--write` in a
    folder with nothing to map, and in one whose only source is ignored.
  - `tests/workspace.rs`: marked Python workspaces, migration of legacy Rust history, and
    exported classes in `refresh`.
  - `tests/overloads.rs`: Java, C# and Kotlin overloads kept in the original while the rest is
    bridged.
  - `tests/error_resolution.rs`: C# and PHP exception class resolution (qualified, nested,
    fallback).
  - `tests/tools.rs`: the MCP tools and the CLI expose the same options, and `docs/tools.md`
    matches the tool list.
  - `tests/delivery.rs`: answers over the delivery budget come as a summary with `delivery` facts,
    and `result` reads the kept rest by pointer, `--match` and pages.
  - `tests/cli_help.rs`: `website/content/cli-help.json` (the site's CLI reference) matches every
    command's `--help`. `UPDATE_CLI_HELP=1 cargo test --test cli_help` rewrites it.
  - `tests/types_doc.rs`: every row of `docs/types.md` matches what the type mappings give. Update
    the table there when a mapping changes.
  - `tests/app_error_text.rs`: a case that fails only on the wording of its error says which exit
    code or status matched, and `app record --stderr status-only` / `--error-bodies status-only`
    saves the looser comparison.
  - `tests/error_classes_jvm_php_ruby_cs.rs`: a port whose errors behave like the original's passes
    `diff --messages` in Java, PHP, Ruby, C# and PowerShell, including checked exceptions and
    classes the ported file declares.
  - `tests/js_error_classes.rs`: a JS port's errors arrive as the original's — a thrown class
    constructor, an `AggregateError` prefix, and a returned built-in class.
  - `tests/plugin.rs`: the plugin ships the same skill and MCP server, at the crate version.
  - `tests/skill.rs`: every command the skill names exists in the CLI, and this guide names every
    file in `tests/`.
  - `tests/rules.rs`: `rules --add` appends to `rust/RULES.md` once per rule, a crate folder stands
    for its original's repository, and the agent prompt `go` writes carries the rules.
  - `tests/recording.rs`, `tests/record_cwd.rs` and `tests/record_timeout.rs`: `record` flags a
    stale recording, leaves the working directory alone, and stops a case that never returns.
  - `tests/float_files.rs`: float files compared within the tolerance.
  - `tests/c_worker.rs`: fixed-width C integers, checked signed and unsigned ranges,
    real zero versus worker failure, fresh evidence and strict Python verification.
  - `tests/c_pointers.rs` and `tests/c_structs.rs`: C buffers and out-pointers, and structs passed
    or returned by value.
  - `tests/go_internal_packages.rs`, `tests/go_mod_directives.rs`, `tests/go_module_paths.rs` and
    `tests/go_record_cgo.rs`: recording Go modules (internal packages, `go.mod` directives,
    versioned paths with spaces, cgo).
  - `tests/go_worker.rs`: Go to Python without cgo, complete int64 tuples, partial returns,
    sentinel identity, refusal of native recordings and strict selftest with held-out checks.
  - `tests/go_unsigned.rs`: Go `uint64`, `uint` and `uintptr` keep their range in the port.
  - `tests/java_package_declaration.rs` and `tests/java_replay.rs`: Java recording with comments in
    the package declaration, and replay that tells `null` from a rejected argument.
  - `tests/java_worker.rs`: Java to Python on Unix, UTF-16 code units including lone
    surrogates, intentional exceptions, overload exclusion and strict held-out verification.
  - `tests/kotlin_worker.rs`: Kotlin to Python on Unix, boxed nullable integers, signed
    overflow, separate JVM transport pins and strict selftest with held-out verification.
  - `tests/csharp_worker.rs`: nullable Int32 and defaults, checked exception class and
    text, separate assembly roles, native evidence rejection and strict Python selftest.
  - `tests/java_lone_surrogate.rs`: Java strings holding a lone UTF-16 surrogate, recorded and
    replayed as `{"$utf16": [...]}`.
  - `tests/ruby_recording.rs`: Ruby results that cannot be encoded.
  - `tests/ruby_worker.rs`: opt-in Ruby to Python replay and held-out checks, runtime pins,
    strict selftest with real Ruby, and the unchanged native default.
  - `tests/ruby_worker_transport.rs`: argument binding, worker transport and error classes
    without a native extension.
  - `tests/php_worker.rs`: opt-in PHP to Python, typed and ordered arrays, intentional
    exceptions, strict selftest and held-out checks with FFI disabled.
  - `tests/php_record_autoload.rs`: a PHP unit whose functions use the project's other classes is recorded with the same class map `diff` uses;
  - `tests/powershell_worker.rs`: opt-in PowerShell to Python, direct pipeline oracle,
    native recording refusal, strict selftest and nonempty held-out comparisons on Unix.
  - `tests/powershell.rs`: a PowerShell module bridged, recorded, diffed, gated and enabled;
    skipped without `pwsh` 7.4+.
  - `tests/python_worker.rs`: Python source to a separate Python implementation; exact values, typed failures, isolation and held-out replay.
  - `tests/swift_worker.rs`: opt-in Swift scores worker, explicit bindings,
    compiled defaults, exact integer and enum results, typed failures, native
    trap isolation, strict selftest and a seeded Python gate.
  - `tests/swift.rs`: a SwiftPM target bridged, recorded (an overflow trap and thrown errors
    included), diffed and gated, with two wrong ports that must fail `diff`; skipped without
    `swiftc`.
  - `tests/untyped_js_types.rs`: types for untyped JavaScript from JSDoc or a sibling declaration
    file.
  - `tests/android_device.rs`: on-device recording over adb; skipped without a device.
  - `tests/diff_before_build.rs`: `diff`, `bench` and `fuzz` on an unbuilt crate stop before starting
    node, python or go, with "no built library ... (run `python-anything build <crate>` first)".
  - `tests/diff_missing_folder.rs` and `tests/missing_crate.rs`: commands run on a crate folder
    that is missing (e.g. `diff` not suggesting `record` when the crate folder has no manifest,
    and every crate command on a non-existent or empty crate folder naming it and suggesting
    `bridge` first).
  - `tests/error_messages.rs`: recorded exception messages and the comparison verdict.
  - `tests/go_shadow.rs`: the Go shadow wrapper running a port once per call.
  - `tests/held_out.rs`: fresh gate inputs and ports that only match their recordings.
  - `tests/known_failures.rs`: `known-failures.txt` in `diff` and `gate`, the ratchet when a listed
    case starts passing, and `gate`'s progress.
  - `tests/json_output.rs`: the CLI's JSON schemas, metadata and errors.
  - `tests/clean.rs`: the shared venv cleaner, with per-child cache roots, dry runs, owner
    and active-use checks, redirects, and project files that must survive.
  - `tests/obligations.rs`: the obligation ledger built from the original's source, and
    `--write` in a folder with nothing to list, and in one whose only source is ignored.
  - `tests/obligations_blocking.rs`: open obligations, attestations and waivers that control lift,
    a folder with no source and no case that cannot be attested, waived or checked, and a
    decision that waits for the lock while the source changes.
  - `tests/obligations_core_closure.rs`: import resolution, aliases and package closure.
  - `tests/obligations_core_packages.rs`: unclassified packages and linked source files.
  - `tests/obligations_core_stack.rs`: deep source trees and their diagnostic messages.
  - `tests/obligations_evidence.rs`: which recorded cases exercise each obligation.
  - `tests/obligations_fail_closed.rs`: what the ledger can enumerate and the gaps it reports.
  - `tests/obligations_fallbacks.rs`: fallback journals, stored decisions and the lift check.
  - `tests/obligations_fallbacks_door.rs`: journals from a built front door.
  - `tests/obligations_python.rs`: Python commands, flags, routes and environment variables.
  - `tests/obligations_python_entries.rs`: entry points declared in Python manifests.
  - `tests/obligations_python_leaks.rs`: Python tracked objects that cross file boundaries.
  - `tests/obligations_reach.rs`: the files and directories the ledger reads.
  - `tests/obligations_source.rs`: `rust/obligations-source.toml`, for an original the repository
    keeps out of sight, and the commands and flags no detector can see.
  - `tests/obligations_surface.rs`: surface detection across modules and routing styles.
  - `tests/obligations_ts.rs`: TypeScript and JavaScript commands, flags, routes and environment
    variables.
  - `tests/obligations_ts_leaks.rs`: TypeScript and JavaScript tracked objects that cross file
    boundaries.
  - `tests/obligations_undocumented.rs`: unrecorded options and routes that block lift.
  - `tests/post_call_state.rs`: recorded argument mutation and stdout across languages.
  - `tests/printers_doc.rs`: the guide's list of captured stdout calls matched against the code.
  - `tests/pyo3_name.rs`: PyO3 crates whose name matches one of their exports.
  - `tests/recording_races.rs`: concurrent recording and the state left after a failed record.
  - `tests/risks_doc.rs`: risk titles and severities in the guide matched against the code.
  - `tests/ruby_unsigned.rs`: Ruby results above the signed 64-bit range.
  - `tests/security_regressions.rs`: regression checks for generated code and validation.
  - `tests/selftest.rs`: the planted wrong-port cases each check is expected to catch.
  - `tests/silent_skips.rs`: unreadable source surfaced by analyze and bridge.
  - `tests/spec.rs`: approval and replay of cases for new apps.
  - `tests/unobserved_effects.rs`: exports kept in the original when record cannot observe an
    effect.
  - Unit tests live next to the code.
- **Fixtures** are small apps under `tests/fixtures/`. The CLI and HTTP fixtures implement the same
  commands and routes in every language (`tcli upper|len|div|words|copy|now`, `/hello`, `/upper`,
  `/div/{a}/{b}`, `/now`), so keep a new one identical in behavior to the others.
- **Generated code** (the bridges, drivers and front doors python-anything writes) has to pass
  `clippy -D warnings` too, since `gate` runs it on users' crates.
- **Style:** match the code around you. Keep comments for what the code can't say on its own, and
  put the reasoning for a change in the pull request instead.

## Add a crate mapping

`analyze` names the Rust crate for each library the code imports from `src/crates.toml`. To add
one, append an entry under its language: `names` (exact package names) or `prefixes` (the start of
a name, for Java and C#), `crates`, `fit` (`good`, `partial` or `none`) and a `note` when the fit
needs explaining. The first matching entry wins, so put specific ones before broad prefixes. A
library missing from the table is reported as `unknown`; never guess a crate.

## Add a language

PHP and C# were added in two commits worth reading first:
[e8ac243](https://github.com/erkamyaman/rust-anything/commit/e8ac243) (PHP) and
[caea59a](https://github.com/erkamyaman/rust-anything/commit/caea59a) (C#). A new language starts
the same way:

1. A plugin in `src/lang/<name>.rs`: discovery, scan (imports and risks), resolve and exports,
   plus its libraries' crates as `[[<name>]]` entries in `src/crates.toml`.
2. Detection and dispatch in `src/lang/mod.rs`.
3. Whole-app support in `src/whole_app.rs`: entry points, servers, declared dependencies.
4. The CLI and HTTP fixtures, a library fixture, and tests in `tests/analyze.rs`, `tests/app.rs`
   and `tests/http.rs`.
5. `bridge` refuses the language's units until a bridge exists, with a clear message.

## Translate the README

Translations are welcome and community-maintained. Say which language you are taking in
[#425](https://github.com/erkamyaman/rust-anything/issues/425) so two people don't do the same one. A new one:

1. Lives in `docs/README_<CODE>.md` (for example `docs/README_PT.md`); the root `README.md` stays
   English and is never renamed or replaced.
2. Uses paths that work from `docs/`: `assets/logo.png`, `../LICENSE-MIT`, `../README.md`.
3. Starts with the same language line as the other translations, with its own language as plain
   text, followed by the note that it is community-maintained and may lag behind the English
   README (copy it from `docs/README_DE.md` and translate it).
4. Goes at the **end** of the language line, in `README.md` and in every translation. The line
   always starts English, Türkçe, Українська; the order of the languages already listed does not
   change.

## Ideas from other projects

`.github/upstreams.json` lists the projects whose ideas python-anything rebuilt, each with the commit
that was read. Every Monday the `upstream` workflow compares each one with its latest commit and,
when it has moved, opens or updates an issue "Upstream changed: <repo>": features, fixes and other
changes first (60 at most), then a count of the refactor, test, docs and chore commits (`sh
scripts/upstream.sh` prints the same without opening anything). Today it watches everystate and
REA. Bring over what applies, then
set `commit` to the one the issue names. Add an entry when a change rebuilds another project's idea.

## Open the pull request

Before you push:

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- Say what was wrong, how to reproduce it, and how the change fixes it.
- Link the issue (`Fixes #123`).
- Note anything you couldn't test (another OS, a runtime you don't have).
- Keep it to one change: two fixes are easier to review as two pull requests.

CI runs on Ubuntu, macOS and Windows. The Ubuntu `check` job requires Node, Cargo, C11 `cc`,
Python 3.13, ruff, pytest, mypy, Go, Ruby 3.4, PHP 8+, JDK 21, kotlinc 2.5.0,
.NET SDK 10.0.405 and Swift 6.4.3. Current TS/JS workers use standard input
and output on Windows and POSIX. Older TS/JS workers use `mkfifo` on POSIX;
refresh those ports to use the current transport on Windows.
The macOS job also requires `cc`, `pwsh`,
`swiftc`, PHP, .NET and Kotlin, and installs the wasm-bindgen CLI for the demo gate.
Windows requires `tests/windows_worker.rs` with Node 24, CPython, ruff, pytest
and strict mypy. It also runs `cargo test --lib app::tests::shell_words`, the
`analyze`, `diff_missing_folder` and `doctor` suites (the debug CLI on Windows'
1 MB main-thread stack) and the `native` bridge suite. The TS/JS result does
not certify other languages' worker adapters on Windows. The `powershell` job runs the native tests on Ubuntu and Windows.
Its Ubuntu lane also requires the Python worker tests with Python 3.13, ruff,
pytest and strict mypy. The Ubuntu check job requires the .NET SDK for both
native C# tests and the opt-in C# Python worker
(`docs/STATUS.md`, "Where the tests run", has the same split). For a first-time contributor, GitHub
waits for a maintainer to approve the CI run, so expect a short delay before the checks start.

Pull requests are merged with their commits kept, so your history stays yours. If a change needs
small adjustments, a maintainer may add a commit on top rather than ask for another round.

## License of your contribution

python-anything is licensed under [MIT](LICENSE-MIT). Unless you explicitly state otherwise, any
contribution you intentionally submit for inclusion in python-anything is licensed under MIT, without
any additional terms or conditions.

## Share a real port

Ports of real projects are the best evidence of what works and what breaks. If you used
python-anything on something real, an issue or a pull request adding it to
[docs/real-world.md](./docs/real-world.md) is very welcome. Include the project, the commands you
ran, the case counts, and anything that surprised you.

## Code of conduct

Everyone taking part is expected to follow the [code of conduct](./CODE_OF_CONDUCT.md).
