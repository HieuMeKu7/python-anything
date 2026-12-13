"""The Python port of `src/modern.ts`."""

from __future__ import annotations

from . import _pyjs as pyjs
from . import pinned


def shift(d: pyjs.JSDate) -> pyjs.JSDate:
    return pyjs.JSDate(d.get_time() + 1)


def accepts(pattern: pyjs.RegExp, text: str) -> bool:
    return pattern.test(text)


def search_at(n: float) -> pyjs.RegExp:
    return pyjs.RegExp(r"a\d+", "gy", n)


def copy_words(words: pyjs.TypedArray) -> pyjs.TypedArray:
    return pyjs.TypedArray("Int16Array", words)


async def twice(n: float) -> float:
    if n < 0:
        raise pyjs.RangeError("negative")
    return float(n) * 2


def draw(n: float) -> list[float]:
    return [n, pinned.now_ms(), pinned.random(), pinned.random()]
