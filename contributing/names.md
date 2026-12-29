# Naming game things in code

The game's names are the game's, so none is written as text here. Code names a
thing through a typed const, commit messages say it in words, and the build
makes the consts from your dump. A made-up name in a test marks one part with
`Fake` (`FakeHill_Child`), or is one like `Item_A`.

`make guard` scans the checkout for names written as text. CI runs it too.

`zootr` below is `cargo run -q -p zootr-cli --`.

## Where the names come from

- The build makes `known::actor`, `area`, `entry`, `flag`, `flow`, `item`,
  `map`, `module` and `scene` from the dump. Every name the game has is there
  already, so none is a line to add. Hover shows the game's own.
- After using a new one, or dropping the last use of one, run `zootr api lock`
  and commit `crates/zootr-game/names.lock`. A machine with no dump builds from
  that file. In a conflict, take either side and run it again. With no dump,
  keep the lines of both sides: the command then only drops names no longer
  used.
- `OOT_DUMP=` (empty) before a cargo command builds as CI does, with no dump.
- A const is spelled as the game's name is, `_` where its case changes, with
  `Item_` dropped in `item` and `Dm_` in `scene` (`DEMO_` elsewhere).
- Write the const's module out (`item::BOMB`). Never `use known::item::*` or
  `item as i`: the lock couldn't tell what's used.
- A name the build has no const for (its file isn't read, or it's spelled like
  another of its list) is a line in `crates/zootr-game/names.toml`.
- `field`, `texture`, `menu`, `pane` and `drop_table` are kept by hand in
  `crates/zootr-game/src/known/`. `zootr probe hash NAME` prints the `n!(0x…)`
  to paste. The test `a_field_fits_no_list` says when a `field` name belongs in
  a list instead.

## Which type for what

Text becomes a typed name once, where it's read. There's no `.into()`. Pass and
keep the type after that, never its text: `item: &ItemName` where one is asked
for, `item: ItemName` in a struct. Text stays where it's shown, typed, saved or
sent to the app, and in rule files.

| A | Is in | Typed | Made from text by |
|---|---|---|---|
| Map | `known::map` | `MapName` | `MapName::of(text)` |
| Area, the name a place's maps share | `known::area` | `AreaName` | `AreaName::of(text)` |
| Row of the game's item table, ours included | `known::item` | `ItemName` | `ItemName::of(text)` |
| Any other actor: a person, an enemy, a chest | `known::actor` | `ActorName` | |
| Entry of the saved data: a flag, a count | `known::flag` | `FlagName` | |
| Event flow, or a row of its event table | `known::flow` | `FlowName` | |
| Cutscene | `known::scene` | `FlowName` | |
| Entry point, or what an event does | `known::entry` | `EntryName` | |
| Logic module, a graph the game runs | `known::module` | `ModuleName` | Never |
| Parameter, struct member, node, quest or text line | `known::field` | `Name` | |

- A dungeon's one map has its area's name, so it's in both lists and the code
  says which it means (`Dungeon::area()`).
- Two functions give a map's area: `entrances::shared_area(map)` by its name,
  `placed::area_of(romfs, map)` by the folder the dump keeps it in. What else a
  map's files hold is asked of the map opened once: `Map::open(romfs, map)?`,
  then `placements()`, `rooms()`, `linked(..)`, `folder()`.
- In a constant a map or an area reads as a `Name` through `.name()`. A
  function that takes any name takes `&Name`.
- An item placed or shown as an object is `item::X.actor()`, a person's own
  flow `actor::X.flow()`, a flow named for a map `map::X.flow()`.
- A call is `(&FlowName, &EntryName)`, an event's pair `(&ActorName,
  &EntryName)`. An entry point with its event's name is `flow::X.entry()`, one
  with its flag's name `flag::X.entry()`.
- Items, maps and areas sort by their text, and a seed's order depends on it.

## Checks, placements and quest steps

- A check goes by its name, `Check::KFLinksHouseCow` for `KF Links House Cow`.
  The names come from the `checks.toml` files.
- Any other placement goes by its name in `crates/oot-api/placements.toml`,
  `Placement::GohmaBox`. A new one is a line there: area first, no game name,
  then its hash.
- A bare hash fails a test, which names its line.
- A `Check` knows its vanilla item and its maps with no dump (`.item()`,
  `.maps()`), from `crates/oot-api/checks.lock`. After adding or removing a
  check, or changing its item or place, run `zootr api lock` and commit it.
- A quest step comes from `oot-api`, `DoorOfTime::Step02`. A new one needs
  `zootr api lock` too (`oot-api.lock`).

## Our own words

Each is a row in a table, with its word or id written out. Saved seeds hold the
word, so a renamed variant keeps it. What a person types stays text, and so does
rule text.

| A | Goes by | In |
|---|---|---|
| Boss, story event, place the rules name | `Beat::Morpha.id()`, `Event::MetZelda.id()`, `Place::MarketChild.name()` | `zootr-ids`, `vocab.rs` |
| Item a rule asks for or a new game starts with | `Item::Hookshot` | `zootr-ids`, `vocab.rs` |
| Word of `abilities.toml` | `Ability::StunScrub` | `oot-api`, made from the file |
| Folder of the logic data | `Area::SpiritTemple` | `oot-api`, made from the folders |
| Dungeon | `Dungeon::ForestTemple` | `zootr-ids`, `dungeon.rs` |
| Whatever counts small keys | `KeyPlace` | `keys/place.rs` |
| Setting, preset or skip | `Setting::NpcGifts`, `Setting::Skip(Skip::Kokiri)` | `zootr-ids`, `settings/ids.rs` |
| Value a setting picks from | `DungeonKeys::Rings` | Its enum's `picks!` table |

- An `Item`'s `held()` is the actor Link holds, its `slot()` the one on the
  inventory screen, each an `Option`. A test holds some with
  `rules::holding(&[Item::Hookshot])`.
- An `Ability` isn't an `Item` (`Ability::Bow` asks the age too), nor an `Area`
  a `Place`.
- Never find a dungeon by its place in a table. Door ids stay text.
- A seed's settings are a `Settings`, asked by `Setting`
  (`settings.get(Setting::Chests)`). It keeps an id it doesn't know and saves it
  back.
- A new game holds each toggle once, in `on`:
  `new_game.on.has(Setting::Pots)`. Never give a toggle a field of its own.
- `DungeonKeys::Rings.at()` is the setting at that value,
  `At::Off(Setting::ShuffleLift)` a toggle that's off.

## The running game

- Code that reads or writes a saved entry's value goes by its row in `saved`
  (`crates/zootr-hook/src/saved.rs`, `zootr_game::saved` on the host):
  `saved::RUPEES`, a `Saved<Int>`, never its number. The game's own go in
  `saved!` by id, what a seed adds in `ours!` by name. The live tools read one
  as its own type (`dev.read(saved::RUPEES)` is an `i32`), a save file with
  `savefile::read(save, saved::X)`. Code that names the entry in a flow, a map
  or a rule keeps `flag::X`.
- A field of a struct in the running game goes by its row in `layout`
  (`crates/zootr-hook/src/layout/`): `Actor::POSITION`, never `+ 0x31c`. The
  hook, the live tools and the hook's unicorn tests all read it there.
- A function of the game's says what it takes and returns in its row in
  `build/funcs.rs`, and a manager's slot what it points at in
  `build/globals.rs`. Never write a `type Send = unsafe extern "C" fn(…)` where
  it's called. A rewrite takes its functions (`.of(main)`) in the order the old
  code did: another order moves the patch's bytes.
