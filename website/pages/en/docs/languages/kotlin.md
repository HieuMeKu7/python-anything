---
title: Kotlin
description: Verify one nullable Kotlin integer method in Python on Unix or use the native JNI bridge.
---

# Kotlin

## Verify a nullable integer method in Python

On Unix, use
`python-anything bridge . units/IntStep.kt --kind py-worker --out port`
for a standalone Kotlin object exposing one pure `@JvmStatic` method
`(Int?) -> Int?`. Record the original with `python-anything record port`,
implement the generated Python signature, then run `build port`, `diff port`
and `gate port`. Use `kotlinc`, JDK 17+, Python 3.10+, ruff, pytest and mypy.
Try `python-anything selftest --lang kotlin --strict`.

Both JVM positions are boxed. Keep an explicit null distinct from zero;
an increment at `Int.MAX_VALUE` must wrap to `Int.MIN_VALUE`. The port
performs the wrap. The worker rejects Booleans, floats and integers outside
the signed range. Overloads, defaults, top-level functions, source exceptions,
Android and automatic rollout are outside this subset. On Windows, set
`KOTLIN_HOME` to the compiler distribution or put its `bin` on `PATH`.

## Native Rust bridge (default)

Omit `--kind` for JNI. Android support below is native only.

| | |
| --- | --- |
| Unit | a Gradle module of top-level functions and `@JvmStatic` methods |
| Bridge | the Java bridge: typed JNI in Java wrapper classes calling the compiled Kotlin statics |
| Today | Unit bridges, on the desktop JVM and on Android. Use `app record` and `app replay` for a whole app run by its command. |
| Status | Tested on a Gradle unit fixture: `analyze`, detection, JNI-shaped exports, bridge, record and diff; needs `kotlinc` on PATH; native CI on Ubuntu and macOS |

A Gradle module with `.kt` sources and no `.java` sources is Kotlin; a mixed module stays Java, and `--lang` overrides it. Types come from the Kotlin signatures. The bridge is the Java one: `record` and `diff` compile the Kotlin sources with `kotlinc` and call them through a generated reflection driver, and the port is called from typed JNI in Java wrapper classes. Batches are `FnBatch(items)`, the generated Java class called without `new`; close them when done.

For Android, `python-anything build <crate> --profile android` builds the same JNI library with the NDK for `arm64-v8a`, `armeabi-v7a` and `x86_64` (or the `--abi` values you pass) into `<crate>/jniLibs/<abi>/`; `--api` sets the API level (minimum 26). Gradle looks in `src/main/jniLibs` by default, so pass `--jni-libs app/src/main/jniLibs` or add `<crate>/jniLibs` to `sourceSets.main.jniLibs.srcDirs`. `record --profile android` runs the original Kotlin unit under ART on a connected device and `diff --profile android` replays the cases against the `.so` built for the device's ABI; both need `adb`, a device, `kotlinc` and an SDK with build-tools and a platform. The profile covers logic units: Activity, Compose or XML UI, lifecycle and SDK-only classes stay in Kotlin. On a host, `record` and `diff` keep using the desktop JVM.

The full details are in [`docs/languages.md`](https://github.com/erkamyaman/rust-anything/blob/main/docs/languages.md) and [Types](https://github.com/erkamyaman/rust-anything/blob/main/docs/types.md#kotlin).
