"""Transport probes only. No planted fault is used as a passing reference port."""

import json
import os
import sys
import time

from . import _pyjs as pyjs


def echo(text: str) -> str:
    if text == "identity":
        assert sys.flags.isolated and sys.flags.no_site
        return json.dumps([os.getpid(), os.getcwd()])
    if text == "pause":
        time.sleep(30)
    if text == "overflow":
        return "x" * 2_000_000
    if text == "stop":
        os._exit(0)
    if text == "throw":
        raise pyjs.TypeError("expected")
    if text == "fail":
        raise RuntimeError("expected")
    return text


async def later(text: str) -> str:
    return echo(text)


class Counter:
    def __init__(self, seed: float) -> None:
        self.value = seed

    def add(self, n: float) -> float:
        self.value += n
        return self.value
