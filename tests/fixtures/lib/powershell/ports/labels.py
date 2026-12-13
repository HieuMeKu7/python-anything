def get_label_stream(name: str, upper: bool, count: int) -> list[object]:
    if count < 0:
        raise ValueError("negative count")
    if count > 2:
        raise ValueError("at most two labels")
    # For these labels .NET's invariant casing does not expand ß to SS.
    shown = name
    if upper:
        shown = "".join(c.upper() if len(c.upper()) == 1 else c for c in name)
    return [
        {"i": i, "text": shown, "matched": name.lower() == "alpha"}
        for i in range(count)
    ]


def get_distinct_stream(mode: int) -> list[object]:
    if mode == 0:
        return []
    if mode == 1:
        return [None]
    if mode == 2:
        return [[1, 2]]
    return [1, 2]
