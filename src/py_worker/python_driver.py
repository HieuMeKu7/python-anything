"""Record one trusted Python module, or replay a recording in a staged worker."""

import builtins
import contextlib
import inspect
import json
import math
import os
import subprocess
import sys
import tempfile
import types
from concurrent.futures import ThreadPoolExecutor, TimeoutError
from pathlib import Path


# BEGIN OBSERVATION
def scalar(value):
    kind = type(value)
    if value is None:
        return "None"
    if kind is bool:
        return "bool"
    if kind is int and -(1 << 63) <= value < (1 << 63):
        return "int"
    if kind is float and math.isfinite(value):
        return "float"
    if kind is str:
        value.encode("utf-8")  # no unpaired surrogates
        return "str"
    raise ValueError("unsupported Python scalar")


def matches(value, kind):
    if kind.startswith("list["):
        return type(value) is list and all(scalar(item) == kind[5:-1] for item in value)
    if kind.endswith("?") and value is None:
        return True
    return scalar(value) == kind.removesuffix("?")


def checked(args, params):
    if len(args) != len(params) or not all(
        matches(value, kind) for value, kind in zip(args, params, strict=True)
    ):
        raise ValueError("arguments do not match the Python signature")
    return json.dumps(args, allow_nan=False)


@contextlib.contextmanager
def quiet():
    # Also catch bytes written directly to stdout/stderr, which otherwise
    # could be mistaken for a protocol response or disappear on record.
    sys.stdout.flush()
    sys.stderr.flush()
    with tempfile.TemporaryFile() as sink:
        saved = os.dup(1), os.dup(2)
        try:
            os.dup2(sink.fileno(), 1)
            os.dup2(sink.fileno(), 2)
            try:
                yield
            finally:
                sys.stdout.flush()
                sys.stderr.flush()
        finally:
            for dest, fd in enumerate(saved, 1):
                os.dup2(fd, dest)
                os.close(fd)
        if os.fstat(sink.fileno()).st_size:
            raise ValueError("unexpected Python output")


def binding(module, name, params):
    fn = vars(module).get(name)
    if (
        not inspect.isfunction(fn)
        or fn.__module__ != module.__name__
        or inspect.iscoroutinefunction(fn)
        or inspect.isgeneratorfunction(fn)
        or inspect.isasyncgenfunction(fn)
        or fn.__code__.co_argcount != len(params)
        or fn.__code__.co_kwonlyargcount
        or fn.__code__.co_flags & (inspect.CO_VARARGS | inspect.CO_VARKEYWORDS)
        or fn.__defaults__
    ):
        raise ValueError(f"invalid Python binding for {name}")
    return fn


def exception_class(name):
    if type(name) is not str:
        raise ValueError("invalid Python exception name")
    cls = getattr(builtins, name, None)
    # Import, recursion and resource errors are not evidence of equivalence.
    if (
        not isinstance(cls, type)
        or not issubclass(cls, Exception)
        or cls.__name__ != name
        or issubclass(
            cls,
            (
                ImportError,
                MemoryError,
                RecursionError,
                SystemError,
                NotImplementedError,
            ),
        )
    ):
        raise ValueError(f"unsupported Python exception {name}")
    return cls


def call(fn, args, params, ret):
    before = checked(args, params)
    with quiet():
        try:
            result = fn(*args)
        except Exception as exc:
            cls = type(exc)
            if cls is not exception_class(cls.__name__):
                raise ValueError("unsupported Python exception subclass") from exc
            for arg in exc.args:
                scalar(arg)
            message = f"{cls.__name__}: {exc}"
            scalar(message)
            answer = {
                "error": message,
                "exception": cls.__name__,
                "exception_args": list(exc.args),
            }
        else:
            if not matches(result, ret):
                raise ValueError(f"expected an exact {ret} result")
            # A list result equal to a copy need not behave like one when
            # the caller mutates it. Do not erase that alias on the wire.
            if type(result) is list and any(result is arg for arg in args):
                raise ValueError("returning an input list is not supported")
            answer = {"ok": result}
    if checked(args, params) != before:
        raise ValueError("Python function changed an argument")
    return answer


def unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate protocol field")
    return obj


# END OBSERVATION

FUNCTIONS = __FUNCTIONS__


def progress(index):
    path = os.environ.get("PYTHON_ANYTHING_PROGRESS")
    if path:
        with open(path, "a", encoding="utf-8") as stream:
            print(index, file=stream)


def validate(row):
    if (
        type(row) is not dict
        or type(row.get("fn")) is not str
        or row["fn"] not in FUNCTIONS
    ):
        raise ValueError("unknown Python function")
    if type(row.get("args")) is not list:
        raise ValueError("expected positional Python arguments")
    checked(row["args"], FUNCTIONS[row["fn"]][1])


def record(original, inputs, out):
    rows = json.loads(inputs.read_bytes().decode("utf-8"), object_pairs_hook=unique)
    if type(rows) is not list or not rows:
        raise ValueError("expected Python input rows")
    for row in rows:
        validate(row)
        if row.keys() != {"fn", "args"}:
            raise ValueError("unexpected Python input fields")
    # Load exactly these source bytes. Never import from a port or a .pyc.
    with quiet():
        module = types.ModuleType("_python_anything_source")
        module.__file__ = str(original)
        sys.modules[module.__name__] = module
        exec(  # noqa: S102 - explicit, trusted original file in an isolated process
            compile(original.read_bytes(), str(original), "exec", dont_inherit=True),
            vars(module),
        )
        exports = {
            name: binding(module, name, params)
            for name, (_, params, _) in FUNCTIONS.items()
        }
    with out.open("w", encoding="utf-8") as stream:
        for index, row in enumerate(rows):
            progress(index)
            name = row["fn"]
            _, params, ret = FUNCTIONS[name]
            answer = call(exports[name], row["args"], params, ret)
            print(
                json.dumps({**row, "python_source": 1, **answer}, allow_nan=False),
                file=stream,
                flush=True,
            )


def observation(payload, ret):
    if payload.keys() == {"ok"} and matches(payload["ok"], ret):
        return payload
    if payload.keys() == {"error", "exception", "exception_args"}:
        cls = exception_class(payload["exception"])
        message, args = payload["error"], payload["exception_args"]
        if (
            scalar(message) == "str"
            and message.startswith(cls.__name__ + ": ")
            and type(args) is list
        ):
            for arg in args:
                scalar(arg)
            return payload
    raise ValueError("invalid Python observation")


def expected(row):
    validate(row)
    if type(row.get("python_source")) is not int or row["python_source"] != 1:
        raise ValueError("Python source worker needs a fresh recording")
    omit = {"fn", "args", "from", "python_source"}
    return observation(
        {k: v for k, v in row.items() if k not in omit}, FUNCTIONS[row["fn"]][2]
    )


def limit(name, default):
    value = os.environ.get("PYTHON_ANYTHING_" + name) or str(default)
    if not value.isdecimal() or len(value) > 10 or not 0 < int(value) <= 2147483647:
        raise ValueError(f"invalid Python worker limit {name}")
    return int(value)


def frame(proc, request, bound):
    if request is not None:
        proc.stdin.write(json.dumps(request, allow_nan=False).encode("ascii") + b"\n")
        proc.stdin.flush()
    raw = proc.stdout.readline(bound + 1)
    if len(raw) > bound or not raw.endswith(b"\n"):
        raise ValueError("incomplete or oversized Python worker frame")
    data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    if type(data) is not dict:
        raise ValueError("expected Python worker object")
    if request is None:
        if data != {"ready": 1} or type(data["ready"]) is not int:
            raise ValueError("invalid Python worker handshake")
    elif type(data.get("id")) is not int or data.pop("id") != request["id"]:
        raise ValueError("invalid Python worker id")
    return data


def replay(stage, rows):
    # Blocking pipe reads AND writes run under the deadline, including on
    # Windows. Kill the worker before waiting for the I/O thread on failure.
    startup = limit("START_MS", 15000) / 1000
    timeout = limit("CALL_MS", 120000) / 1000
    bound = limit("MAX_REPLY_BYTES", 128 * 1024 * 1024)
    cmd = [
        sys.executable,
        "-I",
        "-S",
        "-B",
        "-Xutf8",
        str(stage / "bridge/worker.py"),
        "--stdio",
    ]
    with (
        ThreadPoolExecutor(max_workers=1) as io,
        subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            cwd=stage,
            # Windows needs SystemRoot for the interpreter and an accessible
            # scratch directory. Do not pass through the repository's environment.
            env={
                key: os.environ[key]
                for key in ("SystemRoot", "TEMP", "TMP")
                if os.name == "nt" and key in os.environ
            },
        ) as proc,
    ):
        try:
            io.submit(frame, proc, None, bound).result(startup)
            pong = io.submit(frame, proc, {"id": 0, "ping": True}, bound).result(
                startup
            )
            if pong != {"ok": "pong"}:
                raise ValueError(f"Python worker failed to start: {pong}")
            replies = []
            for index, row in enumerate(rows):
                progress(index)
                request = {"id": index + 1, "fn": row["fn"], "args": row["args"]}
                data = io.submit(frame, proc, request, bound).result(timeout)
                if (
                    data.keys() == {"failure", "error"}
                    and data["failure"] in ("bridge", "import", "protocol")
                    and type(data["error"]) is str
                ):
                    replies.append(data)
                else:
                    replies.append(observation(data, FUNCTIONS[row["fn"]][2]))
            proc.stdin.close()
            if proc.wait(timeout=startup) or proc.stdout.read(1):
                raise ValueError(
                    "unexpected Python worker termination or trailing output"
                )
            return replies
        finally:
            if proc.poll() is None:
                proc.kill()


def diff(stage, inputs, out):
    rows = [
        json.loads(line.decode("utf-8"), object_pairs_hook=unique)
        for line in inputs.read_bytes().splitlines()
        if line.strip()
    ]
    if not rows:
        raise ValueError("empty Python worker recording")
    wanted = [expected(row) for row in rows]
    try:
        replies = replay(stage, rows)
    except (TimeoutError, subprocess.TimeoutExpired):
        replies = [
            {"failure": "timeout", "error": "Python worker deadline exceeded"}
        ] * len(rows)
    except (OSError, ValueError, RecursionError) as exc:
        replies = [{"failure": "protocol", "error": str(exc)[:1024]}] * len(rows)
    mismatches = []
    for row, want, got in zip(rows, wanted, replies, strict=True):
        # Canonical JSON on validated values discriminates True, 1, 1.0 and
        # negative zero, recursively, including every exception argument.
        if json.dumps(want, sort_keys=True) != json.dumps(got, sort_keys=True):
            mismatches.append(
                {"fn": row["fn"], "args": row["args"], "expected": want, "actual": got}
            )
    summary = {
        "total": len(rows),
        "passed": len(rows) - len(mismatches),
        "failed": len(mismatches),
        "missing": [],
        "mismatches": mismatches,
    }
    out.write_text(json.dumps(summary, allow_nan=False), encoding="utf-8")


if __name__ == "__main__":
    mode, target, inputs, output = sys.argv[1:]
    run = {"record": record, "diff": diff}[mode]
    run(Path(target).resolve(), Path(inputs), Path(output))
