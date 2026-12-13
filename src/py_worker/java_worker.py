# Java scalar calls. Reuse the protocol 4 worker entry point and the
# recording's UTF-16 units, including lone halves that UTF-8 cannot encode.
from __future__ import annotations

import contextlib
import io
import json
import os
import sys
from typing import Any

PACKAGE = "__PACKAGE__"
FUNCTIONS: dict[str, str] = __FUNCTIONS__
INSTANCES: dict[int, Any] = {}


__SHARED_MAIN__


__SHARED_UNITS__


def string(value: Any) -> str:
    if type(value) is str:
        return value
    if type(value) is dict and value.keys() == {"$utf16"}:
        data = value["$utf16"]
        if type(data) is list and all(type(u) is int and 0 <= u <= 65535 for u in data):
            return units(data)
    raise ValueError("Java String or UTF-16 units required")


def call(port: Any, _pyjs: Any, request: dict[str, Any]) -> dict[str, Any]:
    name, args = request.get("fn"), request.get("args")
    if (
        type(name) is not str
        or name not in FUNCTIONS
        or type(args) is not list
        or len(args) != 1
    ):
        return {"failure": "protocol", "error": "unknown Java method or arity"}
    target = getattr(port, FUNCTIONS[name], None)
    if not callable(target):
        return {"failure": "protocol", "error": "missing port function"}
    try:
        value = string(args[0])
    except ValueError as exc:
        return {"failure": "bridge", "error": str(exc)}
    printed = io.StringIO()
    try:
        with contextlib.redirect_stdout(printed):
            result = target(value)
    except BaseException as exc:  # noqa: BLE001
        # An explicit port-defined application error, never ValueError raised
        # during binding, import, conversion or by accident in an implementation.
        if (
            type(exc) is not getattr(port, "IllegalArgumentException", None)
            or type(exc).__name__ != "IllegalArgumentException"
            or type(exc).__module__ != port.__name__
        ):
            return {"failure": "port", "error": f"{type(exc).__name__}: {exc}"}
        reply: dict[str, Any] = {
            "error_type": "IllegalArgumentException",
            "error": str(exc),
        }
    else:
        if type(result) is not int or not -(1 << 31) <= result < 1 << 31:
            return {"failure": "bridge", "error": "bad Java int return"}
        reply = {"ok": result}
    if printed.getvalue():
        reply["stdout"] = printed.getvalue()
    return reply


if __name__ == "__main__":
    if sys.argv[1:] == ["--stdio"]:
        sys.stdout.buffer.write(b'{"ready": 1}\n')
        sys.stdout.buffer.flush()
    main()
