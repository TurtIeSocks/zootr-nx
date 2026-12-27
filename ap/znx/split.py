"""Options the world rolls part by part (`ap::SPLIT`): Random key rings
each dungeon's mode, Mixed silver rupees each puzzle's, Random shop slots each
shop's count. Each part is a word
of its own, `key-rings@3`, which the seed file's settings carry and the seed
takes over its own roll."""

from .exported import OPTIONS


def parts(values: dict, random) -> dict:
    """Every part's word for `values`: rolled by `random` among the
    option's `among` where its choice is at the split option, else the
    first of them, which the export's base holds too."""
    out = {}
    for entry in OPTIONS:
        split = next((o for o in entry.get("options", []) if "parts" in o), None)
        if not split:
            continue
        among = split["parts"]["among"]
        rolling = values.get(entry["id"]) == split["id"]
        for n in range(1, split["parts"]["count"] + 1):
            out[f"{entry['id']}@{n}"] = random.choice(among) if rolling else among[0]
    return out
