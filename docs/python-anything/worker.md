# A Python port of one TypeScript or JavaScript unit

Run `python-anything analyze . --json`. Choose a unit in `start_here` order, not by clock time.
`python-anything go .` prepares the next candidate, records the original, and writes
`python/<unit>-py/TASK.md`. A fresh port stops at `waiting_for_port`. A later run **can
modify the original** to switch it on after verification. For review without switching,
use the individual commands instead:

```sh
python-anything bridge . src/text.ts --kind py-worker
cd python/text-py
python-anything record .
python-anything brief .
# Implement text_py/port.py, preserving the signatures and class methods.
python-anything build .
python-anything diff .
python-anything gate .
python-anything report .
```

Use Node 22.6+ with TypeScript support and Python 3.10+. Install ruff, pytest and mypy
in the selected environment. To pick an interpreter, set `PYTHON_ANYTHING_PYTHON` to the
absolute path of its executable. Use the same interpreter for local checks.

On Windows, Linux and macOS, new TS/JS ports use protocol 5. A Node worker thread
exchanges JSON lines with one persistent Python process over standard input and output.
Sync calls stay synchronous. Older TS/JS ports (protocols 2–4) still need Unix FIFOs.
To move one to Windows, review the change, run `python-anything refresh .` in the port,
then rerun `build`, `diff` and `gate` against the original recording. Other source languages
keep their own host requirements and protocol 4.

Preserve `async def` and class state, including mutations.
`number` maps to `float`; use the bundled `_pyjs` for JS-specific values, including
`pyjs.UNDEFINED` (not `None`), typed errors, UTF-16 string offsets, dates, typed arrays
and the supported RegExp subset. A worker failure is not an intentional JS error.
Consult the actual typed stubs for the precise parameter and result types.

Do not edit generated files, recordings or gate policy to get a pass. Missing mypy or
a type error fails `types`. The `generated` check compares four protected files against
known templates for that protocol and pyjs version. For an unknown version, review the
migration, run `refresh`, then rebuild, diff and gate. Do not edit the digests by hand.
A clean diff covers only the recorded cases; inspect the held-out checks and failures.
The Python report shows replay counts, accepted differences, fallback and switch state,
not native timing. Use `shadow` to compare calls before rollout. Only when ready, use
`enable` to switch or `disable` to remove the switch. Check `map`, `log` and `rules`
from the project root. A marked Python workspace keeps its history under `python/`
and reads older files from `rust/` while migrating.

## Optional slowdown budget (TS/JS only)

After `build` and `diff`, run `python-anything bench . --max-slowdown 5` to require **each**
function or class scenario to take at most five times the original's time, including the
Python bridge. Choose a limit for the actual workload. For a persistent budget, put
`{"budgets":{"*":{"max_times_original":5}}}` in the port's `gate-settings.json`. Run
`bench` before `gate`: a configured limit requires current measurements. Check
`budget.passed` and `budget.exports` with `bench --json`. Without a budget, the JSON
is still an array of rows. `--baseline` times the original alone and cannot check a limit.

## Checking the opt-in workers on Windows

Use native x64 tools and a real `python.exe` on `PATH`. For a specific
interpreter, set `PYTHON_ANYTHING_PYTHON` to its absolute path. Install
ruff, pytest and mypy for that interpreter. Start with the fixture for your
source language below. Run its strict self-test with `--json`. Check that
the expected rows ran and passed: an entry in `not_run` is not a pass.

These workers require `--kind py-worker`. They check the listed functions,
not the native Rust bridges, and do not switch callers. When a generated
wrapper changes, review the change, run `python-anything refresh .` inside
the worker port, then repeat `build`, `diff` and `gate`. Keep the recording
and its fingerprint intact. Do not reuse a native port's cases.

## Ruby module functions

Ruby is opt-in; omit `--kind` to keep the native magnus extension. The Python
verification path needs Ruby 3+, Python 3.10+, ruff, pytest and mypy. The generated
Ruby wrapper exchanges JSON lines with a persistent Python worker over standard
input and output. On Windows, use a native Ruby build. The pipes carry bytes
without newline conversion. No Node, named pipe or native extension is needed.

For a local exercise, copy `lib/` and `inputs.jsonl` from
`tests/fixtures/lib/ruby/` into a fresh directory. Run there:

```sh
python-anything bridge . lib/arithmetic.rb --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl
# Implement port/arithmetic_py/port.py, as in the fixture's ports/arithmetic.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang ruby --strict
```

The original Ruby signature binds positional and keyword arguments and applies
literal defaults first. Python receives every argument in declaration order.
For `adjust(7)` the default delta is 3; `adjust(7, nil)` passes `None` instead.
Use Python `int` for an Integer, not a float. Raise `ValueError` for an intended
Ruby `ArgumentError`; `--messages` requires exact text too. A worker failure
does not match an application exception.

This first bridge covers plain module functions, not arbitrary objects, blocks,
splats, mutations, printed output or computed defaults. Review what stayed in
Ruby. Keep caller routing unchanged: this path verifies the port, it does not
provide a Ruby Python-worker shadow or automatic switch. Never edit recorded
answers or runtime pins to pass a check.

## Typed PHP functions

Use a 64-bit PHP 8+ CLI with `proc_open`, Python 3.10+, ruff, pytest and mypy.
On Unix, the PHP wrapper talks to an isolated Python worker over standard
input and output. On Windows, use a local drive path to `python.exe` and
check that PHP's built-in stream socket functions are available. The
wrapper listens on a temporary `127.0.0.1` port, accepts one connection
and closes the listener. Both ends authenticate with one-use secrets
passed to the child over standard input before exchanging calls. No Node,
`mkfifo` or PHP FFI is needed. Omitting `--kind` selects the native FFI bridge.

Copy only `src/` and `inputs.jsonl` from `tests/fixtures/lib/php/` to a fresh
directory. From that directory:

```sh
python-anything bridge . src/totals.php --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement port/totals_py/port.py; see the fixture's ports/totals.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang php --strict
```

PHP binds literals and named arguments before calling Python. In this example
`?int $base` is required but accepts null. An omitted optional step gets 1,
even when the next argument supplies a key. Keep the order of existing keys,
including when replacing a value. PHPDoc tells the worker whether an empty PHP
array represents a list or a map. It does not enforce the types of the values
already inside that array.

An integer, a numerically equal float and a Boolean are distinct. Use Python
`int` for exact PHP integers and handle overflow explicitly: the example promotes
a sum above the signed 64-bit maximum to a float. An exact `ValueError` maps to
`InvalidArgumentException`; `--messages` checks the text. A worker failure cannot
stand in for a PHP exception.

This first path verifies synchronous, typed top-level functions with scalar
arguments and results or supported lists and string-keyed maps of scalars.
Classes, references, variadics, printing and computed defaults are outside
this scope. Do not assume mixed-key arrays, nested objects or arbitrary
exceptions cross the bridge. Keep caller routing unchanged: no automatic
switch, shadow or benchmark is provided.

## PowerShell success streams

Start with a simple `.ps1` function. Use PowerShell 7.4+ (`pwsh`), not Windows
PowerShell 5.1, with Python 3.10+, ruff, pytest and mypy. The wrapper calls a
persistent Python worker over standard input and output. Neither Node nor
`mkfifo` is needed.

Copy only `lib/` and `inputs.jsonl` from `tests/fixtures/lib/powershell/` to
a fresh directory. Run there:

```sh
python-anything bridge . lib/Labels.ps1 --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement port/labels_py/port.py; see the fixture's ports/labels.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang powershell --strict
```

PowerShell binds the original parameters first. Python receives the resulting
values in declaration order, not information about which parameters were
supplied. In the example an omitted `Name` defaults to `Alpha`; explicit null
binds to the empty string. A null switch is false. The `{"$undefined":true}`
input marker omits that argument, even when a later one is supplied. Check
case behavior against the original. The example covers mixed-case `-eq` and
invariant uppercase for `ßeta`, not all Unicode or culture-specific comparisons.

Return a Python list of **emissions**, even for zero or one success:

| PowerShell output | Python return | Scalar assignment |
| --- | --- | --- |
| No output | `[]` | `$null` |
| `Write-Output $null` | `[None]` | `$null` |
| `Write-Output -NoEnumerate @(1,2)` | `[[1, 2]]` | array of two integers |
| Two integers in order | `[1, 2]` | array of two integers |

Worker recordings use `ps_pipeline: 1` on every row. Successes compare both
`ok` (the scalar assignment) and `ps_stream` (the ordered emissions). Start
a new worker port and record the original; do not transfer, annotate or
reconstruct native evidence. A dictionary emits a PSCustomObject with ordered
properties. An exact Python `ValueError` maps to `System.InvalidOperationException`.
A worker failure is not an application error; bare `None` is not silence.

The initial subset is typed scalar parameters (string, switch, Boolean and
signed 32- or 64-bit integers), simple literal defaults and a success stream of
supported scalars, scalar arrays or simple objects. Modules, pipeline input,
other output streams, output before a terminating error, invocation metadata,
reference mutation and general nested .NET objects are outside this scope.
Verification does not switch callers, generate a shadow or benchmark the port.
Omit `--kind` to keep the native P/Invoke bridge and its switching behavior.

## Go result tuples

Use a standalone non-main package with a `go.mod`, a local Go toolchain
(1.21 or newer), Python 3.10+, ruff, pytest and mypy. On Windows, check
that `go env GOOS` reports `windows`. The worker uses standard input and
output without cgo, Node or named pipes. The driver builds with automatic
toolchain downloads and the Go module proxy disabled.

Copy `go.mod`, `arithmetic/` and `inputs.jsonl` from `tests/fixtures/lib/go/`
into a fresh directory and run:

```sh
python-anything bridge . arithmetic/arithmetic.go --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement port/arithmetic_py/port.py; see the fixture's ports/arithmetic.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang go --strict
```

The first subset supports pure exported functions with `int64` arguments,
one or more `int64` results and an optional trailing `error`. Use an exact
Python `int` for a single infallible result and a tuple for multiple slots.
Do not use a Boolean, float or out-of-range integer. Go division truncates
toward zero: `DivMod(-7, 3)` returns `(-2, -1, None)`. At the signed minimum,
division by minus one yields the minimum again. Converting through a float
can change integers above 2^53.

A trailing error is a **return value**, not a Python exception. Use `None`
for nil or the name of a direct exported sentinel. Preserve the other slots:
`Split(17, -3)` returns `(17, -3, "ErrNegative")`. In the example, `ErrZero`
and `ErrNoGroups` have identical text but are distinct to callers.

Record the original afresh in the worker port; do not transfer or edit native
evidence. Worker rows use `go_tuple: 1` and `post: true`. On error, `partial`
holds all non-error slots, `go_error` holds the concrete type and `errors.Is`
matches, and `sentinel` indicates direct identity. Error messages are always
compared; `--no-messages` is not a worker option. A fresh error or a wrapped
error cannot be replaced with a same-text sentinel. Dynamic or aliased errors,
panic emulation, methods, generics, variadics, reference effects, output and
other numeric types are not covered. No automatic switch, shadow or benchmark
is provided. Omit `--kind` for native cgo.

## Java text methods

Use a JDK (17+ with both `java` and `javac`), Python 3.10+, ruff, pytest
and mypy. To match the Windows job, use JDK 21. A standalone public class
can expose pure `public static` methods taking one non-null `String` and
returning primitive `int`. An overload set stays in Java; the worker does
not choose a method by argument value.

Copy `units/` and `inputs.jsonl` from `tests/fixtures/lib/java/` into a fresh
folder and run there:

```sh
python-anything bridge . units/TextUnits.java --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement the generated port.py; see the fixture's ports/text_units.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang java --strict
```

Java `"😀".length()` is 2. Python `len("😀")` is 1. In Python use
`raw = text.encode("utf-16-le", "surrogatepass")`, then `len(raw) // 2`
for the Java length. For nonempty text, `int.from_bytes(raw[:2], "little")`
implements `charAt(0)` as an unsigned unit. This preserves even a lone high
or low surrogate: the inputs `{"$utf16":[55296]}` and `{"$utf16":[56320]}`
both have length 1 but different first units.

Return an exact Python `int` in the signed 32-bit range. The only supported
application exception is `java.lang.IllegalArgumentException`. Its recorded
type is the simple name `IllegalArgumentException`. Raise the exact class
defined in `port.py` and preserve its message. A Python `ValueError` with
identical text is a worker failure.

The worker uses standard input and output, not JNI, Node, named pipes or
the original classpath. This verification path does not support external
jars, nulls, boxed types, generics, Android, automatic switching, shadow
or benchmarks. Omit `--kind` to keep the native JNI bridge.

## Kotlin nullable integers

This host-only path checks a standalone Kotlin object with one pure
`@JvmStatic` method taking and returning `Int?`. Use a JDK (17+ with
`java` and `javac`), `kotlinc`, Python 3.10+, ruff, pytest and mypy.

On Windows, use JDK 21 and the Kotlin compiler distribution (2.5.0 in CI).
Set `KOTLIN_HOME` to its absolute directory without a semicolon, or put its
`bin` directory on `PATH`. The worker locates the distribution but does not
run `kotlinc.bat`: Java loads `lib/kotlin-preloader.jar` and
`lib/kotlin-compiler.jar` directly to compile the original.

Copy `units/` and `inputs.jsonl` from `tests/fixtures/lib/kotlin/` into a fresh
folder. Run there:

```sh
python-anything bridge . units/IntStep.kt --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement the generated port.py; see the fixture's ports/int_step.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang kotlin --strict
```

The JVM method is `units.IntStep.increment(Integer)`, not a file facade
or a primitive `int` method. Its argument is required: `null` maps to
`None`, not an omitted argument, undefined marker or zero. In the example
`increment(None)` returns `None`, `increment(0)` returns `1` and
`increment(2147483647)` returns `-2147483648`. For a non-null value compute
`(value + 1 + 2**31) % 2**32 - 2**31` in Python. The worker rejects a
Boolean, float or out-of-range integer rather than casting or wrapping it.

The original is compiled with `kotlinc`. Replay uses an isolated Java wrapper
and a Kotlin-specific transport, both pinned separately from Java's worker.
No original jar is needed to replay the recorded calls. Keep the original
source for the gate's fresh and perturbed calls. This subset does not support
top-level functions, overloaded or defaulted methods, source exceptions,
external dependencies, Android, shadow, switching or benchmarking.
Omit `--kind` for the native JNI bridge.

## Checked integer addition

Use the .NET SDK (10+ on Windows; the Linux job pins 10.0.405), Python
3.10+, ruff, pytest and mypy. Copy `src/` and `inputs.jsonl` from
`tests/fixtures/lib/csharp/` to a new folder and run there:

```sh
python-anything bridge . src/Scores.cs --kind py-worker --out port
python-anything record port --messages --inputs inputs.jsonl --count 20
# Implement the generated port.py; see the fixture's ports/scores.py.
python-anything build port
python-anything diff port
python-anything gate port
python-anything selftest --lang csharp --strict
```

For `Add(int? n, int step = 1)`, the host applies defaults before calling
`add(n: int | None, step: int) -> int | None`. The first argument is
required. `Add(null)` returns null, `Add(0)` returns one, and `Add(0, 0)`
returns zero. Omitting `step` (or using `{"$undefined":true}` in its slot)
applies the default; an explicit null for `step` is invalid.

The fixture uses `checked(n + step)`. Check the signed 32-bit range and
raise the exact built-in `OverflowError` on overflow. A bare raise of that
type requests the host's default `System.OverflowException` message. An
explicit error text is compared with `--messages`. A different exception,
Boolean, float or out-of-range result is a worker failure, not the checked
exception. The bridge neither narrows integers nor inserts checked arithmetic.

Worker recordings include `cs_int: 1` and `post: true`. Record the original
again instead of reusing or editing native evidence. Replay builds a separate
assembly with `cs/Wrapper.cs.in` and calls the staged worker over standard
input and output. Keep the source for fresh and perturbed gate calls.

Use only dependency-free, non-overloaded public static methods with scalar
`int` or `int?` parameters and results, and simple integer or nullable null
defaults. No by-reference arguments, async, other application exceptions,
shadow, automatic switching or benchmarking. Omit `--kind` for the native
P/Invoke bridge.

## Fixed-width C integers

Use Python 3.10+ with `ctypes`, ruff, pytest and mypy. On Unix, use C11
`cc` and Python with `fork`. On Windows, use x64 Python and MinGW-w64 GCC
on `PATH`. Check that `gcc -dumpmachine` prints `x86_64-w64-mingw32`.

Copy `src/` and `inputs.jsonl` from `tests/fixtures/lib/c-scalar/` into a
fresh folder. Run there:

```sh
python-anything bridge . src/scalar.c --kind py-worker --out port
python-anything record port --inputs inputs.jsonl --count 20
# Implement the generated port.py; see the fixture's ports/scalar.py.
python-anything build port
python-anything diff port
python-anything gate port --held-out-seed 7
python-anything selftest --lang c --strict
```

This subset accepts pure C functions with one to eight `int32_t` or
`uint32_t` arguments and one result of either type. Both map to Python
`int`, but the signed range is −2,147,483,648 to 2,147,483,647 and the
unsigned range is 0 to 4,294,967,295. The worker rejects values outside
the declared range before narrowing, even when a cast would give the right
answer. Floats, Booleans and missing results are not integers.

In `bump`, use `(x + 1) & 0xFFFF_FFFF`. With `x = 4294967295` the result
is exactly zero, not a failure code. In `mirror`, return the signed input
unchanged. Avoid signed overflow: C leaves that behavior undefined.

Record the original again for this bridge. Only returned values from
fresh `c_scalar: 1` evidence count; native records and crashes do not.
Replay compiles `c/wrapper.c.in`, not the original. Each case runs in a
separate child. Unix uses `fork`; Windows starts a fresh Python process with
`-I -S -B` to load the original DLL for recording or the wrapper DLL for
replay. Keep the source for the gate's fresh and perturbed calls. The
adapter is for verification, not a deployable library.

No pointers, buffers, mutable state, printed output, plain `int`, variadic
functions, shadow, automatic switching or benchmarking in this subset.
Omitting `--kind` selects the native C ABI bridge, which still needs Unix.

## Swift scores

Use 64-bit Swift (`swiftc`), Python 3.10+, ruff, pytest and mypy. Ubuntu CI
uses Swift 6.4.3. To check the Windows x64 path, use Swift 6.4.3, the MSVC
x64 build tools and the Windows 11 SDK. Set `SDKROOT` to the Swift SDK and
put the Swift runtime DLLs on `PATH`. The generated wrapper differs between
Windows and Unix. Run `refresh`, then `build`, `diff` and `gate` after moving
a port between them.

Copy `Package.swift`, `Sources/` and `inputs.jsonl` from
`tests/fixtures/lib/swift/` to a fresh folder. Run there:

```sh
python-anything bridge . Sources/Scores/Scores.swift --kind py-worker --name scores-py --out port
python-anything record port --inputs inputs.jsonl --count 20 --messages
# Implement port/scores_py/port.py as below.
python-anything build port
python-anything diff port
python-anything gate port --held-out-seed 7
python-anything selftest --lang swift --strict
```

The supported shape is one public top-level function, as in
`checkedScore(_ n: Int?, max limit: Int = 100) throws -> Int`. Use a
concrete exception class in the port itself. The worker treats only the
two declared enum cases as application outcomes:

```python
class ScoreError(Exception):
    pass


def checked_score(n: int | None, limit: int = 100) -> int:
    if n is None:
        raise ScoreError("missing")
    if n > limit:
        raise ScoreError("tooHigh", n)
    return n
```

Every recorded call must supply **both** arguments: `[null, 100]` throws
`missing`, `[0, 100]` returns zero, and `[101, 100]` throws `tooHigh(101)`.
An explicit zero maximum stays zero. The compiled Swift wrapper preserves
the default maximum of 100. Separate compiled calls check that default;
the recorder never treats an omitted argument as evidence for it.

Values and associated integers must fit a signed 64-bit Swift `Int`.
Even `record --no-messages` cannot make `tooHigh(100)` match `tooHigh(101)`.
Malformed payloads, unrelated errors, Booleans, printed output, missing
replies and process exits fail. A trap in the source is not a recording
for a Python worker. Native Swift FFI remains the default and keeps its
separate rule for matching traps.

Replay compiles the generated Swift wrapper, not the original library.
This is a verification path, not an automatic switch, shadow, benchmark
or distribution target. It does not cover overloads, methods, generics,
async functions or arbitrary enums.

## Python source: verify an independent replacement

Use this path for a trusted, deterministic Python function you want to rewrite, for
example to simplify a pure computation without changing its errors. The ordinary
Python bridge still produces a PyO3 extension. Request **`--kind py-worker`**
explicitly, with Python 3.10+, ruff, pytest and mypy installed.

For example, start with a file `arithmetic.py`:

```python
def distance(left: int, right: int) -> int:
    result = abs(left - right)
    if result >= 2**63:
        raise ValueError("out of range")
    return result
```

```sh
python-anything bridge . arithmetic.py --kind py-worker --out port --name distance-py
python-anything record port --inputs examples.jsonl
```

Make `examples.jsonl` first. Include both successful and failing calls:

```jsonl
{"fn":"distance","args":[9007199254740993,0]}
{"fn":"distance","args":[-9223372036854775808,1]}
```

Implement `port/distance_py/port.py`, not the generated bridge:

```python
def distance(left: int, right: int) -> int:
    result = max(left, right) - min(left, right)
    if result > 9223372036854775807:
        raise ValueError("out of range")
    return result
```

```sh
python-anything build port
python-anything diff port
python-anything gate port --held-out-seed 7
python-anything selftest --lang python --only py-source-good --strict
```

The recorder runs the original module with a driver supplied by the tool, not by
the candidate. Replay runs a generated driver and worker from a staged copy of the
package, without the repository or the recordings on the worker's import path.
The four generated files (driver, worker and bundled `_pyjs` files) must match
this release. A missing import, failure to start, invalid reply or wrong type is
not a matching Python exception. A fresh gate also checks the source fingerprint,
the candidate's tests, strict type checking and held-out calls. A saved diff
can run without the original, but a gate still needs the source file. Do not edit
`cases.jsonl` or its fingerprint to fix a mismatch.

### Supported boundary

- One standalone Python module. Use undecorated, annotated synchronous functions
  with required positional parameters. Use plain snake_case names; inspect the
  generated stubs before implementing the replacements. No classes, defaults,
  keyword arguments, variadics, generators or asynchronous functions.
- Values: exact `bool`, signed 64-bit `int`, finite `float` (including the sign
  of zero), Unicode `str` without lone surrogates, and `None`. A scalar may be
  nullable (`int | None`, for example). A one-level `list[T]` uses a non-null
  scalar element type. No numeric coercions, arbitrary objects, dictionaries,
  tuples, bytes, nested lists or native PyO3 codec markers. The wire is
  by value. Do not rely on object identity or aliasing. Returning an input
  list is refused, even when the result has the correct contents.
- Raise ordinary built-in exceptions with supported scalar arguments.
  The class, message and typed arguments must match. Custom exceptions,
  import failures, memory, recursion and system errors and unimplemented
  stubs are not accepted as application exceptions. In particular
  `ValueError(1)` and `ValueError("1")` differ. Use a fresh recording:
  a PyO3 case is not evidence for this worker. Do not request `--no-messages`,
  tolerance, clock pinning, test-suite capture, batching or key-order overrides.
- Keep both sides pure. No argument mutation, printing, I/O, reliance on module
  state or side effects. Import isolation and the gate are **not a sandbox**.
  Neither passing examples nor held-out checks prove untested behavior.
  This path verifies the replacement; it does not provide `bench`, `shadow`,
  `enable`, or automatic switching of Python callers.
