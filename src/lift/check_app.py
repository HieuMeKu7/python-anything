"""Compile the actual staged bytes. Reject obvious calls back into another runtime.
This is a conservative check for trusted glue, not a sandbox."""
import ast
import hashlib
import sys
from pathlib import Path

if sys.version_info < (3, 10):
    sys.exit("Python 3.10+ required")
for source in Path(".").rglob("*.py"):
    data = source.read_bytes()
    tree = ast.parse(data, filename=str(source))
    compile(tree, str(source), "exec")
    if len(source.parts) == 1:
        continue  # generated entry and optional HTTP server, checked byte-for-byte
    # Only the exact runtime shipped by this build gets the RegExp.exec
    # exception. Names and manifest pins alone are not proof of those bytes.
    runtime = (len(source.parts) == 4 and source.parts[0] == "ports"
               and source.parts[-2:] == ("_pyjs", "__init__.py")
               and hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest() == sys.argv[1])
    blocked = {"_original", "_proxy", "subprocess", "ctypes", "multiprocessing", "runpy"}
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names = [item.name for item in node.names]
        elif isinstance(node, ast.ImportFrom):
            names = [node.module or ""] + [item.name for item in node.names]
        elif isinstance(node, ast.Name):
            names = [node.id]
        elif isinstance(node, ast.Attribute):
            if (runtime and node.attr == "exec" and isinstance(node.value, ast.Name)
                    and node.value.id == "self"):
                continue
            names = [node.attr]
        else:
            continue
        if source.parts[0] == "units":
            blocked |= {"NotImplemented", "NotImplementedError"}
        if any(name.split(".")[0] in blocked
               or name in {"exec", "eval", "__import__", "popen", "system", "Popen", "create_subprocess_exec", "create_subprocess_shell"}
               or name.startswith(("spawn", "execv", "execl", "posix_spawn")) for name in names):
            sys.exit(f"{source}:{node.lineno}: remove placeholder, fallback or process launch before lift")
