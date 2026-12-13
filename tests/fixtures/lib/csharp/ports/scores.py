def add(n: int | None, step: int) -> int | None:
    if n is None:
        return None
    result = n + step
    if not -(1 << 31) <= result < 1 << 31:
        raise OverflowError
    return result
