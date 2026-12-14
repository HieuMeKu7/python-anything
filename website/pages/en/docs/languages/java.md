---
title: Java
description: Verify a Java String-to-int method in Python on Unix or port it to Rust through JNI.
---

# Java

## Verify a Python port on Unix

For pure `public static int width(String text)`-style methods in one public
class, try `python-anything bridge . units/TextUnits.java --kind py-worker --out port`.
Record Java with `python-anything record port --messages`. Implement the
generated Python signatures in `<package>/port.py`, then run `build port`,
`diff port` and `gate port`. Use a JDK (17+), Python 3.10+, ruff, pytest and
mypy. Run `python-anything selftest --lang java --strict` to check the verifier.

Java counts UTF-16 units: an emoji such as 😀 has length two. Keep lone
surrogates as well. Return a signed 32-bit integer, not a Boolean or float.
Raise the port's own `IllegalArgumentException` for that deliberate Java
throw. Overloads, nulls, other JVM types or exceptions, external dependencies,
Android and automatic rollout are outside this verification path. Windows CI
uses JDK 21 with both `java` and `javac`.

## Native Rust bridge (default)

Omit `--kind` for the JNI bridge. The measurements below are for Rust, not Python.

| | |
| --- | --- |
| Unit | a package of `public static` methods |
| Bridge | typed JNI and a generated binary wire, in wrapper classes with the original methods |
| Recorded and replayed by | a generated reflection driver |
| Needs | JDK 17+ (`javac` and `java`) |
| Status | Verified on JDK 21 behind a facade: 4,492/4,492 (226 throw), gate passes |

Batches are `new FnBatch(items)`; close them when done. `profile --timing` uses JFR.

## What a port has to get right

- `Integer.parseInt` accepts any Unicode decimal digit (`١٢`, `２`) through `Character.digit`.
- `Double.toString` (JDK 19+) prints the shortest decimal, but never fewer than two digits: `4.9E-324`, where Rust's shortest form is `5e-324`.
- `\s` is ASCII-only; Rust's `split_whitespace` also splits at U+00A0.
- Floats must survive the round trip: `serde_json`'s default float parser is not always correctly rounded, so python-anything and every crate it generates use its `float_roundtrip` feature.

## Speed

After the JIT, leaf functions take a few nanoseconds, and a JNI call with strings costs more than that. On the JDK facade, `bench` measured the port at 5.6x slower per call: port bigger units. A batch on 4 cores is not a win here: under JMH the Java original (9.8 ms) beat the Rust batch (24.7 ms) on 4 workers, so an earlier 3x claim was withdrawn. Measure with `bench` before shipping a Java port.

Details: [Six languages](/docs/real-world/six-languages).
