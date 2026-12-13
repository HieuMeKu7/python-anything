def bump(x: int) -> int:
    return (x + 1) & 0xFFFF_FFFF


def mirror(x: int) -> int:
    return x
