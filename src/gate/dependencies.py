"""Probe D5 requirements with the worker interpreter and the same -I -S isolation."""

import contextlib
import importlib
import json
import re
import sys
from importlib import metadata


def normalized(name):
    return re.sub(r"[-_.]+", "-", name).lower()


def check(sites, requirements, decisions, table):
    approved = {normalized(name) for name in decisions + table}
    declared = set()
    for requirement in requirements:
        # Deliberately a small subset. Do not strip URLs, markers or ranges and
        # silently approve a requirement that was never actually checked.
        match = re.fullmatch(
            r"([a-zA-Z0-9](?:[a-zA-Z0-9_.-]*[a-zA-Z0-9])?)(?:\s*==\s*([0-9]+(?:\.[0-9]+)*))?",
            requirement.strip(),
        )
        if not match:
            raise ValueError(
                "use a distribution name or an exact numeric == pin in project.dependencies"
            )
        name, pinned = normalized(match[1]), match[2]
        if name in declared:
            raise ValueError(f"duplicate distribution {name} in project.dependencies")
        if name not in approved:
            raise ValueError(
                f"{name} needs a package-table entry or a [tool.python-anything.dependency-decisions] reason"
            )
        try:
            installed = metadata.version(name)
        except metadata.PackageNotFoundError:
            raise ValueError(f"{name} is not available under python -I -S") from None
        if pinned and installed != pinned:
            raise ValueError(f"{name}: pinned {pinned}, found {installed}")
        declared.add(name)

    # Distribution names and import names may differ. Require an unambiguous
    # provider from the *isolated* interpreter, not whatever pytest can import.
    providers = metadata.packages_distributions() if declared else {}
    used = set()
    for module, site in sites.items():
        if not module or not all(part.isidentifier() for part in module.split(".")):
            raise ValueError(f"{site}: cannot verify a computed import")
        root = module.split(".")[0]
        names = {normalized(d) for d in providers.get(root, ())}
        if len(names) != 1 or not names <= declared:
            raise ValueError(
                f"{site}: {root} needs a unique provider declared in project.dependencies"
            )
        used.update(names)
        try:
            with contextlib.redirect_stdout(sys.stderr):
                importlib.import_module(module)
        except BaseException as exc:  # noqa: BLE001 - a failed import must fail the check
            raise ValueError(
                f"{site}: {module} cannot import under python -I -S ({type(exc).__name__})"
            ) from None
    if declared - used:
        raise ValueError(
            f"no verified import for declared distribution(s): {', '.join(sorted(declared - used))}"
        )


if __name__ == "__main__":
    try:
        check(*json.loads(sys.argv[1]))
    except ValueError as exc:
        sys.exit(str(exc))
    print("ok")
