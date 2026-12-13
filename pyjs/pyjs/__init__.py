"""JS semantics for Python ports.

A port that python-anything checks against a JS original copies this package pinned (as
``_pyjs``) and never edits it: ``refresh`` brings a newer version and says what changed.
Python 3.10 or newer, standard library only.
"""

from __future__ import annotations

__all__ = [
    "UNDEFINED",
    "Undefined",
    "JSError",
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "length",
]

VERSION = "0.1.0"


class Undefined:
    """JS ``undefined``: kept apart from ``None``, which is JS ``null``."""

    _instance: Undefined | None = None

    def __new__(cls) -> Undefined:
        if cls._instance is None:
            cls._instance = super().__new__(cls)
        return cls._instance

    def __repr__(self) -> str:
        return "UNDEFINED"

    def __bool__(self) -> bool:
        return False

    def __reduce__(self) -> str:
        return "UNDEFINED"


UNDEFINED = Undefined()


class JSError(Exception):
    """An error JS callers see with its JS class: raise ``pyjs.TypeError("...")`` where the
    original throws a ``TypeError``."""

    js_name = "Error"

    def __init__(self, message: str = "") -> None:
        super().__init__(message)
        self.message = message


class Error(JSError):
    js_name = "Error"


class TypeError(JSError):  # noqa: A001 - mirrors the JS name on purpose
    js_name = "TypeError"


class RangeError(JSError):
    js_name = "RangeError"


class SyntaxError(JSError):  # noqa: A001
    js_name = "SyntaxError"


class ReferenceError(JSError):
    js_name = "ReferenceError"


class URIError(JSError):
    js_name = "URIError"


class EvalError(JSError):
    js_name = "EvalError"


def length(s: str) -> int:
    """``s.length`` in JS: UTF-16 code units, so a character outside the BMP counts 2."""
    return len(s) + sum(1 for c in s if ord(c) > 0xFFFF)
