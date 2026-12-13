"""The Python port of `src/stats.ts`."""

from __future__ import annotations

import re
from typing import Any

from . import _pyjs as pyjs

__all__ = ["LruCache", "TextStats"]


class TextStats:
    """Counts words and lines of the text it is given, and remembers the longest word."""

    def __init__(self, separator: str | pyjs.Undefined = pyjs.UNDEFINED) -> None:
        self.separator = "\n" if separator is pyjs.UNDEFINED else separator
        self.words = 0
        self.lines = 0
        self.longest = ""

    def add(self, text: str) -> float:
        parts = js_split(text, self.separator)
        self.lines += len(parts)
        for part in parts:
            words = [w for w in re.split(pyjs.JS_SPACE + "+", part) if w]
            self.words += len(words)
            for word in words:
                if pyjs.length(word) > pyjs.length(self.longest):
                    self.longest = word
        return self.words

    def stats(self) -> dict[str, Any]:
        return {"words": self.words, "lines": self.lines}

    def longest_word(self) -> str:
        return self.longest

    def reset(self) -> None:
        self.words = 0
        self.lines = 0
        self.longest = ""


def js_split(text: str, sep: str) -> list[str]:
    if sep == "":
        return [pyjs.from_units([u]) for u in pyjs.units(text)]
    return text.split(sep)


class LruCache:
    """A tiny least-recently-used cache."""

    def __init__(self, capacity: float) -> None:
        if not (capacity >= 1):
            raise pyjs.RangeError("capacity must be at least 1")
        self.capacity = capacity
        self.map: dict[str, str] = {}

    def get(self, key: str) -> str | pyjs.Undefined:
        if key not in self.map:
            return pyjs.UNDEFINED
        value = self.map.pop(key)
        self.map[key] = value
        return value

    def set(self, key: str, value: str) -> list[str]:
        self.map.pop(key, None)
        self.map[key] = value
        evicted = []
        while len(self.map) > self.capacity:
            oldest = next(iter(self.map))
            del self.map[oldest]
            evicted.append(oldest)
        return evicted

    def keys(self) -> list[str]:
        return list(self.map)
