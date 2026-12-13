"""Reads a port's files for `gate` (src/gate/python.rs: ANALYZE_PY) and prints what they use."""

import ast
import builtins
import io
import json
import sys
import tokenize

if sys.version_info < (3, 10):  # noqa: UP036 - check the worker, not the development machine
    sys.exit("Python ports require Python 3.10 or newer")
BUILTINS = set(dir(builtins))
STDLIB = sys.stdlib_module_names | set(sys.builtin_module_names)


class NotConstant(Exception):
    """An expression `fold` does not evaluate."""


SKIP = {
    tokenize.COMMENT,
    tokenize.NL,
    tokenize.NEWLINE,
    tokenize.INDENT,
    tokenize.DEDENT,
    tokenize.ENCODING,
    tokenize.ENDMARKER,
}


def resolve(node, names):
    parts = []
    while isinstance(node, ast.Attribute):
        parts.append(node.attr)
        node = node.value
    if not isinstance(node, ast.Name):
        return None
    base = names.get(node.id)
    if base is None:
        if node.id == "__builtins__":
            base = "builtins"
        elif node.id in BUILTINS:
            base = "builtins." + node.id
        else:
            return None
    return ".".join([base] + parts[::-1])


def fold(node, depth=0):
    if depth > 50:
        raise NotConstant
    if isinstance(node, ast.Constant):
        if isinstance(node.value, (str, int, float)) and not isinstance(
            node.value, bool
        ):
            return node.value
        raise NotConstant
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.USub, ast.UAdd)):
        v = fold(node.operand, depth + 1)
        if isinstance(v, str):
            raise NotConstant
        return -v if isinstance(node.op, ast.USub) else +v
    if isinstance(node, ast.BinOp) and isinstance(
        node.op, (ast.Add, ast.Sub, ast.Mult, ast.Div, ast.FloorDiv, ast.Mod)
    ):
        a, b = fold(node.left, depth + 1), fold(node.right, depth + 1)
        for v in (a, b):
            if isinstance(v, int) and abs(v) > 10**40:
                raise NotConstant
        if isinstance(node.op, ast.Mult) and (isinstance(a, str) or isinstance(b, str)):
            n = b if isinstance(a, str) else a
            s = a if isinstance(a, str) else b
            if not isinstance(n, int) or len(s) * max(n, 0) > 100000:
                raise NotConstant
        ops = {
            ast.Add: lambda: a + b,
            ast.Sub: lambda: a - b,
            ast.Mult: lambda: a * b,
            ast.Div: lambda: a / b,
            ast.FloorDiv: lambda: a // b,
            ast.Mod: lambda: a % b,
        }
        try:
            return ops[type(node.op)]()
        except (ArithmeticError, TypeError, ValueError):
            raise NotConstant from None
    if isinstance(node, ast.JoinedStr):
        out = []
        for part in node.values:
            if isinstance(part, ast.FormattedValue):
                if part.conversion != -1 or part.format_spec is not None:
                    raise NotConstant
                out.append(str(fold(part.value, depth + 1)))
            else:
                out.append(str(fold(part, depth + 1)))
        return "".join(out)
    raise NotConstant


def facts(path):
    with open(path, "rb") as f:
        data = f.read()
    source = data.decode("utf-8")
    tree = ast.parse(source, filename=path)
    names = {}
    imports = []
    # An imported symbol is not necessarily itself a module (from x import f).
    modules = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for a in node.names:
                modules.add((node.lineno, a.name))
                imports.append((node.lineno, a.name))
                if a.asname:
                    names[a.asname] = a.name
                else:
                    top = a.name.split(".")[0]
                    names[top] = top
        elif isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
            modules.add((node.lineno, node.module))
            imports.append((node.lineno, node.module))
            for a in node.names:
                full = node.module + "." + a.name
                imports.append((node.lineno, full))
                if a.name != "*":
                    names[a.asname or a.name] = full
    # Plain assignments of a resolved name (`run = subprocess.run`), until nothing changes.
    for _ in range(5):
        changed = False
        for node in ast.walk(tree):
            if (
                isinstance(node, (ast.Assign, ast.AnnAssign, ast.NamedExpr))
                and node.value is not None
            ):
                targets = (
                    node.targets if isinstance(node, ast.Assign) else [node.target]
                )
                r = resolve(node.value, names)
                for t in targets:
                    if r and isinstance(t, ast.Name) and names.get(t.id) != r:
                        names[t.id] = r
                        changed = True
        if not changed:
            break
    uses = set(imports)
    docs = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant):
            docs.add(id(node.value))
    strings, numbers, doc_lines = [], [], set()
    for node in ast.walk(tree):
        line = getattr(node, "lineno", 0)
        if isinstance(node, (ast.Name, ast.Attribute)):
            r = resolve(node, names)
            if r:
                uses.add((line, r))
        if (
            isinstance(node, ast.Call)
            and resolve(node.func, names)
            in (
                "builtins.getattr",
                "builtins.setattr",
                "builtins.hasattr",
                "builtins.delattr",
            )
            and len(node.args) >= 2
        ):
            base = resolve(node.args[0], names)
            if base:
                try:
                    attr = fold(node.args[1])
                except NotConstant:
                    attr = None
                uses.add((line, base + "." + (attr if isinstance(attr, str) else "?")))
        if isinstance(node, ast.Call) and resolve(node.func, names) in (
            "builtins.__import__",
            "importlib.import_module",
        ):
            # A reason for dynamic loading is not a dependency declaration.
            arg = (
                node.args[0]
                if node.args
                else next((k.value for k in node.keywords if k.arg == "name"), None)
            )
            try:
                module = fold(arg)
            except NotConstant:
                module = None
            modules.add((line, module if isinstance(module, str) else ""))
        if isinstance(node, ast.Constant) and id(node) in docs:
            doc_lines.update(range(node.lineno, (node.end_lineno or node.lineno) + 1))
        try:
            v = fold(node)
        except NotConstant:
            continue
        if isinstance(v, str):
            strings.append([line, v, id(node) in docs])
        elif isinstance(node, ast.Constant):
            text = ast.get_source_segment(source, node) or repr(v)
            numbers.append([line, text.replace("_", "")])
        elif isinstance(v, (int, float)):
            numbers.append([line, repr(v)])
    comments, code = [], set()
    for t in tokenize.tokenize(io.BytesIO(data).readline):
        if t.type == tokenize.COMMENT:
            comments.append([t.start[0], t.string])
        elif t.type not in SKIP:
            code.update(range(t.start[0], t.end[0] + 1))
    return {
        "uses": sorted([at, n] for at, n in uses),
        "external": sorted(
            [at, n] for at, n in modules if n.split(".")[0] not in STDLIB
        ),
        "strings": strings,
        "numbers": numbers,
        "comments": comments,
        "code": sorted(code),
        "loc": len(code - doc_lines),
    }


out = {}
for path in sys.argv[1:]:
    try:
        out[path] = facts(path)
    except (
        SyntaxError,
        ValueError,
        UnicodeDecodeError,
        tokenize.TokenError,
        OSError,
        RecursionError,
        NotConstant,
    ) as e:
        out[path] = {"error": f"{type(e).__name__}: {e}"}
json.dump(out, sys.stdout)
