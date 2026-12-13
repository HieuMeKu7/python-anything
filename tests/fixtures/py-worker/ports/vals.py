"""The Python port of `src/vals.ts`."""

from __future__ import annotations

import math
import re

from . import _pyjs as pyjs

__all__ = [
    "add_big",
    "checksum",
    "clamp",
    "counts",
    "greet",
    "initials",
    "label",
    "push_twice",
    "sorted",
    "unique",
]


def clamp(n: float, low: float, high: float) -> float:
    return pyjs.math_min(pyjs.math_max(n, low), high)


def initials(name: str) -> str:
    words = [w for w in re.split(pyjs.JS_SPACE + "+", name) if w]
    return "".join(pyjs.slice(w, 0, 1) for w in words).upper()


def push_twice(list: list[float], x: float) -> float:
    list.append(x)
    list.append(x)
    return len(list)


def greet(name: str) -> None:
    print("hi " + name)


def add_big(a: pyjs.BigInt, b: pyjs.BigInt) -> pyjs.BigInt:
    return pyjs.BigInt(a + b)


def counts(words: list[str]) -> pyjs.JSMap[str, float]:
    m: pyjs.JSMap[str, float] = pyjs.JSMap()
    for w in words:
        m[w] = m.get(w, 0) + 1
    return m


def unique(xs: list[float]) -> pyjs.JSSet:
    return pyjs.JSSet(xs)


def checksum(bytes: bytearray) -> float:
    if not isinstance(bytes, (bytearray, str, list)):
        raise pyjs.TypeError(pyjs.to_string(bytes) + " is not iterable")
    total: float = 0
    for b in bytes:
        if isinstance(b, bool) or not isinstance(b, (int, float)):
            return math.nan
        total = math.fmod(total * 31 + b, 65521)
    return total


def sorted(xs: list[float]) -> list[float]:
    return pyjs.sort(list(xs))


def label(n: float) -> str:
    return "n=" + pyjs.number_to_string(n)
