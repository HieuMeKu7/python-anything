def div_mod(x: int, y: int) -> tuple[int, int, str | None]:
    if y == 0:
        return 0, 0, "ErrZero"
    if x == -(1 << 63) and y == -1:
        return x, 0, None
    # Go truncates toward zero without a floating-point intermediate.
    q = abs(x) // abs(y)
    if (x < 0) != (y < 0):
        q = -q
    return q, x - q * y, None


def split(total: int, groups: int) -> tuple[int, int, str | None]:
    if groups == 0:
        return total, groups, "ErrNoGroups"
    if groups < 0:
        return total, groups, "ErrNegative"
    return div_mod(total, groups)
