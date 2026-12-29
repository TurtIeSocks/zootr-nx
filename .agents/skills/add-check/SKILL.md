---
name: add-check
description: Add a check, or change what one needs. Use when a place the player can get an item from isn't a check yet, when a check is named or placed wrong, or when logic asks too much or too little for one, down to a one-line rule fix.
---

# Add or fix a check

Read `contributing/logic.md` and `contributing/names.md` first, and
`contributing/game-design.md` for a new check. `zootr` below is
`cargo run -q -p zootr-cli --`.

## 1. See what's there

- `zootr logic why "NAME"` prints a check's way and its need, with each step.
- `zootr logic show PLACE` prints a place in words, `PLACE` being its folder
  under `crates/zootr-logic/data/areas/`.
- `rg 'NAME' crates/zootr-logic/data` finds its entries.

A check's entries can be in more than one file:

| File | Holds |
|---|---|
| `PLACE/checks.toml` | The check's name, and a rule for one no room has |
| `PLACE/room-*/checks.drawn.toml`, `PLACE/map-*/…` | Which part of the room it's in, and what it needs there |
| `*/links.drawn.toml`, `links.toml` | What the way there asks |
| `*.derived.toml` | Worked out from the game: never edited |

Put a need where it's true. What the way in asks goes on the link, so every
check past it follows. Only what this one check asks goes on the check.

Done when you can say which entry is wrong or missing.

## 2. Know the need

Have something behind it before you write it: played, the game's data (the
`ask-the-game` skill) or a guide's line. If all you have is a guess, write
`guess = true` beside it and say so in the pull request.

In a room's file, `evidence = ["…"]` takes that mark's place: what backs the
need, and the command, play or guide line that shows it. Deleting the mark alone
confirms nothing: an entry with no evidence still counts as a guess.

It's confirmed when every way the need allows is backed for this spot, not
only for its kind: a word such as `break-rock` says yes to bombs, fire and
lifting alike, and water, a ledge or a wall can rule one out. While one is in
doubt it stays a guess, and the pull request says which.

Write the need in ability words from
`crates/zootr-logic/data/player/abilities.toml`. A missing word is a new line
there, not a rule spelled out at each check.

## 3. Write it

**A fix**: edit the entry, or let the tool do it and check it loads:
`zootr logic set HASH --needs "…"` for a rule in `checks.toml`,
`zootr logic room-set`, with its `--evidence`, for one in a room.

**A new check of a kind the game already shuffles** (one more pot, one more
chest): its `[[check]]` with its `hash` and `name` in the place's `checks.toml`,
and its entry in its room. `zootr logic missing` lists each check no room has,
and `--write` gives each an entry marked as a guess.

**A new kind of check** is a feature: agree its design in an issue first. It
needs a holder in `crates/zootr-logic/src/holders/`, a setting (the
`add-setting` skill), and a way to give any item and show it right. Read how a
kind like it does it, end to end, before you start.

A check nobody can ever reach says `impossible = "reason"`.

## 4. Bring the made files up to date

These need a dump. Without one, name the ones left to run in the pull request.

| You changed | Run |
|---|---|
| A check's name, item or place, or added one | `zootr api lock` |
| An ability word | `make schema` |
| Where the Lens or a tunic is asked | `make tricks` |

## 5. Test

`make test-logic`, then `cargo test -p zootr-cli --test suite -- worlds::`.
Both need a dump to say anything about the real world. `zootr logic why` again,
and read the way it prints as a player would walk it.

Done when the tests pass, `why` prints what you meant, and the check can be
reached or says why it's impossible. In the pull request, name each need you
changed, before and after, and what backs it.
