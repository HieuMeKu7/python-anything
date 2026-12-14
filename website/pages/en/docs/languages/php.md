---
title: PHP
description: Verify typed PHP functions in Python, use the native Rust bridge, or record and replay a PHP CLI or server.
---

# PHP

## Verify a Python port

For typed top-level functions, use `python-anything bridge . src/totals.php --kind py-worker --out port`.
Run `python-anything record port --messages` against the original, implement
`<package>/port.py`, then run `build port`, `diff port` and `gate port` with the
same CLI. Test the verifier with `python-anything selftest --lang php --strict`.

PHP supplies literal defaults. Preserve array order, nulls and integer vs float
types. The worker needs a 64-bit PHP 8+ CLI with `proc_open`, Python 3.10+,
ruff, pytest and mypy. It has no FFI dependency, automatic switch, shadow or
benchmark. Classes, variadics, references and output effects are not supported.

## Native Rust bridge (default)

Omit `--kind` for this path. The figures below refer only to the native bridge.

| | |
| --- | --- |
| Unit | a file or folder of top-level functions or supported `final` classes |
| Bridge | a JSON dispatcher over `ext-ffi` |
| Today | Unit bridges and whole apps. Use `app record`, `app replay` and the front door for CLIs and servers (`php -S`). |
| Status | Verified on PEAR `XML_Util` 1.4.5 behind a facade: 1,838/1,838, gate passes; no `shadow`, no `--batch`, no `profile` |

`analyze` plans a PHP app: Composer packages and PSR-4 autoloading, risks such as loose comparison and integer overflow into floats, and Composer packages mapped to crates. Types come from PHP types and phpdoc.

A PHP CLI or server can be recorded, replayed and put behind a Rust front door:

```sh
python-anything app record . -- php cli.php
python-anything app record . --http -- php -S 127.0.0.1:{port} router.php
python-anything app replay .
python-anything app front-door .
```

Top-level functions with scalar, string, list and assoc-array parameters bridge through PHP's FFI.
Supported `final` classes can also bridge their public static methods. A parameter taken by
reference (`int &$n`) is bridged too: the port takes it as `&mut`, and `diff` compares its value
after the call. Functions using objects, variadics, callables or generators stay in PHP with the
reason.

Ubuntu tests native PHP FFI and the Python worker separately. Windows tests
the worker with `proc_open` and an authenticated loopback connection; this
does not require or test PHP FFI.
