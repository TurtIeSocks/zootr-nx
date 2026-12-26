"""Each priced check's price, drawn as the app's `prices::Prices::of`
draws it. The world rolls, the seed file carries the prices, and the app
asks them: the two draws never have to agree."""

from .exported import WORLD

# Each wallet tier's lowest and highest price: free, then each wallet's.
TIERS = WORLD["priced"]["tiers"]
# Each priced check by hash: its seller (its settings' prefix) and what
# its replaced sale asked.
SALES = WORLD["priced"]["sales"]
WEIGHTS = ("free", "kokiri", "adult", "giant")
# The modes that draw nothing: another roll asks the same.
SET = ("vanilla", "fixed")
TRIES = 20


def tier(price: int) -> int:
    """The tier that holds `price`: the wallet it needs."""
    return next((n for n, (_, high) in enumerate(TIERS) if price <= high), len(TIERS) - 1)


def steps(random, low: int, high: int) -> int:
    """A step of 5 from `low` to `high`, each as likely."""
    return low + 5 * random.randrange((high - low) // 5 + 1)


def cubed(random, n: int) -> int:
    """`n` times a cube of a uniform draw: low numbers far likelier."""
    u = random.random()
    return int(n * u * u * u)


def price(values: dict, seller: str, vanilla: int, random) -> int:
    """What a check `seller` sells asks under `values`, its replaced sale
    having asked `vanilla`."""

    def part(name: str):
        return values[f"{seller}-{name}"]

    mode = part("prices")
    if mode == "vanilla":
        return vanilla
    if mode == "fixed":
        return part("price-fixed")
    if mode == "cheap-balanced":
        drawn = 5 * min(cubed(random, 20), 19)
    elif mode == "balanced":
        drawn = min(5 * (1 + cubed(random, 60)), 300)
    elif mode == "range":
        drawn = steps(random, *sorted((part("price-low"), part("price-high"))))
    else:
        weights = [part(f"price-weight-{w}") for w in WEIGHTS]
        low, high = random.choices(TIERS, weights)[0] if sum(weights) else (0, TIERS[-1][1])
        drawn = steps(random, low, high)
    return TIERS[tier(drawn)][0] if part("prices-affordable") else drawn


def rolls(values: dict) -> bool:
    """Whether any seller's prices are drawn under `values`."""
    return any(values[f"{sale['seller']}-prices"] not in SET for sale in SALES.values())


def roll(values: dict, random) -> dict[str, int]:
    """Every priced check's price under `values`, by hash."""
    return {hash_: price(values, sale["seller"], sale["vanilla"], random) for hash_, sale in SALES.items()}


def words(prices: dict[str, int]) -> dict[str, int]:
    """The setting words the export's rules read for `prices`: each
    check's price tier, `price@<hash>` (`logic::added::price_word`)."""
    return {f"price@{hash_}": tier(rupees) for hash_, rupees in prices.items()}
