---
title: Languages
description: The unit, bridge and recorder for TypeScript/JavaScript, Python, C, Go, Ruby, Java, Kotlin, PHP, C#, PowerShell and Swift.
---

# Languages

python-anything bridges units and records behavior for TypeScript/JavaScript, Python, C, Go, Ruby, Java, Kotlin, PHP, C#, PowerShell and Swift.

<!-- include: docs/languages.md#languages -->

## Status per language

| Language | Status | Run or fixture |
| --- | --- | --- |
| [TypeScript/JavaScript](/docs/languages/typescript) | Verified | json-server, Fuse.js, vercel/ms, x18n's `packages/core` |
| [Python](/docs/languages/python) | Verified | `colorsys.py` from CPython 3.13: 2,400/2,400 |
| [Go](/docs/languages/go) | Verified | `path` from Go 1.24: 2,642/2,642 |
| [Ruby](/docs/languages/ruby) | Verified | `shellwords.rb` from Ruby 3.3: 1,617/1,617 |
| [Java](/docs/languages/java) | Verified | JDK 21 behind a facade: 4,492/4,492 |
| [C](/docs/languages/c) | Verified | glibc behind a facade: 1,859/1,859 after dropping one undefined-behavior case |
| [Kotlin](/docs/languages/kotlin) | Tested | Gradle unit fixture |
| [PHP](/docs/languages/php) | Verified | PEAR `XML_Util` 1.4.5: 1,838/1,838, gate passes |
| [C#](/docs/languages/csharp) | Verified | Google.Protobuf 3.29.0 `CodedOutputStream.ComputeSize.cs`: 2,941/2,941, gate passes |
| [PowerShell](/docs/languages/powershell) | Tested | `.psm1` module fixture |
| [Swift](/docs/languages/swift) | Tested | SwiftPM unit fixture |

The full table, with the commands, is on the [Status](/docs/project/status) page.
