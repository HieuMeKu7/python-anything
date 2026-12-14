"""Build a deterministic pure-Python wheel with only the isolated standard library."""

import base64
import csv
import hashlib
import io
import keyword
import re
import sys
import zipfile
from pathlib import Path

root, module, stem, metadata, target, expected = sys.argv[1:]
root, target = Path(root), Path(target)
package = root / module
info = stem + ".dist-info"
if keyword.iskeyword(module) or module.lower() in {"sitecustomize", "usercustomize"}:
    sys.exit(f"not a safe import name: {module}")
if target.parent.is_symlink() or target.resolve().is_relative_to(package.resolve()):
    sys.exit("choose a regular output folder outside the import package")


def sources(folder):
    if folder.is_symlink() or not folder.is_dir():
        sys.exit(f"expected a regular directory: {folder}")
    for path in sorted(folder.iterdir()):
        name = path.name
        if name.startswith(".") or name == "__pycache__":
            continue
        if path.is_symlink():
            sys.exit(f"refusing a symlink in the package: {path}")
        if path.is_dir() and re.fullmatch(r"[A-Za-z_]\w*", name, re.ASCII):
            yield from sources(path)
        elif path.is_file() and (
            re.fullmatch(r"[A-Za-z_]\w*\.pyi?", name, re.ASCII)
            or path == package / "_pyjs" / "VERSION"
            or name == "py.typed"
        ):
            yield path.relative_to(root).as_posix(), path.read_bytes()
        else:
            sys.exit(f"unsupported wheel input: {path}")


files = dict(sources(package))
if len({name.lower() for name in files}) != len(files):
    sys.exit("package paths must also be distinct on case-insensitive systems")
for required in ("__init__.py", "port.py", "_pyjs/__init__.py", "_pyjs/VERSION"):
    if f"{module}/{required}" not in files:
        sys.exit(f"missing wheel input: {module}/{required}")
files[f"{info}/METADATA"] = metadata.encode()
files[f"{info}/WHEEL"] = (
    b"Wheel-Version: 1.0\nGenerator: python-anything\n"
    b"Root-Is-Purelib: true\nTag: py3-none-any\n\n"
)
record = io.StringIO(newline="")
rows = csv.writer(record, lineterminator="\n")
for name, data in files.items():
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
    rows.writerow((name, "sha256=" + digest.decode(), len(data)))
rows.writerow((f"{info}/RECORD", "", ""))
files[f"{info}/RECORD"] = record.getvalue().encode()

# Bind the project and manifest too, but neither is installed. The archive below
# uses these exact bytes, not another walk of a potentially changed source tree.
inputs = hashlib.sha256(files[f"{info}/RECORD"])
for config in ("pyproject.toml", "python-anything.json"):
    inputs.update(hashlib.sha256((root / config).read_bytes()).digest())
if expected:
    if inputs.hexdigest() != expected:
        sys.exit("wheel inputs changed while gate was running; retry on a stable port")
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as wheel:
        for name, data in files.items():
            # ZipInfo fixes the timestamp instead of using the build machine's clock.
            member = zipfile.ZipInfo(name)
            member.create_system = 3
            member.external_attr = 0o100644 << 16
            wheel.writestr(member, data)
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        with target.open("xb") as output:
            output.write(buffer.getbuffer())
    except FileExistsError:
        if (
            target.is_symlink()
            or not target.is_file()
            or target.read_bytes() != buffer.getvalue()
        ):
            sys.exit(f"refusing to overwrite {target}; change --version or --out")
print(inputs.hexdigest())
