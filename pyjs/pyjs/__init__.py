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
Date               JSDate (time value in ms or NaN)
RegExp             RegExp (common subset, UTF-16 offsets)
other typed arrays TypedArray (fixed-size view, typed elements)
=================  ==========================================================
"""

from __future__ import annotations

import datetime as _dt
import functools
import math
import random as _random
import re
import struct
import time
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
    "JSDate",
    "JSError",
    "JSMap",
    "JSSet",
    "RangeError",
    "ReferenceError",
    "RegExp",
    "SyntaxError",
    "TypeError",
    "TypedArray",
    "URIError",
    "Undefined",
    "char_code_at",
    "from_units",
    "index_of",
    "length",
    "math_max",
    "math_min",
    "math_round",
    "now_ms",
    "now_secs",
    "number_to_string",
    "randbelow",
    "random",
    "slice",
    "sort",
    "to_string",
    "truthy",
    "units",
]

VERSION = "0.4.0"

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


# Every Gregorian 400-year period contains 146097 days. Map it into datetime's
# supported years for arithmetic, not for time-zone conversion.
_EPOCH = _dt.date(1970, 1, 1)
_PERIOD = _dt.date(2000, 1, 1)
_DAY_MS = 86400000
_ISO = re.compile(
    r"([0-9]{4}|[+-][0-9]{6})-([0-9]{2})-([0-9]{2})T"
    r"([0-9]{2}):([0-9]{2}):([0-9]{2})\.([0-9]{3})Z"
)


class JSDate:
    """A JS Date's clipped milliseconds. Only canonical wire strings are parsed."""

    def __init__(self, milliseconds: float) -> None:
        self.set_time(milliseconds)

    def set_time(self, milliseconds: float) -> float:
        self._ms = (
            math.trunc(milliseconds)
            if abs(milliseconds) <= 8640000000000000
            else math.nan
        )
        return self._ms

    def get_time(self) -> float:
        return self._ms

    @classmethod
    def from_wire(cls, iso: str) -> JSDate:
        if iso == "Invalid":
            return cls(math.nan)
        match = _ISO.fullmatch(iso)
        if not match:
            raise ValueError("expected a Date.toISOString() value or Invalid")
        year, month, day, h, m, s, ms = map(int, match.groups())
        periods, year_offset = divmod(year - 2000, 400)
        date = _dt.date(2000 + year_offset, month, day)
        days = (_dt.date.toordinal(date) - _EPOCH.toordinal()) + periods * 146097
        result = cls(((days * 24 + h) * 60 + m) * 60000 + s * 1000 + ms)
        if result.to_wire() != iso:
            raise ValueError("invalid Date marker")
        return result

    def to_wire(self) -> str:
        return "Invalid" if math.isnan(self._ms) else self.to_iso_string()

    def to_iso_string(self) -> str:
        if math.isnan(self._ms):
            raise RangeError("Invalid time value")
        days, offset = divmod(int(self._ms), _DAY_MS)
        periods, rem = divmod(days - (_PERIOD - _EPOCH).days, 146097)
        date = _PERIOD + _dt.timedelta(days=rem)
        year = date.year + 400 * periods
        y = f"{year:04}" if 0 <= year < 10000 else f"{year:+07}"
        hh, offset = divmod(offset, 3600000)
        mm, offset = divmod(offset, 60000)
        ss, ms = divmod(offset, 1000)
        return f"{y}-{date.month:02}-{date.day:02}T{hh:02}:{mm:02}:{ss:02}.{ms:03}Z"

    def _component(self, key: str, utc: bool) -> float:
        if math.isnan(self._ms):
            return math.nan
        parts = (time.gmtime if utc else time.localtime)(int(self._ms) // 1000)
        return int(getattr(parts, key))

    def get_full_year(self, utc: bool = False) -> float:
        return self._component("tm_year", utc)

    def get_month(self, utc: bool = False) -> float:
        return self._component("tm_mon", utc) - 1

    def get_date(self, utc: bool = False) -> float:
        return self._component("tm_mday", utc)

    def get_day(self, utc: bool = False) -> float:
        return (self._component("tm_wday", utc) + 1) % 7

    def get_hours(self, utc: bool = False) -> float:
        return self._component("tm_hour", utc)

    def get_minutes(self, utc: bool = False) -> float:
        return self._component("tm_min", utc)

    def get_seconds(self, utc: bool = False) -> float:
        return self._component("tm_sec", utc)

    def get_milliseconds(self) -> float:
        return self._ms % 1000

    def get_timezone_offset(self) -> float:
        if math.isnan(self._ms):
            return math.nan
        return math.trunc(-self._component("tm_gmtoff", False) / 60)


def _code_units(s: str) -> str:
    return "".join(map(chr, units(s)))


@functools.lru_cache(maxsize=1)
def _letter_ranges() -> str:
    # Python's isalpha() is the union of Unicode general categories Lu, Ll, Lt,
    # Lm and Lo. Use ranges instead of treating numeric Unicode letters as L.
    parts = []
    start = -1
    for n in range(0x110000):
        if chr(n).isalpha():
            if start < 0:
                start = n
        elif start >= 0:
            parts.append(chr(start) + ("-" + chr(n - 1) if n - start > 1 else ""))
            start = -1
    return "".join(parts)


def _pattern(source: str, flags: str) -> str:
    """Translate the supported JS syntax; don't silently use Python extensions."""
    if any(c not in "gimsuy" for c in flags) or len(set(flags)) != len(flags):
        raise ValueError(f"unsupported RegExp flags: {flags}")
    if "i" in flags and ("u" in flags or not source.isascii()):
        raise ValueError("unsupported RegExp Unicode case folding")
    if "u" not in flags:
        source = _code_units(source)
    out = []
    in_class = False
    i = 0
    while i < len(source):
        c = source[i]
        if c == "\\":
            if i + 1 >= len(source):
                raise ValueError("unfinished RegExp escape")
            code = source[i + 1]
            if code in "sS":
                if in_class and code == "S":
                    raise ValueError(r"unsupported RegExp \S inside a class")
                out.append(
                    JS_SPACE[1:-1]
                    if in_class
                    else ("[^" + JS_SPACE[1:] if code == "S" else JS_SPACE)
                )
            elif code in "pP" and source.startswith("{L}", i + 2) and "u" in flags:
                if in_class and code == "P":
                    raise ValueError(r"unsupported RegExp \P{L} inside a class")
                letters = _letter_ranges()
                out.append(
                    letters
                    if in_class
                    else ("[^" if code == "P" else "[") + letters + "]"
                )
                i += 3
            elif code == "B" and not in_class:
                # JS matches the empty string; Python before 3.14 does not.
                out.append(r"(?!\b)")
            elif code in r"dDwWbfnrtv\/.*+?[]{}()^$|-" or code in "123456789":
                out.append("\\" + code)
            elif code in "xu":
                end = i + (6 if code == "u" else 4)
                text = source[i + 2 : end]
                if len(text) != end - i - 2 or not re.fullmatch("[a-fA-F0-9]+", text):
                    raise ValueError("unsupported RegExp hex or Unicode escape")
                if ("i" in flags and int(text, 16) > 127) or (
                    "u" in flags and 0xD800 <= int(text, 16) <= 0xDFFF
                ):
                    raise ValueError("unsupported RegExp folded or surrogate escape")
                out.append(source[i:end])
                i = end
                continue
            else:
                raise ValueError(f"unsupported RegExp escape: \\{code}")
            i += 2
            continue
        if in_class:
            if c == "]":
                in_class = False
            out.append(c)
        elif source.startswith("[^]", i):
            out.append(r"[\s\S]")
            i += 2
        elif source.startswith("[]", i):
            out.append(r"(?!)")
            i += 1
        elif c == "[":
            in_class = True
            out.append(c)
        elif source.startswith("(?", i) and not source.startswith(
            ("(?:", "(?=", "(?!"), i
        ):
            raise ValueError(
                "unsupported RegExp group (lookbehind, named group or inline flags)"
            )
        elif c == ".":
            out.append(r"[\s\S]" if "s" in flags else r"[^\n\r\u2028\u2029]")
        elif c == "$":
            out.append(r"(?=\Z|[\n\r\u2028\u2029])" if "m" in flags else r"\Z")
        elif c == "^":
            out.append(r"(?:\A|(?<=[\n\r\u2028\u2029]))" if "m" in flags else r"\A")
        else:
            out.append(c)
        i += 1
    return "".join(out)


class RegExp:
    """JS test/exec on the common subset. Offsets and last_index count UTF-16 units."""

    def __init__(self, source: str, flags: str = "", last_index: float = 0) -> None:
        self.source = source or "(?:)"
        self.flags = "".join(c for c in "gimsuy" if c in flags)
        self.last_index = last_index
        translated = _pattern(self.source, flags)
        try:
            self._re = re.compile(
                translated, re.ASCII | (re.IGNORECASE if "i" in flags else 0)
            )
        except (re.error, OverflowError) as e:
            raise ValueError(f"unsupported RegExp: {e}") from e

    def exec(self, text: str) -> list[str | Undefined] | None:
        stateful = "g" in self.flags or "y" in self.flags
        unicode = "u" in self.flags
        value = text if unicode else _code_units(text)
        start = self.last_index if stateful else 0
        if not start > 0:
            start = 0
        if math.isinf(start) or math.trunc(start) > length(text):
            self.last_index = 0
            return None
        pos = int(start)
        if unicode and pos:
            # lastIndex may point to the second half of a surrogate pair.
            raw = units(text)
            if (
                pos < len(raw)
                and 0xD800 <= raw[pos - 1] <= 0xDBFF
                and 0xDC00 <= raw[pos] <= 0xDFFF
            ):
                pos -= 1
            pos = len(from_units(raw[:pos]))
        run = self._re.match if "y" in self.flags else self._re.search
        m = run(value, pos)
        if stateful:
            self.last_index = (
                (length(value[: m.end()]) if unicode else m.end()) if m else 0
            )
        if m is None:
            return None
        return [
            UNDEFINED if v is None else v if unicode else from_units(map(ord, v))
            for v in (m.group(), *m.groups())
        ]

    def test(self, text: str) -> bool:
        return self.exec(text) is not None


# Fixed-width native-order bytes in the local worker preserve signed zero,
# bigint width and floating-point NaN payloads across an unmodified round trip.
_FORMATS = {
    "Int8Array": "b",
    "Uint8ClampedArray": "B",
    "Int16Array": "h",
    "Uint16Array": "H",
    "Int32Array": "i",
    "Uint32Array": "I",
    "Float16Array": "e",
    "Float32Array": "f",
    "Float64Array": "d",
    "BigInt64Array": "q",
    "BigUint64Array": "Q",
}


class TypedArray:
    """JS typed array except Uint8Array and Buffer. Length is fixed at construction."""

    def __init__(self, kind: str, values: Iterable[float] = ()) -> None:
        if kind not in _FORMATS:
            raise ValueError(f"unsupported typed array {kind}")
        self.kind = kind
        self._format = struct.Struct("=" + _FORMATS[kind])
        entries = list(values)
        self._data = bytearray(len(entries) * self._format.size)
        for i, value in enumerate(entries):
            self[i] = value

    @classmethod
    def from_bytes(cls, kind: str, data: list[int]) -> TypedArray:
        result = cls(kind)
        if len(data) % result._format.size:
            raise ValueError(f"invalid byte length for {kind}")
        result._data = bytearray(data)
        return result

    def to_bytes(self) -> bytes:
        return bytes(self._data)

    def __len__(self) -> int:
        return len(self._data) // self._format.size

    def _offset(self, i: int) -> int:
        if not 0 <= i < len(self):
            raise IndexError(i)
        return i * self._format.size

    def __getitem__(self, i: int) -> float:
        value = self._format.unpack_from(self._data, self._offset(i))[0]
        if self.kind.startswith("Big"):
            return BigInt(value)
        return value  # type: ignore[no-any-return]

    def __iter__(self) -> Iterator[float]:
        for i in range(len(self)):
            yield self[i]

    def __setitem__(self, i: int, x: float) -> None:
        offset = self._offset(i)
        if self.kind.startswith("Float"):
            try:
                self._format.pack_into(self._data, offset, x)
            except OverflowError:
                self._format.pack_into(self._data, offset, math.copysign(math.inf, x))
            return
        if self.kind == "Uint8ClampedArray":
            value = round(min(255, max(0, x)))
        else:
            if self.kind.startswith("Big"):
                if not isinstance(x, BigInt):
                    raise TypeError("Cannot convert a number to a BigInt")
                value = int(x)
            else:
                value = math.trunc(float(x)) if math.isfinite(x) else 0
            modulus = 1 << (8 * self._format.size)
            value %= modulus
            if self.kind.startswith(("Int", "BigInt")) and value >= modulus // 2:
                value -= modulus
        self._format.pack_into(self._data, offset, value)


# Set only by the worker. The Node driver changes case between calls, not between
# methods of one class trace. Reading environment variables in the port is unnecessary.
_clock_ms: int | None = None
_draw_state: int | None = None
_draw_case: str | None = None


def _pin_case(now: str | None, seed: str | None, case: str | None) -> None:
    global _clock_ms, _draw_case, _draw_state
    if now is None:
        return
    _clock_ms = int(now)
    if case != _draw_case or _draw_state is None:
        _draw_case = case
        _draw_state = int(seed or "0") & 0xFFFFFFFF


def now_ms() -> int:
    """Date.now() in the pinned driver, real wall time otherwise."""
    return time.time_ns() // 1_000_000 if _clock_ms is None else _clock_ms


def now_secs() -> float:
    return time.time() if _clock_ms is None else _clock_ms / 1000


def random() -> float:
    """Math.random() using the driver's mulberry32 sequence when pinned."""
    global _draw_state
    if _draw_state is None:
        return _random.random()
    _draw_state = (_draw_state + 0x6D2B79F5) & 0xFFFFFFFF
    t = _draw_state
    t = ((t ^ (t >> 15)) * (t | 1)) & 0xFFFFFFFF
    t ^= (t + ((t ^ (t >> 7)) * (t | 61))) & 0xFFFFFFFF
    return (t ^ (t >> 14)) / 4294967296


def randbelow(limit: int) -> int:
    if limit <= 0:
        raise ValueError("limit must be positive")
    return math.floor(random() * limit)
