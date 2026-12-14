# Port a CLI or HTTP server to Python

Use this for a trusted original with a real entry point. This is not a sandbox.
Python 3.10+ and the standard library run the generated app. During migration the
original must also be runnable. The [native Rust workflow](../whole-apps.md)
is still available with `app front-door --target rust` and remains the library target.

## Capture the behavior, then establish the baseline

Example: a Node CLI whose subcommand `width` takes one positional argument.
In the repository root, put representative calls such as
`{"name":"emoji","args":["width","a😀"]}` in `inputs.jsonl`. Include error cases,
stdin, flags and effects that matter, not just successful calls.

```sh
python-anything app record . --inputs inputs.jsonl -- node cli.cjs
python-anything app front-door . --command width
python -I -S -B -Xutf8 python/app/main.py width 'a😀'
```

Omit `--command` to infer commands from successful cases. The app's name
routes the root when there is no subcommand. The generated entry point forwards
unwired calls with the original argv, streams and exit status. At first, expect
**all cases passing and every case falling back**. Passing alone does not mean the
port works. `--no-check` skips this proof. Keep the recordings in `rust/app-cases`;
this command does not move them or accept `new`/`spec` examples. A CLI must have
its case metadata to detect edits and removals; re-record legacy cases first.

## Wire a gated unit

Use the normal unit workflow first: bridge a function to a py-worker, record,
write its Python implementation and run diff and gate. For example, if the port
is in `python/size-py`:

```sh
python-anything app wire . python/size-py --command width
```

Edit **only the glue path the command reports**. The first wire creates a
stub, not an implementation. `port` is the imported Python port module, not
a subprocess. `args` includes the subcommand but not the executable.

```python
def handle(port, command, args):
    print(port.width(args[1]))
    return 0
```

Return an integer exit code. During migration only, return `NotImplemented` to
decline a case, or `(NotImplemented, data)` if you already read the original
stdin into `data` as bytes. Do not catch an implementation failure and silently
fallback. Rerun `python-anything app wire . python/size-py` to keep the selection,
gate it again and replay. `--skip-gate` skips the unit gate at wire only. Use
the switch printed by wire with value `original` to revert one unit, or
`PYTHON_ANYTHING_MODE=old` for all. `PYTHON_ANYTHING_FALLBACK_JOURNAL` can point
to a file for `obligations fallbacks`. Review arguments and request paths for
secrets before sharing it.

## HTTP instead of CLI

```sh
python-anything app record . --http --inputs requests.jsonl -- node server.cjs
python-anything app front-door .
python-anything app wire . python/size-py --route 'GET /width/{text}'
```

Use a dynamic `PORT` or `{port}` in the original command, not a fixed port.
The mixed front door starts a separate original server; unclaimed requests go
there. A readiness request also needs a Python route before lift. Use a path
without a method for any method, `{id}` for one parameter, `{*rest}` at the end
for a tail, and `*` for unmatched requests. GET also answers HEAD.

```python
def handle(port, route, params, request):
    data = str(port.width(params["text"])).encode()
    return 200, {"Content-Type": "text/plain"}, data
```

The request dictionary has `method`, `path` including query, lowercase `headers`
and `body` bytes. Return status, headers and body bytes. Match the original's
actual status, headers and body. This is a loopback HTTP server, not a public
deployment stack: 127.0.0.1, requests up to 64 MiB with Content-Length, no
chunked uploads. Test real workloads for streaming, concurrency and state.

## Lift only when the app answers for itself

```sh
python-anything obligations . --check
python-anything app lift .
python-anything app replay . --build 'python -I -S -B -Xutf8 python/app/main.py'
python-anything app drift .
```

Only a person may waive or attest obligations or bind cases by hand. Lift needs
a nonempty replay without skips, failures or fallback, and fresh passing unit
gates. It compiles and checks a standalone copy outside the repository and
replays it before replacing the mixed door. Keep helpers inside the checked
port packages. The final `python/app` contains the entry point, routing data,
glue and Python packages; copy the whole directory. No worker bridge, proxy
child or original program is needed. The source, bridge projects and recordings
are retained separately. Normalizers still apply: passing the recorded cases
does not prove unobserved behavior. The checks for process launches are
conservative and cannot prove arbitrary Python is safe.
