# Privacy

python-anything runs on your machine. The CLI, its local MCP server and the bundled skill send none of your code,
recordings or results anywhere, collect no telemetry, and need no account.

[Python Anything Pro](https://rustanything.ai/pro) is a separate, optional hosted service. The MCP
client sends your license key for authentication and the arguments of each lookup, such as
package names and search terms. Review tool calls before sharing private project details.

What does reach the network is what you or your agent run: Cargo downloads crates when a port is
built, `npm`, `pip` and the other package managers install what the original needs, and `gate`
runs `cargo deny` or `cargo audit` when one is installed, which fetch the RustSec advisory
database. Your agent's model provider sees what your agent sends it, under its own policy.

To share a failing diff or replay without the data in it, use `diff --redact` or
`app replay --redact` (`redact: true` over MCP): mismatches come out as shapes only. Where the
outputs first differ, types, lengths and line and column are kept, function and case names and
object keys too; arguments, outputs and request paths are replaced by FNV-64 hashes (strings,
arrays and objects) or by their type alone (numbers, booleans, null), so a value can be compared
across runs without being shown. The hash is unsalted and is not anonymisation: a short or
guessable value (a small list, an id, a password) can be found by trying candidates, so read the
output before you paste it anywhere public.

`app shadow` sends live requests to the original and to your build, both on your machine, and
writes only shapes of what differed (method, a hash of the path, where and how each field
differs, as `--redact` shows it) to
`rust/app-cases/shadow/mismatches.jsonl`. Request values are written only with `--keep`, to
`rust/app-cases/shadow/inputs.jsonl`; that file can hold what your users sent (headers, cookies,
bodies), so keep it out of version control unless you have checked it.

When an answer of `analyze`, `obligations` or `obligations_check` is over the delivery budget,
or the summary is asked for, the complete result is kept on your machine so the `result` tool can
read it: in `python-anything/results/` under your user cache folder (`~/.cache` or `$XDG_CACHE_HOME`
on Linux, `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows), in a folder only you can read
on Unix, for 7 days and 256 MiB at most. It holds what the answer held: file paths, function names
and, for `obligations`, the commands, flags, routes and environment variable names found in the
code. Delete the folder at any
time; `PYTHON_ANYTHING_RESULT_BUDGET_BYTES=0` gives every answer whole and keeps nothing unless a
summary is asked for.

Questions: [open an issue](https://github.com/erkamyaman/rust-anything/issues).
