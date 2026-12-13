"""JS semantics for Python ports.

A port that python-anything checks against a JS original copies this package pinned (as
``_pyjs``) and never edits it: ``refresh`` brings a newer version and says what changed.
Python 3.10 or newer, standard library only.

What crosses from JS and how it arrives in Python:

=================  ==========================================================
JS                 Python
=================  ==========================================================
``undefined``      ``UNDEFINED`` (falsy, apart from ``None``)
``null``           ``None``
number             ``float`` (``int`` when JSON wrote it without a fraction)
bigint             ``BigInt`` (an ``int``; a plain ``int`` goes back as a number)
string             ``str`` (a lone surrogate stays a surrogate code point)
array              ``list``
plain object       ``dict`` with ``str`` keys
``Map``            ``JSMap`` (insertion order, JS key equality)
``Set``            ``JSSet`` (insertion order, JS value equality)
``Uint8Array``     ``bytearray``
``Buffer``         ``Buffer`` (a ``bytearray``)
=================  ==========================================================
"""

from __future__ import annotations

import functools
import math
from collections.abc import (
    Callable,
    Iterable,
    Iterator,
    Mapping,
    MutableMapping,
    MutableSet,
)
from typing import Any, TypeVar

K = TypeVar("K")
V = TypeVar("V")

__all__ = [
    "JS_SPACE",
    "UNDEFINED",
    "VERSION",
    "BigInt",
    "Buffer",
    "Error",
    "EvalError",
    "JSError",
    "JSMap",
    "JSSet",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Undefined",
    "char_code_at",
    "from_units",
    "index_of",
    "length",
    "math_max",
    "math_min",
    "math_round",
    "number_to_string",
    "slice",
    "sort",
    "to_string",
    "truthy",
    "units",
]

VERSION = "0.3.0"

#: JS ``\s`` as a regex class: Python's ``\s`` also matches U+001C to U+001F, JS's does not.
JS_SPACE = "[\t\n\v\f\r    -     　﻿]"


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


class BigInt(int):
    """A JS ``bigint``. Arithmetic on it gives plain ``int``: wrap the result again
    (``BigInt(a + b)``) where the original returns a bigint."""

    def __repr__(self) -> str:
        return f"BigInt({int(self)})"


def _key(v: Any) -> Any:
    """``v`` as a JS ``Map`` or ``Set`` compares keys (SameValueZero): ``True``, ``1`` and
    ``BigInt(1)`` are three keys, every NaN is one key, ``0.0`` and ``-0.0`` are one key, and a
    list, dict or other object is a key by identity, as a JS object is."""
    if v is None:
        return ("null",)
    if v is UNDEFINED:
        return ("undefined",)
    if isinstance(v, bool):
        return ("boolean", v)
    if isinstance(v, BigInt):
        return ("bigint", int(v))
    if isinstance(v, (int, float)):
        f = float(v)
        return ("number", "NaN") if math.isnan(f) else ("number", f + 0.0)
    if isinstance(v, str):
        return ("string", v)
    return ("object", id(v))


class JSMap(MutableMapping[K, V]):
    """A JS ``Map``: keeps insertion order and compares keys as JS does (see ``_key``), so
    ``True``, ``1`` and ``BigInt(1)`` stay apart. It crosses back as a Map, not as a plain
    object. An object key is held by identity, as in JS."""

    def __init__(self, items: Iterable[tuple[K, V]] | Mapping[K, V] = ()) -> None:
        self._data: dict[Any, tuple[K, V]] = {}
        pairs = items.items() if isinstance(items, Mapping) else items
        for k, v in pairs:
            self[k] = v

    def __getitem__(self, key: K) -> V:
        return self._data[_key(key)][1]

    def __setitem__(self, key: K, value: V) -> None:
        tag = _key(key)
        # JS keeps the first key's position (and its spelling, for 0 and -0) on a second set.
        old = self._data.get(tag)
        self._data[tag] = (old[0] if old is not None else key, value)

    def __delitem__(self, key: K) -> None:
        del self._data[_key(key)]

    def __contains__(self, key: object) -> bool:
        return _key(key) in self._data

    def __iter__(self) -> Iterator[K]:
        return iter([k for k, _ in self._data.values()])

    def __len__(self) -> int:
        return len(self._data)

    def __eq__(self, other: object) -> bool:
        if isinstance(other, JSMap):
            return list(self._data.items()) == list(other._data.items())
        return NotImplemented

    __hash__ = None  # type: ignore[assignment]

    def __repr__(self) -> str:
        return f"JSMap({[pair for pair in self._data.values()]!r})"


class JSSet(MutableSet[Any]):
    """A JS ``Set``: keeps insertion order, as JS does (a Python ``set`` does not), and compares
    values as JS does (see ``_key``): ``True``, ``1`` and ``BigInt(1)`` are three values."""

    def __init__(self, items: Iterable[Any] = ()) -> None:
        self._items: dict[Any, Any] = {}
        for item in items:
            self.add(item)

    def __contains__(self, item: object) -> bool:
        return _key(item) in self._items

    def __iter__(self) -> Iterator[Any]:
        return iter(list(self._items.values()))

    def __len__(self) -> int:
        return len(self._items)

    def add(self, value: Any) -> None:
        self._items.setdefault(_key(value), value)

    def discard(self, value: Any) -> None:
        self._items.pop(_key(value), None)

    def __eq__(self, other: object) -> bool:
        if isinstance(other, JSSet):
            return list(self._items) == list(other._items)
        return NotImplemented

    __hash__ = None  # type: ignore[assignment]

    def __repr__(self) -> str:
        return f"JSSet({list(self._items.values())!r})"


class Buffer(bytearray):
    """A Node ``Buffer`` (a ``Uint8Array`` arrives as a plain ``bytearray``)."""


def units(s: str) -> list[int]:
    """The UTF-16 code units of ``s``, as JS indexes a string."""
    raw = s.encode("utf-16-le", "surrogatepass")
    return [raw[i] | raw[i + 1] << 8 for i in range(0, len(raw), 2)]


def from_units(codes: Iterable[int]) -> str:
    """A string from UTF-16 code units; a lone surrogate stays a surrogate code point."""
    raw = b"".join(c.to_bytes(2, "little") for c in codes)
    return raw.decode("utf-16-le", "surrogatepass")


def length(s: str) -> int:
    """``s.length`` in JS: UTF-16 code units, so a character outside the BMP counts 2."""
    return len(s) + sum(1 for c in s if ord(c) > 0xFFFF)


def char_code_at(s: str, i: int) -> float:
    """``s.charCodeAt(i)``: the code unit at ``i``, NaN past the end."""
    u = units(s)
    return float(u[i]) if 0 <= i < len(u) else math.nan


def _clamp(i: float, n: int) -> int:
    if math.isnan(i):
        return 0
    i = math.trunc(i) if math.isfinite(i) else i
    if i < 0:
        return int(max(n + i, 0))
    return int(min(i, n))


def slice(s: str, start: float = 0, end: float | None = None) -> str:  # noqa: A001
    """``s.slice(start, end)`` counting UTF-16 code units, negatives from the end."""
    u = units(s)
    a = _clamp(start, len(u))
    b = len(u) if end is None else _clamp(end, len(u))
    return from_units(u[a:b]) if a < b else ""


def index_of(s: str, search: str, start: float = 0) -> int:
    """``s.indexOf(search, start)`` in UTF-16 code units; -1 when absent."""
    u, w = units(s), units(search)
    a = _clamp(start, len(u))
    for i in range(a, len(u) - len(w) + 1):
        if u[i : i + len(w)] == w:
            return i
    return -1


def number_to_string(x: float) -> str:
    """``String(x)`` for a JS number: ``1e+21``, ``5e-324``, ``0`` for ``-0``, ``NaN``,
    ``Infinity`` and the shortest digits that read back as the same number."""
    x = float(x)
    if math.isnan(x):
        return "NaN"
    if math.isinf(x):
        return "Infinity" if x > 0 else "-Infinity"
    if x == 0:
        return "0"
    if x.is_integer() and abs(x) < 9007199254740992.0:
        return str(int(x))
    text = repr(x)
    sign = ""
    if text.startswith("-"):
        sign, text = "-", text[1:]
    mantissa, _, exp = text.partition("e")
    exponent = int(exp) if exp else 0
    whole, _, frac = mantissa.partition(".")
    if frac == "0":
        frac = ""
    all_digits = whole + frac
    lead = len(all_digits) - len(all_digits.lstrip("0"))
    digits = all_digits[lead:].rstrip("0")
    k = len(digits)
    n = len(whole) - lead + exponent
    if k <= n <= 21:
        return sign + digits + "0" * (n - k)
    if 0 < n <= 21:
        return sign + digits[:n] + "." + digits[n:]
    if -6 < n <= 0:
        return sign + "0." + "0" * (-n) + digits
    e = n - 1
    rest = "." + digits[1:] if k > 1 else ""
    return f"{sign}{digits[0]}{rest}e{'-' if e < 0 else '+'}{abs(e)}"


def math_round(x: float) -> float:
    """``Math.round``: halves go toward +Infinity (``-2.5`` gives ``-2``, where Python's
    ``round`` gives ``-2`` for the wrong reason and ``round(2.5)`` gives ``2``)."""
    x = float(x)
    if not math.isfinite(x) or x == math.trunc(x):
        return x
    floor = math.floor(x)
    r = float(floor + 1 if x - floor >= 0.5 else floor)
    return -0.0 if r == 0 and x < 0 else r


def math_max(*xs: float) -> float:
    """``Math.max``: NaN if any argument is NaN, and ``+0`` beats ``-0``; ``-Infinity`` for none."""
    best = -math.inf
    for x in xs:
        x = float(x)
        if math.isnan(x):
            return math.nan
        if x > best or (x == best == 0 and math.copysign(1.0, x) > 0):
            best = x
    return best


def math_min(*xs: float) -> float:
    """``Math.min``: NaN if any argument is NaN, and ``-0`` beats ``+0``; ``Infinity`` for none."""
    best = math.inf
    for x in xs:
        x = float(x)
        if math.isnan(x):
            return math.nan
        if x < best or (x == best == 0 and math.copysign(1.0, x) < 0):
            best = x
    return best


def to_string(v: Any) -> str:
    """``String(v)``: what a template literal or ``+ ""`` makes of a value."""
    if v is UNDEFINED:
        return "undefined"
    if v is None:
        return "null"
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, str):
        return v
    if isinstance(v, BigInt):
        return str(int(v))
    if isinstance(v, (int, float)):
        return number_to_string(v)
    if isinstance(v, (list, tuple)):
        return ",".join("" if x is None or x is UNDEFINED else to_string(x) for x in v)
    if isinstance(v, JSMap):
        return "[object Map]"
    if isinstance(v, JSSet):
        return "[object Set]"
    if isinstance(v, (bytes, bytearray)):
        return ",".join(str(b) for b in v)
    return "[object Object]"


def truthy(v: Any) -> bool:
    """JS truthiness: ``[]`` and ``{}`` are true in JS, false in Python."""
    if v is None or v is UNDEFINED or v is False:
        return False
    if isinstance(v, str):
        return v != ""
    if isinstance(v, (int, float)):
        return not (v == 0 or (isinstance(v, float) and math.isnan(v)))
    return True


def _compare_default(a: Any, b: Any) -> int:
    ua, ub = units(to_string(a)), units(to_string(b))
    return (ua > ub) - (ua < ub)


def sort(
    items: list[Any], compare: Callable[[Any, Any], float] | None = None
) -> list[Any]:
    """``items.sort(compare)``: in place and returned, like JS. Without ``compare``, values
    sort as strings by UTF-16 code units (``[10, 9, 1]`` gives ``[1, 10, 9]``), with
    ``undefined`` last. The sort is stable, as JS's is."""
    present = [x for x in items if x is not UNDEFINED]
    missing = len(items) - len(present)
    if compare is None:
        key = functools.cmp_to_key(_compare_default)
    else:

        def js_compare(a: Any, b: Any) -> int:
            r = compare(a, b)
            if isinstance(r, float) and math.isnan(r):
                return 0
            return (r > 0) - (r < 0)

        key = functools.cmp_to_key(js_compare)
    present.sort(key=key)
    items[:] = present + [UNDEFINED] * missing
    return items
