---
title: Go
description: Verify int64 functions and Go error returns in Python on Unix or use the native cgo bridge.
---

# Go

## Verify a Python port on Unix

For a standalone package of pure exported functions with `int64` inputs and
results and an optional trailing `error`, use
`python-anything bridge . arithmetic/arithmetic.go --kind py-worker --out port`.
Make a fresh `python-anything record port --messages` from Go. Implement
`<package>/port.py`, then run `build port`, `diff port` and `gate port`.
Check the verifier with `python-anything selftest --lang go --strict`.

Return all integer result slots even when the final error is non-nil. Use
`None` for nil or the exact exported sentinel name for an error, not its text.
Native recordings cannot prove these properties. Use Go, Python 3.10+, ruff,
pytest and mypy. The worker does not need cgo or support automatic switching,
shadowing, wrapped errors or panic emulation. On Windows, check that
`go env GOOS` reports `windows`.

## Native Rust bridge (default)

Omit `--kind` for the following native bridge. Its measurements do not apply
to Python workers.

| | |
| --- | --- |
| Unit | a package |
| Bridge | typed cgo calls and a generated binary wire, in a package with the original API |
| Recorded and replayed by | a generated Go driver, built as its own module |
| Needs | Go 1.22+ |
| Status | Verified on `path` from Go 1.24: 2,642/2,642 (542 from Go's own test tables), gate passes |

`profile --timing` works through `go test`: `python-anything profile <repo> --timing -- go test -run X -bench . ./pkg`. Batches are `NewFnBatch(items)`; close them when done.

## What a port has to get right

- Functions with an anonymous struct parameter or result stay in Go. To bridge one, declare an exported struct with supported fields in the same file and use its name in the signature.
- `path.Clean`: Go's `lazybuf` reads the byte at the write index after it moves back, not the last kept byte (9 cases, from Go's own test table).
- `strings.ToLower` lowers each rune alone: `ΣΊΣΥΦΟΣ` becomes `σίσυφοσ`, where Rust's `to_lowercase` applies the final-sigma rule. Go also maps `İ` to `i`, where Rust gives `i̇`.
- Go slices strings by bytes; a cut through a rune reaches JSON as one U+FFFD per byte.

## Speed

Go runs leaf functions in a few nanoseconds, and one cgo call alone costs about 80 ns. On `path`, `bench` measured the port at about 25x slower per call: port bigger units. As a batch, the work moves to Rust on all cores: `Slugify` over 50,000 strings took 49 ms in Go, and the per-call port ran at 1.1x slower. An earlier 4x batch figure was withdrawn and has not been re-measured. Batch crates allocate with mimalloc: with the system allocator the Go batch was slower than one thread.

Details: [Six languages](/docs/real-world/six-languages).
