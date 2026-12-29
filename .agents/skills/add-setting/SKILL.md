---
name: add-setting
description: Add, rename or remove a setting, preset or skip. Use for any new option a player picks, a new value of one that exists, or a change to a setting's default or meaning.
---

# Add a setting

Read `contributing/game-design.md` and `contributing/names.md` first. Two rules
decide the shape of all of it: off plays the game as vanilla does, and a setting
changes the seed's data, never the hook patch.

`zootr` below is `cargo run -q -p zootr-cli --`. If logic asks for anything new,
read `contributing/logic.md` too.

## 1. Name it

- Its id is a row in `crates/zootr-ids/src/settings/ids.rs`, with the word
  written out. Saved seeds, favorites and share codes hold that word for good.
- A toggle defaults to off. Word it so that off is vanilla.
- One that picks from several values has an enum with a `picks!` table, its
  words written out too. Look at `OpenForest`.
- Its label names the thing and says nothing of shuffling it. Its description
  says what the player gets, and what off means when that isn't plain.

## 2. Describe it

Its definition goes in the file of `crates/zootr-ids/src/settings/schema/` its
panel is in, as `toggle(…)` or `choice(…)`, with the section it shows in from
`layout.rs`. The app and the command line draw it from there: neither needs a
row of its own.

## 3. Make it do something

| It changes | Where |
|---|---|
| What logic asks | A `setting:ID` in an ability word or a rule |
| What's shuffled, or the pool | `crates/zootr-seed` |
| The game's files | `crates/zootr-edits` |
| What our hook does | A value in the seed's data that the hook reads |

Ask for it with `new_game.on.has(Setting::X)`, never a field of its own. Each
edit runs only while it's on.

## 4. Tell the rest

- `GUIDE.md`: its row, in its section's table.
- The spoiler, when the seed picks something for it: what it picked, by name.
- Archipelago: it goes in `OPTIONS` in
  `crates/zootr-seed/src/ap_seed/options.rs`, or in `LEFT_OUT` with the reason.
  A test fails while it's in neither. One that's offered also joins `all-on` in
  `ap/bench/presets.toml`. Then `make ap-compat`, which refuses until
  `AP_COMPAT` goes up if it has to, and `make ap-export`.
- `make schema`, so rule files can say `setting:ID`.

The three `make` commands need a dump. Without one, name them in the pull
request as left to run: never write what they make by hand.

## 5. Renaming, removing, or a new default

A seed made before the change has to play as it did. Read
`crates/zootr-ids/src/settings/upgrade/`: an old word is mapped to the new one
in `toggles.rs`, and a default that changed takes a new version in `version.rs`.
Write its test beside the ones there.

## 6. Test

`cargo test -p zootr-ids -p zootr-seed -p zootr-ap --lib`, then a test of what
it does with it on and with it off. The off one shows the files come out as they
did before. Then see it in the game, both ways.

Done when on and off are both tested, `GUIDE.md` and Archipelago know it, and
the pull request says what of it was played and what wasn't.
