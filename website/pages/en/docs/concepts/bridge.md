---
title: Bridge
description: Create a Python package, typed stubs and a wrapper for one TypeScript or JavaScript unit.
---

# Bridge

```sh
python-anything bridge . src/text.ts --kind py-worker
python-anything brief python/text-py
```

For TS/JS, `py-worker` is the default. Use the unit ID from `analyze`.
Implement `python/text-py/text_py/port.py`. Keep the worker, bindings, bundled
`_pyjs`, manifest and recordings intact. Choose a separate `--out` path if the project
already owns `python/`. Unsupported exports must stay in the original.

## Legacy native bridges

```sh
python-anything bridge <repo> <unit-id>          # crate in <repo>/rust/<name>; never overwrites
python-anything refresh <crate>                  # after changing a signature in port.rs
```

`bridge` creates a crate with the bindings (`lib.rs`, plus the wrapper the source language loads) and stubs to port (`port.rs`). You write the port in `src/port.rs` only; `src/lib.rs` and the wrappers are generated, and `refresh` regenerates them from the signatures in `port.rs`, adding any new batch classes. It never touches `port.rs`.

Options:

- `--batch fn:param` adds a class that keeps many `param` values in Rust. See [Batches](/docs/concepts/batches).
- `--as-json T` bridges a type parameter the app only fills with data (`T` in `paginate<T>(items: T[])`) as JSON values.
- `--keep "name: reason"` keeps more exports in the source language, e.g. code that depends on `Intl` data.
- `--kind` overrides the bridge the plan chose (napi-rs or wasm for TypeScript).

## The bridge per language

| Language | Bridge |
| --- | --- |
| TypeScript/JavaScript | napi-rs or wasm-bindgen with a generated binary wire; classes and async included |
| Python | PyO3 (abi3), direct conversion, typed exceptions |
| C | `extern "C"` functions with the original names and a header |
| Go | typed cgo calls and a generated binary wire, in a package with the original API |
| Ruby | a magnus extension under the original modules |
| Java | typed JNI and a generated binary wire, in wrapper classes with the original methods |
| [Kotlin](/docs/languages/kotlin) | the Java bridge: typed JNI in Java wrapper classes calling the compiled Kotlin statics |
| [PHP](/docs/languages/php) | a JSON dispatcher over `ext-ffi` |
| [C#](/docs/languages/csharp) | a JSON dispatcher over P/Invoke |
| [PowerShell](/docs/languages/powershell) | a JSON dispatcher over P/Invoke, in a `.ps1` that redeclares each function |
| [Swift](/docs/languages/swift) | a JSON dispatcher over the C ABI, in a `.swift` wrapper with a generated C module map |

See [the status table](https://github.com/HieuMeKu7/python-anything/blob/main/docs/STATUS.md) for what is verified in each language.

## What bridge decides

<!-- include: docs/how-it-works.md#what-bridge-decides -->
