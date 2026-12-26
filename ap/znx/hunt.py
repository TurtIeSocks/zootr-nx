"""Triforce Hunt's numbers: the pieces in the pool, and those Link needs."""

from Options import OptionError

WIN = "win-condition"
HUNT = "triforce-hunt"
TOTAL = "triforce-pieces"
NEEDED = "triforce-pieces-needed"


def check(values: dict) -> None:
    """Refuses a hunt that needs more pieces than the pool holds, as the
    app's `Hunt::new` does."""
    total, needed = values[TOTAL], values[NEEDED]
    if values[WIN] == HUNT and needed > total:
        raise OptionError(f"Triforce Hunt needs {needed} pieces, but the pool holds only {total}")
