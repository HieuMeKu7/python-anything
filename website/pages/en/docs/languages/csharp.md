---
title: C#
description: Verify checked C# integer methods in Python on Unix, use native P/Invoke, or record a CLI or ASP.NET server.
---

# C#

## Verify checked integer addition in Python

For a pure public static `int? Add(int? n, int step = 1)` method, run
`python-anything bridge . src/Scores.cs --kind py-worker --out port`
on Unix. Record with `python-anything record port --messages`, implement
`add(n: int | None, step: int) -> int | None` in the generated Python
package, then run `build port`, `diff port` and `gate port`. Use the .NET SDK,
Python 3.10+, ruff, pytest and mypy. Check the verifier with
`python-anything selftest --lang csharp --strict`.

Keep null distinct from zero. The host binds omitted arguments, so an
explicit zero must stay zero. When the C# source uses `checked` addition,
raise `OverflowError` for signed 32-bit overflow instead of wrapping or
returning an out-of-range value. This subset excludes overloads, external
packages, by-reference arguments, other application exceptions and automatic
switching.

## Native Rust bridge (default)

| | |
| --- | --- |
| Unit | a folder of `public static` methods |
| Bridge | a JSON dispatcher over P/Invoke |
| Today | Unit bridges and whole apps. Use `app record`, `app replay` and the front door for CLIs and ASP.NET servers (`dotnet <app>.dll`). |
| Status | Verified on Google.Protobuf 3.29.0's `CodedOutputStream.ComputeSize.cs`: 2,941/2,941 with 2 lone-surrogate cases in `known-diffs.jsonl`, gate passes; no `shadow`, no `--batch` |

`analyze` reads `.csproj` projects and their NuGet packages (mapped to crates), resolves `using` directives to folders, and flags what C# does differently: `decimal`, `dynamic`, LINQ's deferred queries, `Task`, `lock`, reflection.

Record a built app:

```sh
python-anything app record . -- dotnet out/app.dll
python-anything app record . --http -- dotnet out/app.dll --urls http://127.0.0.1:{port}
python-anything app replay .
python-anything app front-door .
```

Public static methods bridge through P/Invoke; the ones that cannot cross stay in C# with the reason.

The Linux job requires the .NET SDK for native and Python worker tests. The Windows job tests the Python worker with .NET SDK 10 or newer. [Kotlin](/docs/languages/kotlin), [PowerShell](/docs/languages/powershell) and [Swift](/docs/languages/swift) have their own pages; open an issue (or upvote one) for a language that is missing.
