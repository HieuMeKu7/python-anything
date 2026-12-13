---
title: PowerShell
description: Bridge PowerShell functions to Rust through a JSON dispatcher over P/Invoke, switched on in place with enable.
---

# PowerShell

| | |
| --- | --- |
| Unit | a `.psm1` module or `.ps1` script of functions with `param()` blocks (exported per `Export-ModuleMember`) |
| Bridge | a JSON dispatcher over P/Invoke, declared at load time with Reflection.Emit, in a `.ps1` that redeclares each function with its original `param()` block |
| Today | Unit bridges, switched on in place with `enable`. Use `app record` and `app replay` for a whole app run by its command. |
| Status | Tested on a `.psm1` module fixture: `analyze`, bridge, record, build, diff, gate, `enable` and `disable`, with `pwsh` 7.4+; no `shadow`, no `--batch`, no `profile` |

`analyze` reads `.psm1` modules, `.ps1` scripts and `.psd1` manifests (`RequiredModules`), follows `Import-Module`, `using module` and dot-sourced files, and flags what PowerShell does differently: implicit output and array unrolling, case-insensitive `-eq`, `-match` and hashtable keys, `$null`, and implicit conversions (`5 / 2` is 2.5, `[int]2.5` is 2).

Functions with `[string]`, integer, `[double]`, `[bool]`/`[switch]`, array, `[hashtable]` or untyped parameters are bridged through P/Invoke from a generated `ps/<crate>.ps1`; filters, `begin`/`process` blocks, pipeline input, `[scriptblock]`, `[ref]` and other .NET types stay in PowerShell with the reason. Once `diff` passes, `python-anything enable <crate>` dot-sources the wrapper at the end of the original file, and `disable` removes it.

Each call crosses as JSON encoded by PowerShell code: about 0.1 ms for a few scalars on an Apple M4, more for arrays and hashtables, so only functions that do more work than that per call get faster (`bench` measures it for yours). Most slow PowerShell in tools is the start-up of a new `pwsh` or `powershell.exe` per command, which no port fixes: keep one shell open and send it the commands (see the [FAQ](/docs/project/faq)).
