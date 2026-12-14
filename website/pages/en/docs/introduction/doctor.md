---
title: Doctor
description: python-anything doctor checks the language runtimes, the agent setup and the MCP server, with the command that fixes each problem.
---

# Doctor

```sh
python-anything doctor
python-anything doctor --json
```

`doctor` checks the language runtimes, the agent setup and the MCP server, and prints the command that fixes each problem. It exits 1 when something required is missing, and its last line names the required checks that failed. `--json` gives the same verdict as `"ok"`, next to `"checks"`.

Run it when a step fails because a runtime, the agent setup or the MCP server is missing or out of date. The workflow skill tells agents to do the same.

Required: cargo 1.97+ with rustfmt and clippy, the C linker `cc` on macOS and Linux (cargo links every build with it), the MCP server, and the setup of each agent found on the machine. Without rustup (a Homebrew or distro Rust), the rustfmt, clippy and wasm fixes say what to install instead of a `rustup` command.

## What each language needs

`record`, `diff` and `bench` run the original in its own runtime: Node 22.6+ for TS (it runs `.ts` sources directly, adding `--experimental-strip-types` on 22.6 to 22.17), Python 3.10+ for Python and C (ctypes), Go 1.22+, Ruby 3+, JDK 17+ (`javac` and `java`), `kotlinc` for Kotlin, PHP 8+ with the FFI extension, the .NET SDK (`dotnet`) for C#, PowerShell 7.4+ (`pwsh`), and Swift 5.9+ (`swiftc`, from Xcode or a Swift toolchain). `profile --timing` passes `--cpu-prof` to a `node` command as arguments when that Node refuses it in `NODE_OPTIONS` (22.14 does); through a wrapper such as `npx` or `npm run` it needs a Node that allows it there (24 does). C also needs a C compiler. wasm bridges also need `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version <the crate's wasm-bindgen version> --locked`; `build` names the exact version.

## Optional checks

These never make `doctor` exit 1; a problem shows as `warn`, `missing` or `unknown` with a fix.

- `mcp on PATH`: whether `python-anything` is on PATH, and whether it is the binary that runs `doctor`. An MCP config that starts `python-anything mcp` by name, as the Claude Code plugin's does, cannot start the server without it. In a cloud environment, a setup script can run `cargo install python-anything`.
- `node for this project`: whether the first `node` on PATH, the one `record`, `diff`, `gate` and `bench` start, matches what the current folder or a folder above asks for in `engines.node` (`package.json`), `.nvmrc`, `.node-version` or `mise.toml`.
- `test environment`: what makes python-anything's own tests fail or skip: running as root, `JAVA_TOOL_OPTIONS`, `_JAVA_OPTIONS` or `JDK_JAVA_OPTIONS` set, and on Linux a `C` or `POSIX` locale.
- `jfr`: the JDK tool Java `profile --timing` reads its recordings with. On macOS, when it is not on PATH, `profile --timing` uses the one in the JDK `/usr/libexec/java_home` names.
- `claude CLI` and `codex CLI`: the agents `go --agent claude` and `go --agent codex` start, found on PATH.
- `ps, kill` (Linux): what `record --http` stops the server and its child processes with (`procps`).
- Under the runtime rows: `ruby` on Linux also needs Ruby's headers and libclang (`ruby-dev`, `libclang-dev`); `wasm-bindgen` must match the version the current folder's `Cargo.lock` pins; `go` on Linux warns when cgo would look for `gcc` and only `cc` is there; `ruby` and `swiftc` probe the programs `RUBY` and `SWIFTC` name when set, as `python3` does with `PYTHON_ANYTHING_PYTHON`.

## For contributors

`cargo run -- doctor` lists which runtimes you have, their versions, and the command that installs or updates each one. See [Contributing](/docs/project/contributing).
