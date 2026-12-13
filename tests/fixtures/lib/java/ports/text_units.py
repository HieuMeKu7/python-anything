class IllegalArgumentException(Exception):
    pass


def _check(text: str) -> None:
    if not text:
        raise IllegalArgumentException("empty text is not allowed")


def width(text: str) -> int:
    _check(text)
    return len(text.encode("utf-16-le", "surrogatepass")) // 2


def first_unit(text: str) -> int:
    _check(text)
    encoded = text.encode("utf-16-le", "surrogatepass")
    return int.from_bytes(encoded[:2], "little")
