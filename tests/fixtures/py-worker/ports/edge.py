"""The Python port of `src/edge.ts`."""

from __future__ import annotations

from typing import Any

from . import _pyjs as pyjs

__all__ = ["Tally", "bump", "halves", "mixed_keys", "present", "shout", "twice", "wrap"]


def shout(x: str) -> str:
    if not isinstance(x, str):
        raise pyjs.TypeError("want a string")
    return x.upper() + "!"


def present(xs: list[float]) -> float:
    return len(xs)


def mixed_keys() -> pyjs.JSSet:
    return pyjs.JSSet([True, 1, pyjs.BigInt(1)])


def bump(o: dict[str, Any]) -> dict[str, Any]:
    if not isinstance(o, dict):
        return o
    value = o.get("n", pyjs.UNDEFINED)
    if isinstance(value, str):
        o["n"] = value + "1"
    elif isinstance(value, (int, float)) and not isinstance(value, bool):
        o["n"] = value + 1
    else:
        o["n"] = float("nan")
    return o


def wrap(o: dict[str, Any]) -> dict[str, Any]:
    return {"o": o}


def twice(n: float) -> list[dict[str, Any]]:
    x = {"n": n}
    return [x, x]


def halves(n: float) -> pyjs.TypedArray:
    return pyjs.TypedArray("Int16Array", [n, -n])


class Tally:
    def __init__(self, start: float) -> None:
        self.total = start

    def add(self, n: float, seen: list[float]) -> float:
        print("add " + pyjs.number_to_string(n))
        seen.append(n)
        self.total += n
        return self.total
