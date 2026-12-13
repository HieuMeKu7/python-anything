# PHPDoc does not check the values already in an array at runtime.
Scalar = int | float | str | bool | None


def totals(
    counts: dict[str, Scalar], base: int | None, step: int, key: str
) -> dict[str, Scalar]:
    if step < 0:
        raise ValueError("negative step")
    total = (base or 0) + step
    value = float(total) if total > 2**63 - 1 else total
    return {**counts, key: value}
