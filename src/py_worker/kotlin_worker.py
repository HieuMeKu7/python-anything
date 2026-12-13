"""One statically selected (Int?) -> Int? method. P4 main is reused unchanged."""
from __future__ import annotations

import contextlib
import io
import json
import os
import sys
from typing import Any

PACKAGE = "__PACKAGE__"
NAME = "__METHOD__"
TARGET = "__PY_NAME__"
INSTANCES: dict[int, Any] = {}


__SHARED_MAIN__


def int_or_null(value: Any) -> bool:
    return value is None or (type(value) is int and -(1 << 31) <= value < 1 << 31)


def call(port: Any, _pyjs: Any, request: dict[str, Any]) -> dict[str, Any]:
    args = request.get("args")
    if request.get("fn") != NAME or type(args) is not list or len(args) != 1:
        return {"failure": "protocol", "error": "expected one Kotlin Int?"}
    if not int_or_null(args[0]):
        return {"failure": "bridge", "error": "invalid Kotlin Int? argument"}
    target = getattr(port, TARGET, None)
    if not callable(target):
        return {"failure": "protocol", "error": "missing Kotlin port function"}
    printed = io.StringIO()
    try:
        with contextlib.redirect_stdout(printed):
            value = target(args[0])
    except BaseException as exc:
        return {"failure": "port", "error": f"{type(exc).__name__}: {exc}"}
    if not int_or_null(value):
        return {"failure": "bridge", "error": "invalid Kotlin Int? return"}
    reply: dict[str, Any] = {"ok": value}
    if printed.getvalue():
        reply["stdout"] = printed.getvalue()
    return reply


if __name__ == "__main__":
    if sys.argv[1:] == ["--stdio"]:
        sys.stdout.buffer.write(b'{"ready": 1}\n')
        sys.stdout.buffer.flush()
    main()
