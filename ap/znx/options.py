"""One option class per exposed setting, built from options.json."""

import types
from dataclasses import make_dataclass

from Options import (
    Choice,
    DeathLink,
    DefaultOnToggle,
    FreeText,
    OptionSet,
    PerGameCommonOptions,
    Range,
    StartInventoryPool,
    Toggle,
)

from .exported import OPTIONS


def attr(setting: str) -> str:
    return setting.replace("-", "_")


def choice_values(entry: dict) -> list[int]:
    """A choice's AP value for each option. Numbered options take their own
    number, so YAML's `shop_slots: 4` means 4 and not the fifth option:
    AP reads an int that's a value as that value. A word beside numbers
    takes its place among the words, below every number."""
    ids = [option["id"] for option in entry["options"]]
    numbers = [int(id_) for id_ in ids if id_.isdigit()]
    if not numbers:
        return list(range(len(ids)))
    words = iter(range(len(ids) - len(numbers)))
    values = [int(id_) if id_.isdigit() else next(words) for id_ in ids]
    assert len(set(values)) == len(values), f"{entry['id']}: a word takes a number's value"
    return values


def option_class(entry: dict) -> type:
    body = {"__doc__": entry["description"], "display_name": entry["label"], "__module__": __name__}
    if entry["kind"] == "toggle":
        base = DefaultOnToggle if entry["default"] else Toggle
    elif entry["kind"] == "number":
        base = Range
        body.update(range_start=entry["min"], range_end=entry["max"], default=entry["default"])
    elif entry["kind"] == "goal":
        # Read once its gate is known to wait on it (`goals.asked`).
        base = FreeText
        body["default"] = entry["default"]
    elif entry["kind"] == "set":
        base = OptionSet
        labels = {option["id"]: option["label"] for option in entry["options"]}
        body["valid_keys"] = frozenset(labels.values())
        body["default"] = frozenset(labels[id_] for id_ in entry["default"])
    else:
        base = Choice
        ids = [option["id"] for option in entry["options"]]
        values = choice_values(entry)
        # Each option's AP name, from the export (`ap::option_name`).
        body.update({f"option_{option['name']}": n for option, n in zip(entry["options"], values)})
        body["default"] = values[ids.index(entry["default"])]
        # A choice that was a toggle still takes a YAML's true and false.
        body.update({f"alias_{word}": body[f"option_{name}"] for word, name in entry.get("toggle", {}).items()})
    name = "".join(part.title() for part in entry["id"].split("-"))
    cls = types.new_class(name, (base,), exec_body=lambda ns: ns.update(body))
    globals()[name] = cls
    return cls


def setting_values(entry: dict, option) -> dict[str, bool | int | str]:
    """The option as our settings JSON holds it: a set as one toggle for
    each setting it lists. A number off its step is snapped when read."""
    if entry["kind"] == "toggle":
        return {entry["id"]: bool(option.value)}
    if entry["kind"] == "number":
        return {entry["id"]: int(option.value)}
    if entry["kind"] == "goal":
        return {entry["id"]: option.value}
    if entry["kind"] == "set":
        return {o["id"]: o["label"] in option.value for o in entry["options"]}
    at = choice_values(entry).index(option.value)
    return {entry["id"]: entry["options"][at]["id"]}


ZnxOptions = make_dataclass(
    "ZnxOptions",
    [(attr(entry["id"]), option_class(entry)) for entry in OPTIONS]
    + [("start_inventory_from_pool", StartInventoryPool), ("death_link", DeathLink)],
    bases=(PerGameCommonOptions,),
)
ZnxOptions.__module__ = __name__
