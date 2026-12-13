# Inputs and values

How `record`, `fuzz` and `gate`'s held-out step choose the inputs they run, what
`record --messages` costs, and how values are written in a recording. The same sections print with
`python-anything explain inputs`, `explain messages` and `explain values`, so an agent does not have
to read `src/harness.rs` or `src/fuzz.rs` to learn them.

## How inputs are generated

`record` runs every exported function on:

1. **Generated calls**: `--count` per function (200 by default), drawn from each parameter's
   declared type. The seed comes from the function's name, so recording again draws the same calls.
2. **Traps**: each trap value of a parameter's type, one parameter at a time, the other arguments
   as in the first generated call. String parameters of a function in a file that uses regexes
   also get the regex traps (Turkish i, the Kelvin sign, joiners, non-ASCII digits and spaces).
3. **Your inputs**: `--inputs` lines and `--from-tests` calls. A string argument of an `--inputs`
   line that holds JSON (or base64 JSON) also gets calls with its inner values changed.
4. **Classes**: every state the class reaches (`explore`).

What a type draws (TypeScript names; `explain types <lang>` maps another language's types):

| Type | Generated | Traps added |
| --- | --- | --- |
| `string` | one of 32 strings: empty, case variants, padding, separators (`a.b.c`, `a:b:c`, a path, a glob), a `{name}` template, newline and tab, `straße`, `İstanbul`, Greek, Japanese, emoji with a skin tone, a combining accent, a BOM; one in five is two of them joined | accented and CJK text, a family emoji, a no-break space, dotless `ı`, `²½①`, Roman numerals, a letter outside the BMP, Devanagari and Arabic-Indic digits |
| `number` | 0, ±1, 2, 3, 10, 0.5, -2.5, 42, 100, 1000, 1e6, 2^31, 2^53, and `-0`, `NaN`, `±Infinity` (4 picks in 18) | -7.5, 0.1, 0.30000000000000004, 1e21, 1e-7, the smallest and largest doubles, `-0` |
| integer types (other languages) | 0, ±1, 2, 7, 42, ±100, 255, the `i32` edges, `i64::MAX` | -7, 2^31, -2^31-1, 2^53+1, the `i64` edges |
| `boolean` | `true` or `false` | none |
| `T[]`, `readonly T[]` | 0 to 3 items of `T` | `[]`, and for strings and numbers a list that tests order (`["b", "a", "B", "é", "10", "9", "a"]`) |
| `T \| undefined`, `x?: T`, a default | `undefined` about one time in four, else `T`; trailing `undefined` arguments are sometimes left out | `undefined` and the traps of `T` |
| `'a' \| 'b'` | a literal 85% of the time, any generated string otherwise | |
| `bigint` | 12 values around 2^53, 2^64 and 2^100, both signs | |
| `Date` | 1970-01-01, 1969-07-20, 2024-02-29, a time with milliseconds, an invalid date | |
| `Map`, `Set` | 0 to 3 entries, keys distinct | |
| an object type, `Record<string, T>` | each property from its type (an optional one left out one time in four); an index signature gets 0 to 3 keys from `a`, `nav`, `2`, `10`, `ünï`, `😀`, `a.b` | |
| a structured type other than `Date`, `Map`, `Set` | 15% of calls pass a value of the wrong shape (`null`, `0`, `"x"`, `[]`, `{}`), so error paths are recorded | |
| `any`, `unknown`, no type | `null`, `true`, `0`, `"x"`, `[]`, `{}`, small nested objects | an object with tricky key order, numbers beyond 2^53 |

When a function takes two or more strings, half its calls replace one with a slice of another
(sometimes upper-cased), so a search finds something. Named types resolve from the file and the
files it imports; an `interface` is drawn without what it `extends`; nesting stops at depth 6.

**`fuzz`** draws from the same generator with a new seed each round (no traps, no `--inputs`), or
from your own program with `fuzz --generator <command>`, which prints `--inputs` lines.
**`gate`'s held-out step** draws fresh calls from the built-in generator (calls that do not fit the
declared types are left out), plus recorded calls with one argument changed: a character of a
string replaced, a number's sign flipped, a boolean negated, list items swapped, removed or added.
A parameter whose type holds a string literal is never changed. It has no `--generator`: the
declared types are its domain.

**Narrow the domain in the types.** A `string` parameter that reaches `new RegExp` or a parser gets
emoji, separators and half-strings, and the port must then match the original's parser on all of
them (the maskito port re-created V8's regex parser this way). Where the real domain is smaller,
declare it: a string-literal union (`mode: 'dd/mm/yyyy' | 'mm/dd/yyyy'`), or a small object type in
an adapter. Then add real data with `record --inputs`, and more of it with `fuzz --generator`.

## What `record --messages` costs

Without it, a thrown error matches on its class only (`TypeError`), and the verdict says how many
recorded errors were checked that way. With it, the message must match too, in `diff`, `fuzz` and
`gate`, for every recorded and held-out error.

- Use it when callers read the message: shown to users, parsed, or part of the API.
- Its cost: every generated input on which the original throws now needs the same text from the
  port. Many such throws come from the runtime, not the library (V8's `Invalid regular expression`
  `SyntaxError`, `JSON.parse` positions), so the port must copy the engine's wording on inputs no
  caller sends. On maskito, 946 of 2,630 generated calls threw, many of them V8 regex errors.
- Narrow the domain first (above), then decide. `record --no-messages` goes back to classes only;
  it loosens the verdict, so only the user decides it.
- Go and Swift compare an error's text without the flag: a Go error has no class, and a Swift
  error's text is its enum case. There `record --no-messages` is the way out when no caller reads
  the text: a Go error then matches any error for the same case (a recorded sentinel still has to
  be the same one), a Swift error matches on its type and enum case.

## How values are encoded

A recording (`cases.jsonl`) holds one call per line: `{"fn", "args", "ok": result}` or
`{"fn", "args", "error": message, "error_type": class}`, with `args_after`, `stdout` and
`"post": true` when the call changed an argument or printed. Values JSON cannot hold are
one-key objects (markers), in arguments and results alike:

| Value | In the recording |
| --- | --- |
| `undefined` | `{"$undefined": true}` |
| `NaN`, `Infinity`, `-Infinity`, `-0` | `{"$num": "NaN"}`, `{"$num": "-0"}`, ... |
| BigInt | `{"$bigint": "123"}` |
| a string with a lone surrogate | `{"$utf16": [code units]}` |
| `Date` | `{"$date": "2024-02-29T12:00:00.000Z"}`, or `"Invalid"` |
| `Map`, `Set` | `{"$map": [[key, value], ...]}`, `{"$set": [...]}`, in insertion order |
| `Uint8Array`, `Buffer`, other typed arrays | `{"$bytes": [...]}`, `{"$buffer": [...]}`, `{"$typed": {"kind", "values"}}` |
| an object that looks like a marker | `{"$object": {...}}` |
| results only: a function, symbol, cycle, `RegExp`, `Error` | `{"$function": name}`, `{"$symbol": ..}`, `{"$cycle": true}`, `{"$regexp": "/a/g"}`, `{"$error": message}` |
| Python and Ruby integers beyond 64 bits | `{"$int": "digits"}` |
| a Python `pathlib` path | `{"$path": "..."}` |

Object keys keep their order. A typed port parameter gets a plain Rust value (`undefined` is
`None`, `NaN` is `f64::NAN`); a `serde_json::Value` parameter or result carries the markers as
written above, and `src/js.rs` has helpers for them (`js::undefined()`, `js::is_undefined`,
`js::utf16_string`). `record --inputs` and `fuzz --generator` lines use the same markers.
