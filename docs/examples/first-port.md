# Catch a wrong Rust port with two inputs

The TypeScript function `hasAt` checks whether a string contains `@` anywhere.
A Rust port that checks only the first character will compile. One input will
show exactly where it goes wrong.

Use a new directory and a POSIX shell. You need the [Python Anything CLI](../install.md),
Node.js 22.6 or newer, and Rust with Cargo, rustfmt and Clippy. You can run the
whole example without a coding agent.

## Record the original

```sh
mkdir python-anything-example
cd python-anything-example
cat > check.ts <<'TS'
export function hasAt(text: string): boolean {
  return text.includes('@')
}
TS

python-anything analyze .
python-anything bridge . check.ts --kind napi
printf '%s\n' '{"fn":"hasAt","args":["a@b"]}' '{"fn":"hasAt","args":["plain"]}' > inputs.jsonl
python-anything record rust/check-rs --count 0 --inputs inputs.jsonl
```

`bridge` creates a Rust crate and the bindings Node needs to call it.
`--count 0` turns off generated inputs for this recording. The two calls in
`inputs.jsonl` are enough to run all three lines of the original.

| Input | TypeScript result | What it checks |
| --- | --- | --- |
| `"a@b"` | `true` | The marker can appear in the middle. |
| `"plain"` | `false` | The marker can be absent. |

## Reproduce the mismatch

Replace the generated stub in the example crate with a deliberately wrong implementation.

```sh
cat > rust/check-rs/src/port.rs <<'RS'
pub fn has_at(text: String) -> Result<bool, String> {
    Ok(text.starts_with('@'))
}
RS
python-anything build rust/check-rs
python-anything diff rust/check-rs
```

`diff` exits with code 1. These lines identify the input, the two results and
the source of the case.

```text
comparison: exact
1/2 cases match
- hasAt("a@b"): expected {"ok":true}, got {"ok":false}
  at return $ (value): expected true, got false
  from inputs (inputs.jsonl:1)
```

Both versions return `false` for `"plain"`. An input like `"@ab"` would also
have passed in both versions. The position of `@` in `"a@b"` exposes the bug.

## Change one line and replay the same calls

Use `contains` in place of `starts_with`. Keep the recording unchanged.

```sh
cat > rust/check-rs/src/port.rs <<'RS'
pub fn has_at(text: String) -> Result<bool, String> {
    Ok(text.contains('@'))
}
RS
python-anything build rust/check-rs
python-anything diff rust/check-rs
python-anything gate rust/check-rs
```

Here are the relevant lines from a passing run, with the random seed omitted.

```text
comparison: exact
2/2 cases match
pass  behavior    2/2 recorded cases match
pass  held-out    50 fresh and 50 perturbed inputs match the original
Gate passed.
```

The two recorded calls are repeatable. The held-out check runs both versions on
additional inputs and prints its seed. This run compared 100 more inputs.
It still leaves untested strings. The example also has no handwritten Rust tests,
so its first gate establishes a baseline of zero.

For your own port, keep the original integration tests, save the input that
exposed the bug and review [what the gate checks](../how-it-works.md#what-gate-refuses-to-count)
before switching callers.

[Back to the README](../../README.md#try-it) · [More examples](../examples.md)
