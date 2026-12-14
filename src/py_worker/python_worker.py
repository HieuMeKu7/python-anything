"""Generated Python-source port worker. The original is not on its import path."""

from __future__ import annotations

import builtins
import contextlib
import importlib
import inspect
import json
import math
import os
import sys
import tempfile
from pathlib import Path


__OBSERVATION__

PACKAGE = "__PACKAGE__"
FUNCTIONS = __FUNCTIONS__


def bindings():
    root = Path(__file__).resolve().parent.parent
    sys.dont_write_bytecode = True
    sys.pycache_prefix = str(root / "bridge" / "__no_cache__")
    sys.path.insert(0, str(root))
    module = importlib.import_module(PACKAGE + ".port")
    if Path(module.__file__).resolve() != root / PACKAGE / "port.py":
        raise ValueError("wrong Python port module")
    # Replay the same functions a caller of the public package sees, not
    # private replacements accidentally shadowed by its __init__.py.
    public = vars(sys.modules[PACKAGE])
    if public.get("port") is not module:
        raise ValueError("the package does not export its port module")
    exports = {}
    for name, (attr, params, _) in FUNCTIONS.items():
        fn = binding(module, attr, params)
        if public.get(attr) is not fn:
            raise ValueError(f"the package does not export port.{attr}")
        exports[name] = fn
    return exports


def request(line, exports, broken):
    data = json.loads(line.decode("utf-8"), object_pairs_hook=unique)
    if type(data) is not dict or type(data.get("id")) is not int or data["id"] < 0:
        raise ValueError("missing integer request id")
    index = data["id"]
    ping = data.keys() == {"id", "ping"} and data["ping"] is True
    name, args = data.get("fn"), data.get("args")
    if not ping and (
        data.keys() != {"id", "fn", "args"}
        or type(name) is not str
        or name not in FUNCTIONS
        or type(args) is not list
    ):
        return {"id": index, "failure": "protocol", "error": "invalid Python call"}
    if broken:
        return {"id": index, "failure": "import", "error": broken}
    if ping:
        return {"id": index, "ok": "pong"}
    _, params, ret = FUNCTIONS[name]
    try:
        reply = call(exports[name], args, params, ret)
    except BaseException as exc:  # noqa: BLE001 - process exits are not observable exceptions
        reply = {"failure": "bridge", "error": f"{type(exc).__name__}: {exc}"}
    return {"id": index, **reply}


def main():
    ping = sys.argv[1:] == ["--ping"]
    if not ping and sys.argv[1:] != ["--stdio"]:
        raise SystemExit("expected --ping or --stdio")
    out = sys.stdout.buffer
    if not ping:
        out.write(b'{"ready":1}\n')
        out.flush()
    broken, exports = None, {}
    try:
        with quiet():
            exports = bindings()
    except BaseException as exc:  # noqa: BLE001 - import failures must not match user errors
        broken = f"the port does not import: {type(exc).__name__}: {exc}"
    for line in [b'{"id":0,"ping":true}\n'] if ping else sys.stdin.buffer:
        try:
            if not line.endswith(b"\n"):
                raise ValueError("unterminated frame")
            reply = request(line, exports, broken)
        except (ValueError, RecursionError):
            reply = {
                "id": None,
                "failure": "protocol",
                "error": "invalid Python request frame",
            }
        out.write(json.dumps(reply, allow_nan=False).encode("ascii") + b"\n")
        out.flush()


if __name__ == "__main__":
    main()
