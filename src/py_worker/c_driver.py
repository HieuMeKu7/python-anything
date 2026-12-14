"""Private C scalar harness. Every ctypes call runs in a disposable child.

Only the replay child binds an adapter and starts a worker. The source path
is never supplied to the replay driver and the port is never imported here.
"""
import ctypes as c
import json
import locale
import os
import selectors
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor, TimeoutError
from contextlib import nullcontext
from pathlib import Path

locale.setlocale(locale.LC_ALL, "C")
TYPES = {"c_uint32": c.c_uint32, "c_int32": c.c_int32}
DISPATCH = c.CFUNCTYPE(
    None, c.c_char_p, c.POINTER(c.c_int64), c.c_size_t, c.POINTER(c.c_int64), c.POINTER(c.c_int)
)


class Failure(Exception):
    def __init__(self, kind, message):
        self.kind = kind
        super().__init__(message)


def checked(value, kind):
    if type(value) is int:
        if kind == "c_int32" and -(1 << 31) <= value < 1 << 31:
            return value
        if kind == "c_uint32" and 0 <= value < 1 << 32:
            return value
    raise Failure("bridge", f"expected an exact {kind} value")


def limit(key, fallback):
    raw = os.environ.get("PYTHON_ANYTHING_" + key) or str(fallback)
    if not raw.isdecimal() or len(raw) > 10 or not 0 < int(raw) <= 2147483647:
        raise Failure("protocol", "invalid positive limit: " + key)
    return int(raw)


def unique_pairs(pairs):
    value = dict(pairs)
    if len(value) != len(pairs):
        raise Failure("protocol", "duplicate field in Python worker frame")
    return value


def transfer(proc, request, deadline, bound):
    if request is not None:
        # Bounded function names and at most eight 32-bit arguments fit
        # into one atomic POSIX pipe write, including both request frames.
        data = json.dumps(request, separators=(",", ":")).encode() + b"\n"
        if len(data) > 384 or os.write(proc.stdin.fileno(), data) != len(data):
            raise Failure("protocol", "invalid C request size")
    line = bytearray()
    with (selectors.DefaultSelector() if deadline is not None else nullcontext()) as selector:
        if selector is not None:
            selector.register(proc.stdout, selectors.EVENT_READ)
        while not line.endswith(b"\n"):
            if selector is not None:
                left = deadline - time.monotonic()
                if left <= 0 or not selector.select(left):
                    raise Failure("timeout", "Python worker deadline exceeded")
            chunk = os.read(proc.stdout.fileno(), min(bound - len(line) + 1, 4096))
            if not chunk:
                raise Failure("exit", "Python worker closed its stream")
            line.extend(chunk)
            if len(line) > bound:
                raise Failure("protocol", "Python worker frame too large")
    return line


def frame(proc, request, deadline, bound, io):
    if io is None:
        line = transfer(proc, request, deadline, bound)
    else:
        # Windows selectors only handle sockets. Cover the write as well
        # as all reads with one deadline, including a stalled partial frame.
        pending = io.submit(transfer, proc, request, None, bound)
        try:
            line = pending.result(max(0, deadline - time.monotonic()))
        except TimeoutError as exc:
            raise Failure("timeout", "Python worker deadline exceeded") from exc
    try:
        data = json.loads(line, object_pairs_hook=unique_pairs)
    except (ValueError, UnicodeError) as exc:
        raise Failure("protocol", "invalid Python worker frame") from exc
    if type(data) is not dict:
        raise Failure("protocol", "expected a Python worker object")
    if request is None:
        if data != {"ready": 1} or type(data.get("ready")) is not int:
            raise Failure("protocol", "missing Python worker handshake")
        return None
    if type(data.get("id")) is not int or data["id"] != request["id"]:
        raise Failure("protocol", "unexpected Python worker id")
    if data.keys() == {"id", "ok"}:
        return data["ok"]
    if (data.keys() == {"id", "error", "failure"} and type(data["error"]) is str
            and data["failure"] in ("protocol", "bridge", "port", "import")):
        raise Failure(data["failure"], data["error"])
    raise Failure("protocol", "invalid Python worker response")


def exchange(worker, name, args):
    deadline = time.monotonic() + limit("START_MS", 15000) / 1000
    bound = limit("MAX_REPLY_BYTES", 128 * 1024 * 1024)
    try:
        proc = subprocess.Popen(
            [sys.executable, "-I", "-S", str(worker), "--stdio"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            bufsize=0, cwd=worker.parent.parent, close_fds=True,
            env={k: os.environ[k] for k in ("SystemRoot", "TEMP", "TMP")
                 if os.name == "nt" and k in os.environ},
        )
    except OSError as exc:
        raise Failure("start", str(exc)) from exc
    io = ThreadPoolExecutor(max_workers=1) if os.name == "nt" else None
    try:
        frame(proc, None, deadline, bound, io)
        if frame(proc, {"id": 0, "ping": True}, deadline, bound, io) != "pong":
            raise Failure("protocol", "invalid Python worker ping")
        deadline = time.monotonic() + limit("CALL_MS", 120000) / 1000
        return frame(proc, {"id": 1, "fn": name, "args": args}, deadline, bound, io)
    except OSError as exc:
        raise Failure("exit", str(exc)) from exc
    finally:
        # Kill before closing pipes that may have pending Windows I/O.
        proc.kill()
        proc.wait()
        if io is not None:
            io.shutdown(wait=False)
        proc.stdin.close()
        proc.stdout.close()


def emit(fd, result):
    data = json.dumps(result).encode()
    while data:
        data = data[os.write(fd, data):]
    os._exit(0)


def call(lib, worker, sig, name, args, fd):
    fn = lib[name]
    fn.argtypes = [TYPES[k] for k in sig["args"]]
    fn.restype = TYPES[sig["ret"]]
    if worker is None:
        return checked(fn(*args), sig["ret"])
    delivered = []

    @DISPATCH
    def dispatch(symbol, values, count, result, valid):
        try:
            if delivered or symbol != name.encode() or count != len(args) or values[:count] != args:
                raise Failure("protocol", "C adapter changed the call")
            value = checked(exchange(worker, name, values[:count]), sig["ret"])
            delivered.append(value)
            result[0] = value
            valid[0] = 1
        except Failure as exc:
            emit(fd, {"failure": exc.kind, "error": str(exc)[:1024]})
        except BaseException as exc:  # noqa: BLE001 - no exception may cross a C or fork boundary
            emit(fd, {"failure": "bridge", "error": str(exc)[:1024]})

    bind = lib["python_anything_bind_worker"]
    bind.argtypes = [DISPATCH]
    bind.restype = None
    bind(dispatch)
    value = checked(fn(*args), sig["ret"])
    if delivered != [value]:
        raise Failure("bridge", "C adapter did not deliver the worker result")
    return value


def child(lib, worker, sig, name, args, write_fd):
    try:
        if isinstance(lib, Path):
            lib = c.CDLL(str(lib))
        value = call(lib, worker, sig, name, args, write_fd)
        emit(write_fd, {"ok": value})
    except BaseException as exc:  # noqa: BLE001 - the child must fail closed
        emit(write_fd, {"failure": "bridge", "error": str(exc)[:1024]})


def library(path):
    # POSIX shares an unmodified mapping via fork. Windows loads the DLL
    # only in the one-call child; a crash cannot terminate the supervisor.
    return path if os.name == "nt" else c.CDLL(str(path))


def isolated(lib, worker, sig, name, args):
    if isinstance(lib, Path):
        # Only one signature and call go to this child, never a verdict,
        # recording, or (during replay) the original library or source.
        proc = subprocess.run(
            [sys.executable, "-I", "-S", "-B", __file__, "case", str(lib),
             str(worker) if worker else "", json.dumps([sig, name, args])],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            check=False,
        )
        return outcome(proc.returncode, proc.stdout, sig)
    read_fd, write_fd = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(read_fd)
        child(lib, worker, sig, name, args, write_fd)
    os.close(write_fd)
    with os.fdopen(read_fd, "rb") as stream:
        data = stream.read()
    _, status = os.waitpid(pid, 0)
    return outcome(status, data, sig)


def outcome(status, data, sig):
    if status or not data:
        return {"failure": "bridge", "error": "C case ended without a result"}
    result = json.loads(data, object_pairs_hook=unique_pairs)
    if type(result) is dict:
        if result.keys() == {"ok"}:
            return {"ok": checked(result["ok"], sig["ret"])}
        if result.keys() == {"failure", "error"} and all(type(v) is str for v in result.values()):
            return result
    raise Failure("protocol", "invalid C child response")


def validate(row, signatures):
    name, args = row.get("fn"), row.get("args")
    if type(name) is not str or name not in signatures or type(args) is not list:
        raise Failure("protocol", "unknown C call")
    if "kwargs" in row:
        raise Failure("bridge", "C worker calls are positional")
    sig = signatures[name]
    if len(args) != len(sig["args"]):
        raise Failure("bridge", "wrong C argument count")
    for value, kind in zip(args, sig["args"], strict=True):
        checked(value, kind)
    return sig


def record(original, signatures, inputs, out):
    lib = library(original)
    cases = json.loads(inputs.read_bytes())
    for row in cases:
        validate(row, signatures)
    progress = os.getenv("PYTHON_ANYTHING_PROGRESS")
    with out.open("w", encoding="utf-8") as stream:
        for index, row in enumerate(cases):
            if progress:
                with open(progress, "a", encoding="utf-8") as p:
                    print(index, file=p)
            name, args = row["fn"], row["args"]
            result = isolated(lib, None, signatures[name], name, args)
            if "ok" not in result:
                raise Failure("source", f"C source case {index} did not return a value")
            print(json.dumps({"fn": name, "args": args, "c_scalar": 1, **result}), file=stream, flush=True)


def diff(stage, signatures, inputs, out):
    worker = stage / "bridge/worker.py"
    lib = library(stage / ("c/wrapper.dll" if os.name == "nt" else "c/wrapper.so"))
    rows = [json.loads(line) for line in inputs.read_bytes().splitlines() if line.strip()]
    if not rows:
        raise Failure("protocol", "empty C worker recording")
    summary = {"total": len(rows), "passed": 0, "failed": 0, "missing": [], "mismatches": []}
    for row in rows:
        sig = validate(row, signatures)
        if (type(row.get("c_scalar")) is not int or row["c_scalar"] != 1 or "ok" not in row
                or "error" in row or "failure" in row or "panic" in row):
            raise Failure("protocol", "C worker needs a fresh recording of returned values")
        expected = {"ok": checked(row["ok"], sig["ret"])}
        got = isolated(lib, worker, sig, row["fn"], row["args"])
        if got == expected:
            summary["passed"] += 1
        else:
            summary["failed"] += 1
            summary["mismatches"].append({
                "fn": row["fn"], "args": row["args"], "expected": expected, "actual": got
            })
    out.write_text(json.dumps(summary), encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1] == "case":
        target, worker_path, payload = sys.argv[2:]
        # Keep stdout from C (including library initialization) off the
        # private result pipe. A clean early exit with no frame is a failure.
        fd = os.dup(1)
        with open(os.devnull, "wb") as sink:
            os.dup2(sink.fileno(), 1)
        child(Path(target), Path(worker_path) if worker_path else None, *json.loads(payload), fd)
    mode, target, sigs, inputs, output = sys.argv[1:]
    run = {"record": record, "diff": diff}[mode]
    run(Path(target).resolve(), json.loads(Path(sigs).read_bytes()), Path(inputs), Path(output))
