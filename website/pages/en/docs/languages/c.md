---
title: C
description: Verify fixed-width C integer functions in Python on Unix or use the native C ABI bridge.
---

# C

## Verify a fixed-width integer function in Python

On Unix with C11 `cc` and Python 3.10+ (`ctypes`, `fork`, ruff, pytest and mypy),
run `python-anything bridge . src/scalar.c --kind py-worker --out port`.
Record with `python-anything record port`, implement the generated `port.py`,
then run `build port`, `diff port` and `gate port`. Check the verifier with
`python-anything selftest --lang c --strict`.

Use pure functions with one to eight `int32_t` or `uint32_t` arguments and
one result of either type. For an unsigned increment, use
`(x + 1) & 0xFFFF_FFFF` so that `UINT32_MAX` maps to zero. The bridge
rejects Booleans, floats and values outside the declared range rather than
narrowing them. A crash or missing response is not a valid result. Record
new cases; do not reuse native evidence. No pointers, buffers, plain `int`,
deployment or automatic switching in this subset. On Windows, use x64 Python
and MinGW-w64 GCC. Each case runs in a fresh process instead of using `fork`.

## Native Rust bridge (default)

| | |
| --- | --- |
| Unit | a `.c` file |
| Bridge | `extern "C"` functions with the original names and a header |
| Recorded and replayed by | the original compiled to a shared library, called through ctypes, one fork per case |
| Needs | a C compiler and Python 3.10+ (ctypes), on Linux or macOS (WSL on Windows): each case runs in a forked process, and Windows has no fork |
| Status | Verified on glibc behind a facade: 1,859/1,859 after dropping one undefined-behavior case, gate passes |

C gets no batch classes.

## Crashes and undefined behavior

Inputs outside a C function's contract (`isalpha(INT_MAX)`) can segfault. The C driver runs each case in a forked child and records `crash: SIGSEGV`; `diff` accepts any port behavior there, since C's is undefined. Undefined behavior that does not crash (`ispunct(1000)` reads past glibc's table and returns 1) has no built-in marker yet: avoid undefined inputs and record again rather than editing the evidence.

## Should you port it?

Often not, and `analyze` tells you where. C that touches hardware registers, relies on its compiler's type sizes or memory layout, or uses inline assembly (`volatile`, bitfields, packed structs, `__asm__`, integers cast to addresses) is marked "keep in C": a recording on your machine proves nothing about the target, and stable driver or firmware code gains little from a rewrite. The portable logic around it (parsing, protocols, data handling) is what moves well.

## Limits

- **APIs that pass buffers.** The C bridge carries scalars, `const char *`, byte buffers paired with a length, out-pointers to one scalar and structs of scalars. An array pointer followed by its count (`int *xs, int n`), a string followed by its length, and state structs stay in C, with the reason.
- **Macros.** Functions defined through macros make the parser report errors, and the plan marks those units partial.

## Speed

There is no crossing: the Rust code is compared with the C code directly. On the glibc facade, `bench` measured 1.1x slower overall: ctype 1.1-1.4x faster, glibc's tuned `strtod`, `strspn`, `strcmp` 1.4-2.0x slower.

Details: [Six languages](/docs/real-world/six-languages).
