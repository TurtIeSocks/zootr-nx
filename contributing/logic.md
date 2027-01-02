# Logic rules

A rule says what Link needs for a check, an exit or an event. The words it uses
are in `crates/zootr-logic/data/player/abilities.toml`, and each place's rules
are in its folder under `crates/zootr-logic/data/areas/`. A room's
`*.drawn.toml` files hold its links, spots and checks, and `guess = true` marks
an entry nobody has confirmed, and `evidence` says what backs one that is. The
skill `.agents/skills/add-check/SKILL.md` walks through adding or fixing one.

## Items, not ages

- Age lives in the ability words (`bow = "adult and item:bow"`), so letting both
  ages use a weapon is a change to that word alone. A rule asks for the word.
- A rule names `adult` or `child` only where a place is truly closed to the
  other age: a child crawlspace, a bean plant's ride, an area or event only one
  age's map has. Never to restate a weapon's age.
- A check placed in one age's map takes that age from its map, plus its tool's
  word. Don't special-case it by age in code.

## A check nobody can reach

A check no age can get on a seed keeps its vanilla item and leaves the shuffle
and the tracker, but only once its `[[check]]` in its place's `checks.toml` says
`impossible = "reason"`. A setting that opens it brings it back with no code
change. An unreachable check without that line is a gap in the logic to fix.

## Gaps, the Lens and the tunics

- Guides name only the easiest way across. A gap one crosses with a jump asks
  `jump or hover-boots`, unless the far side stands higher than Link can grab
  from the Hover Boots.
- The Lens and the tunics have a toggle for each place
  (`crates/zootr-ids/src/settings/tricks.rs`). Write the bare word (`lens`,
  `goron-tunic`, `zora-tunic`): the loader scopes it to the place of its file.
  Write `word:place` only in an ability or in another place's files. A place
  that newly asks one needs a row in that table first, or the load refuses it.

## The Water Temple's levels

A check only one water level lets Link take stands in a part of its own, and
the link to that part asks the level (`water:low`). In the check's own rule the
level splits its part for every other check there too, and with keys kept
inside each of them asks for more.

## What backs a rule

Say in the pull request how you know: played, read from the game's data (name
the command), or a guide's line. Played beats the rest.
