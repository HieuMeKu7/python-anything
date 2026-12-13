def increment(value: int | None) -> int | None:
    if value is None:
        return None
    return (value + 1 + 2**31) % 2**32 - 2**31
