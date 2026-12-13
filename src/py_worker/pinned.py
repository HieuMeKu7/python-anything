"""Clock and random draws for this port, pinned by python-anything record --pin-clock.

Use pinned.now_ms() for Date.now(), pinned.random() for Math.random(). Outside a
pinned run these use Python's real clock and random generator.
"""

from ._pyjs import now_ms, now_secs, randbelow, random

__all__ = ["now_ms", "now_secs", "randbelow", "random"]
