class ScoreError(Exception):
    pass


def checked_score(n: int | None, limit: int = 100) -> int:
    if n is None:
        raise ScoreError("missing")
    if n > limit:
        raise ScoreError("tooHigh", n)
    return n
