# oot-api

The game as Rust, made from your own dump: its names, items, maps, flows and
saves, and the randomizer's checks.

```rust,no_run
use oot_api::known::{item, map};
use oot_api::{Check, Game};

fn main() -> anyhow::Result<()> {
    // No dump needed.
    let cow = Check::KFLinksHouseCow;
    assert_eq!(cow.item(), Some(item::BOTTLE_MILK));
    assert_eq!(cow.maps(), [map::KOKIRI_FOREST_ADULT]);

    // The rest reads yours.
    let game = Game::open("mine/oot.nup")?;
    let forest = game.map(map::KOKIRI_FOREST_CHILD)?;
    println!("{} places {} actors", forest.name(), forest.placements().len());
    Ok(())
}
```

## Set it up

1. Add it to your `Cargo.toml`:

   ```toml
   [dependencies]
   anyhow = "1"
   oot-api = { git = "https://github.com/TurtIeSocks/zootr-nx" }
   ```

2. Say where your dump is in your project's `.cargo/config.toml`. It's a `.nup`
   with the 1.1.1 update, or a folder with one as `oot.nup`:

   ```toml
   [env]
   OOT_DUMP = { value = "mine/oot.nup", relative = true }
   ```

3. Build. Your editor now completes the game's items, maps, actors and flags.

That path is only for the build. Your program opens its dump itself, with
`Game::open`. The first time, that extracts about 640 MB into your cache folder.

It's GPL-3.0-or-later, so a program you give out with it has to be too.

## What to use

| To | Use | Dump | Example |
|---|---|---|---|
| Find a check by name, item, map or area | `Check` | no | [`checks.rs`] |
| Look up an item | `Game::item`, `Game::items` | yes | [`main.rs`] |
| See what a map places, and where | `Game::map` | yes | [`placed.rs`] |
| Read a talk, a gift or a cutscene | `Game::flow` | yes | [`flow.rs`] |
| Change one and write a mod | `Rewrites`, `ModBuilder` | yes | [`flow.rs`] |
| Read a save, or compare two | `savefile` | yes | [`save.rs`] |

The examples are one small project, [`examples/outside`]. From its folder:

```sh
cargo run --bin checks
cargo run --bin placed -- /path/to/oot.nup
```

[`checks.rs`]: https://github.com/TurtIeSocks/zootr-nx/blob/main/examples/outside/src/bin/checks.rs
[`main.rs`]: https://github.com/TurtIeSocks/zootr-nx/blob/main/examples/outside/src/main.rs
[`placed.rs`]: https://github.com/TurtIeSocks/zootr-nx/blob/main/examples/outside/src/bin/placed.rs
[`flow.rs`]: https://github.com/TurtIeSocks/zootr-nx/blob/main/examples/outside/src/bin/flow.rs
[`save.rs`]: https://github.com/TurtIeSocks/zootr-nx/blob/main/examples/outside/src/bin/save.rs
[`examples/outside`]: https://github.com/TurtIeSocks/zootr-nx/tree/main/examples/outside

## Checks

A check is a `Check`, and answers with no dump:

```rust
use oot_api::known::{item, map};
use oot_api::{Area, Check};

let cow = Check::KFLinksHouseCow;
assert_eq!(cow.name(), "KF Links House Cow");
assert_eq!(cow.area(), Area::KokiriForest);
assert_eq!(Check::from_name("KF Links House Cow"), Some(cow));

// Every check that holds one item, or stands on one map.
let hearts = Check::ALL.iter().filter(|c| c.item() == Some(item::OBJ_HEART_CONTAINER));
assert_eq!(hearts.count(), 8);
let forest = Check::ALL.iter().filter(|c| c.maps().contains(&map::KOKIRI_FOREST_CHILD));
assert!(forest.count() > 100);
```

- `item()` is what the vanilla game has there. It's `None` for a random drop, a
  fish, a bottle's refill, a silver rupee and a check that holds nothing, and
  doesn't say which. What a seed puts there is in its spoiler log.
- With no dump open you can compare an item, but not print its name: see
  [Names](#names).
- `maps()` is each map it's on. One that's there for both ages can have more than
  one.
- `Check::from_hash` takes the `hash` of a placement on a map. A shop's slot, a
  scrub or a cow can be placed more than once, and only one of those is found.

## Maps and items

```rust,no_run
use oot_api::known::{item, map};
use oot_api::{Check, Era, Game};

fn look(game: &Game) -> anyhow::Result<()> {
    if let Some(bomb) = game.item(item::BOMB)? {
        println!("{} is {}", bomb.item, bomb.category());
    }
    for placed in game.map(map::KOKIRI_FOREST_CHILD)?.placements() {
        let check = placed.hash.and_then(Check::from_hash);
        println!("{} at {:?}: {check:?}", placed.name, placed.pose.at);
    }
    // An exit is for one age.
    for exit in game.exits()?.iter().filter(|e| e.era == Era::Child) {
        println!("{} leads to {}", exit.from, exit.to);
    }
    Ok(())
}
```

A map that isn't in the game opens too, and places nothing. An exit with a
`presence` is only there while that flag says so.

## Write a mod

A flow is what the game runs for a talk, a gift or a cutscene. Print one to see
its events by number, then edit it:

```rust,no_run
use oot_api::flows::{self, Rewrites};
use oot_api::known::flow;
use oot_api::{Game, ModBuilder};

fn write(game: &Game) -> anyhow::Result<()> {
    if let Some(gift) = game.flow(flow::GET_STONE_OF_FIRE)? {
        println!("{}", flows::render(&gift));
    }

    // What led to event 2 now goes on to what followed it.
    let mut edits = Rewrites::new(game);
    edits.edit(flow::GET_STONE_OF_FIRE, |gift| flows::step_over(gift, 2))?;

    let mut out = ModBuilder::new(game, "my-mod".as_ref())?;
    for (path, bytes) in edits.iter() {
        out.write(path, bytes)?;
    }
    out.finish()?;

    // The game as the mod leaves it.
    let modded = game.layered(vec!["my-mod/romfs".into()]);
    flows::load(&modded, flow::GET_STONE_OF_FIRE)?;
    Ok(())
}
```

- `step_over` takes an action or a call. More edits are in `flows`.
- Some names in `known::flow` are only rows of the game's event table. Opening
  one of those is an error, "No such file".
- `finish` replaces all of `my-mod`. `ModBuilder::new` refuses a folder with
  anything in it that no `ModBuilder` made.
- `ModBuilder::write` takes a file of the game's by its path in the romfs. A new
  file is `add`, and one the game keeps no size for, like music, `add_unlisted`.
- Nothing here checks that the game still plays. Try a mod before you share it.

## Read a save

```rust,no_run
use std::path::Path;

use oot_api::gamedata::GameData;
use oot_api::{Game, savefile};

fn compare(game: &Game, before: &Path, after: &Path) -> anyhow::Result<()> {
    // A save holds hashes. This finds the names for them in the dump.
    let table = GameData::named(game)?;
    let (before, after) = (savefile::load(before)?, savefile::load(after)?);
    // The closure picks which entries to compare.
    for change in savefile::diff(&table, &before, &after, |_| true) {
        println!("{}: {}", change.name, change.change);
    }
    Ok(())
}
```

Many values have no name in the game's files. Those show as a hash,
`#44906fde`, and a flag of one placement as that placement's number.

A quest's steps are consts: `SageOfSpirit::Step02.reached(saved)` says whether a
save that holds `saved` for that quest is at that step or past it.

## Names

`item::BOMB` is the game's own name for the bomb, kept as a hash. So comparing
two names needs no dump, but reading one does:

| | Before `Game::open` | After |
|---|---|---|
| `a == b` | works | works |
| `{:?}` | its hash | its text |
| `{}` | panics | its text |

The names come from the first dump a program opens, even if it opens more.

## Build with no dump

For a CI machine or a contributor without one. Such a build knows the names this
library uses itself, and those in your project's `oot.lock`. To write that file,
with your dump's full path:

```sh
git clone https://github.com/TurtIeSocks/zootr-nx
cd zootr-nx
OOT_DUMP=/path/to/oot.nup cargo run -p zootr-cli -- api lock --project /path/to/your/project
```

Commit it, and name it in your `.cargo/config.toml`:

```toml
[env]
OOT_DUMP = { value = "mine/oot.nup", relative = true }
OOT_LOCK = { value = "oot.lock", relative = true }
```

Then build with `OOT_DUMP` empty, which wins over the config:

```sh
OOT_DUMP= cargo build
```

- With a dump, `oot.lock` isn't read.
- Write it again after using a new name or quest step. Without that, a build with
  no dump can't find it, and the compiler may offer another item in its place.
- It finds names as they're written, `item::BOMB`. Don't import them with `*` or
  rename them with `as`.

## Read the rest

`cargo doc -p oot-api --open`, from your project, has every type and function.
Each check there links to the item it holds and to its maps. With your dump set,
the search finds a name by the game's own spelling too.

The checks' names, the game's in `known` and what a function takes can all still
change, so pin a commit with `rev = "..."`.
