"""One typed Swift throws entry; reuse the pinned protocol-4 loop verbatim."""
from __future__ import annotations

import contextlib
import io
import json
import os
import sys
from typing import Any

PACKAGE = "__PACKAGE__"
INSTANCES: dict[int, Any] = {}


__SHARED_MAIN__


def swift_int(value: Any) -> bool:
    return type(value) is int and -(1 << 63) <= value < 1 << 63


def call(port: Any, _pyjs: Any, request: dict[str, Any]) -> dict[str, Any]:
    args = request.get("args")
    if request.get("fn") != "__EXPORT__" or type(args) is not list or len(args) != 2:
        return {"failure": "protocol", "error": "expected two bound Swift arguments"}
    if (args[0] is not None and not swift_int(args[0])) or not swift_int(args[1]):
        return {"failure": "bridge", "error": "expected Int? and Int"}
    target = getattr(port, "__PY_NAME__", None)
    if not callable(target):
        return {"failure": "protocol", "error": "missing __PY_NAME__"}
    printed = io.StringIO()
    try:
        with contextlib.redirect_stdout(printed):
            result = target(*args)
    except BaseException as exc:  # noqa: BLE001
        # Reject unrelated exceptions even when their human-readable message matches.
        if (
            type(exc) is not getattr(port, "ScoreError", None)
            or type(exc).__name__ != "ScoreError"
            or type(exc).__module__ != port.__name__
        ):
            return {"failure": "port", "error": type(exc).__name__}
        fields = exc.args
        if len(fields) == 1 and type(fields[0]) is str and fields[0] == "missing":
            message = "missing"
        elif (
            len(fields) == 2
            and type(fields[0]) is str
            and fields[0] == "tooHigh"
            and swift_int(fields[1])
        ):
            message = f"tooHigh({fields[1]})"
        else:
            return {"failure": "bridge", "error": "invalid ScoreError payload"}
        reply: dict[str, Any] = {"error_type": "ScoreError", "error": message}
    else:
        if not swift_int(result):
            return {"failure": "bridge", "error": "invalid Swift Int return"}
        reply = {"ok": result}
    if printed.getvalue():
        return {"failure": "bridge", "error": "stdout is not supported by this Swift slice"}
    return reply


if __name__ == "__main__":
    if sys.argv[1:] == ["--stdio"]:
        sys.stdout.buffer.write(b'{"ready": 1}\n')
        sys.stdout.buffer.flush()
    main()
