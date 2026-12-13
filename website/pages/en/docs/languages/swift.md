---
title: Swift
description: Verify a throwing Swift scores function against pure Python or use the default native Rust bridge.
---

# Swift

| | |
| --- | --- |
| Unit | a file of top-level functions in a SwiftPM target or folder |
| Default bridge | a JSON dispatcher over the C ABI, in `swift/<Crate>.swift`, which redeclares each function with its labels, defaults and `throws` and imports a generated C module map |
| Today | Unit bridges. Use `app record` and `app replay` for a whole app run by its command. |
| Native status | Tested on a SwiftPM fixture: `analyze`, bridge, record, build, diff, gate and bench, on macOS arm64 (not yet run on Linux or Windows); no `shadow`, no `--batch`, no `profile` |

## Python verification

Use `bridge . Sources/Scores/Scores.swift --kind py-worker` on 64-bit Unix
only for the tested shape: one public `checkedScore(_ n: Int?, max limit: Int = 100) throws -> Int`
and `ScoreError.missing` or `ScoreError.tooHigh(Int)`. Record both arguments
explicitly. Keep `nil` as `None`, zero as zero and signed Int values exact.
Define `ScoreError(Exception)` in `port.py`; raise `ScoreError("missing")` or
`ScoreError("tooHigh", n)`. The associated integer always matters, even with
`--no-messages`. A trap, malformed result or worker exit fails verification.
Compiled defaults are a separate check. Run `selftest --lang swift --strict`.
Do not deploy or automatically switch the Python verification wrapper.

## Native FFI (default)

`analyze` reads SwiftPM packages (`Package.swift` and its `.package(url:)` dependencies, mapped to crates), resolves `import` to the package's targets, sets aside files that import SwiftUI, UIKit or AppKit as UI, and flags what Swift does differently: traps on `Int` overflow, `!` and out-of-range indices, strings counted and compared by grapheme cluster, and the text form of a `Double`.

A file's top-level functions with `String`, integer, `Double`/`Float`, `Bool`, optional, array and `[String: T]` parameters and results, and `throws`, are bridged through a C module map (`swiftc` on PATH to record and diff; Xcode or a Swift 5.9+ toolchain). Methods, extensions, closures, `inout`, generics, `async`, `Set` and the project's own types stay in Swift with the reason.

Once `diff` passes, compile the generated `swift/<Crate>.swift` (`foo-rs` gives `swift/FooRs.swift`) into the target in place of the original file, with `-I swift` for the module map in `swift/<Crate>Native/` and `-L swift` for the built library. A function kept in Swift (a variadic one, say) is not in the wrapper: the crate's README and the wrapper's header name it, and it has to move out of the original file into one that stays in the target first.

The crate builds with `overflow-checks = true`, so a port's `+` panics where Swift traps, and the wrapper turns a Rust panic into `fatalError`: `diff` compares a trap with a trap. A port's `Err("Type: message")` is thrown as `<Crate>Error` with that type name and message, and `diff` compares both with the original's error.
