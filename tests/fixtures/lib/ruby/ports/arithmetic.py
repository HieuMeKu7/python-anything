def adjust(value: int, delta: int | None, scale: int, offset: int | None) -> int:
    if scale <= 0:
        raise ValueError("scale must be positive")
    return (value + (delta or 0)) * scale + (offset or 0)
