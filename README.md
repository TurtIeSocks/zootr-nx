# zootr-nx

A randomizer for The Legend of Zelda: Ocarina of Time on Nintendo Switch 2.
It reads your own copy of the game, moves items to new places, and writes
the result as a mod.

![The Playthroughs page, with the run to continue on top and the rest by state](assets/playthroughs.png)

## Read this first

- No piracy. zootr-nx contains no game files, code, text, art or audio. You
  need your own legally obtained copy of the game, dumped from your own
  console. zootr reads your dump at runtime and never distributes anything
  from it.
- No help getting the game. The project doesn't provide, link to or
  support obtaining game files or dumps, and won't answer questions about
  them. Issues and discussions asking for them get closed.
- Not affiliated with or endorsed by Nintendo or the Ocarina of Time
  Randomizer project.
  Nintendo, Nintendo Switch 2, The Legend of Zelda and Ocarina of Time are
  trademarks of Nintendo. All trademarks belong to their owners.

## Playthroughs

Each seed lives in a playthrough with its own settings, save and tracker.
Continue picks up the last one you played. A playthrough's settings stay
open until you first play it, then lock.

![A started playthrough: its progress, latest finds and locked settings](assets/run.png)

New playthroughs start from your defaults, a favorite, another playthrough
or an Archipelago slot file.

![The New playthrough dialog](assets/new-playthrough.png)

## Shuffle more than chests

Songs, NPC gifts, Business Scrubs, shops, cows, the fishing pond's fish,
Gold Skulltulas, dungeon rewards, boss hearts, even pots, crates, rocks,
grass and beehives. The rupees and Recovery Hearts lying around, the
adult trade quest, the Master Sword and silver rupees can be checks too.
Small keys come one at a time or as one ring per dungeon, and boss keys
can land anywhere.

Every check has a hand-written name, and a chest's size and look can match
what it holds. Glitchless logic makes sure every seed can be beaten, and a
share code passes a seed and its settings to a friend.

![The Shuffles page](assets/shuffles.png)

## Play a multiworld

zootr-nx is an Archipelago game. Joining a friend's multiworld takes the
file they send you: drop it on New playthrough and connect. What your
friends find for Link reaches him in game, with the sender named on
screen: "Longshot from Saria". Hosting one takes Archipelago and
`znx.apworld`, and the [setup guide](ap/znx/docs/setup_en.md) walks
through both.

![An Archipelago playthrough connected to its room, with items coming in from another world](assets/archipelago.png)

## Pin items to checks

Plando puts the items you choose at the checks you choose, and the shuffle
fills in the rest around them. Save a set of pins under a name to use it
again.

![The Plando page, with five items pinned](assets/plando.png)

## Custom models

A song placed in the world shows its own medallion, in the song's color
with its icon on the face, where the game would show a rupee. Keys take
their dungeon's color, so a key found far from home says where it belongs.
zootr builds each model from your dump when it writes a seed.

## Enhancements

Comfort skips the cutscenes and tutorials, opens every chest the quick way,
and keeps Navi quiet unless you ask her. Time Savers win each minigame's
prize on the first try. Gameplay speeds Link up in the Bunny Hood and
brings out the night Gold Skulltulas by day. Resource Drops adds Bombchus to
what pots and grass drop, and makes them come back each time Link enters an
area. Resource Pool sets how much ammo a randomizer's checks give.
Both Ages, under Logic & Access, lets either Link use each item, one toggle
per item, and logic follows it.

![The Enhancements page](assets/enhancements.png)

## Mods

Mods get a page of their own, laid out as a load order: your colors and
audio on top, then the seed, then each mod, then the game. Switch a mod
off without removing it, and see which kinds of files it changes.

![The Mods page, with three mods and one switched off](assets/mods.png)

## Cosmetics

Colors recolors Link's tunics, his gear, masks and bags, Epona, Navi, sword slashes, the sky and the HUD. Pick a color,
draw one at random, or keep the game's.

![The Colors page, with the Kokiri Tunic recolored](assets/colors.png)

Audio shuffles the music within each pool (area, battle, event, fanfare,
ocarina), Link's voice and the NPCs' voices. Any track can keep its own
song or take one you pick. Both save as named sets.

![The Audio page, with the music shuffled](assets/audio.png)

## A spoiler that shows its working

Spheres lay out what Link can reach after each find. Pick a check and what
it needs glows gold, and what it opens up glows blue. Way of the Hero stars
everything Link can't finish without. A playthrough's spoiler stays hidden
until you reveal it, so a glance doesn't spoil the run.

![The spoiler's spheres, with the Megaton Hammer picked and what it needs in gold](assets/spoiler.png)

## Track the run

The checks list reads the running game and ticks each check off as Link
gets it, with nothing to click. What a check holds stays hidden until you
click it. Filter it by area or name, and leave yourself a note on any
check.

![The checks list, filtered to Kokiri Forest, with a note on one check](assets/checks.png)

The item tracker fills in as Link picks things up, and pops out into its
own window for OBS. It draws zootr-nx's own icons, or the game's from your
dump if you turn that on. Both read the playthrough's save while the game
is closed. Timeline lays out each check and area in the order Link got
there.

![The item tracker, part way through a run](assets/item-tracker.png)

## Edit a save

The Save Editor changes a playthrough's save. Click an item to step it up
a tier, set hearts and rupees, or change any flag by name. Close the game
that plays it first. The old save stays beside the new one as a backup.

![The Save Editor's items](assets/save-editor.png)

## Get started

1. Download the app for your system:
   - macOS (Apple silicon): [zootr-nx-macos-arm64.dmg](https://github.com/TurtIeSocks/zootr-nx/releases/latest/download/zootr-nx-macos-arm64.dmg)
   - Windows: [zootr-nx-windows-x86_64-setup.exe](https://github.com/TurtIeSocks/zootr-nx/releases/latest/download/zootr-nx-windows-x86_64-setup.exe)
   - Linux: [zootr-nx-linux-x86_64.AppImage](https://github.com/TurtIeSocks/zootr-nx/releases/latest/download/zootr-nx-linux-x86_64.AppImage),
     or the `.deb` or `.rpm` from the
     [Releases page](https://github.com/TurtIeSocks/zootr-nx/releases/latest)
   - For what's on `main`, the
     [nightly](https://github.com/TurtIeSocks/zootr-nx/releases/tag/nightly)
     is built from it every night. It updates only to newer nightlies, and
     may break.
2. Follow the first launch's three steps: your game, where you play it,
   and your first playthrough. Point it at your own dump of the game,
   version 1.0.0 or 1.1.1, then pick the folder of the app you play on.
   zootr fills in the target from it and checks the setup in plain words.
3. Press Play.

![The first launch's second step, with every check of the target passing](assets/setup.png)

From then on the app tells you when a new release is out, and installs it
when you click Install & restart.

Targets can be checked again any time, and each one can pin the game
version it runs.

![The Targets page, with a target's check results](assets/targets.png)

The [guide](GUIDE.md) covers every feature, setting and target field, and
the CLI.

## Status

Early. Expect seeds that break and settings that change.

- zootr has only been tested with the 1.0.0 and 1.1.1 versions of the game.
- macOS is the main platform. Windows and Linux builds exist but are barely
  tested.
- Live tracking, Timeline and the Archipelago client read the running
  game. That needs a target zootr can read the running game from, such as
  one with a `bridge`, a control socket it opens for zootr.
- A setting the app marks Untested hasn't been played through yet.
- The logic is still primitive and needs more testing. A seed can still
  ask for something Link can't reach.

## Use the game's data in your own project

`oot-api` is the Rust library under all of this: the game's names, items,
maps, flows and saves, read from your own dump, and the randomizer's checks.

```toml
[dependencies]
oot-api = { git = "https://github.com/TurtIeSocks/zootr-nx" }
```

```rust
use oot_api::known::{item, map};
use oot_api::progress::Run;
use oot_api::{Check, game, items, placed};

let cow = Check::from_name("KF Links House Cow"); // needs no dump

let romfs = game::prepare("mine/oot.nup".as_ref(), None, &Run::silent())?;
let bomb = items::get(&romfs, item::BOMB)?;
let forest = placed::placements_in(&romfs, map::KOKIRI_FOREST_CHILD)?;
```

[`examples/outside`](examples/outside) is a whole project that does this. Name
your dump in its `.cargo/config.toml` and your editor completes every item, map
and flag the game has. `cargo doc -p oot-api --open` has the rest.

The checks' names are stable. The game's names follow the game, and what a
function takes can still change.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) has how to build from source and the
rules for pull requests.

## Licence

GPL-3.0 or later. See `LICENSE`. Releases up to v0.23.0, and the
nightlies before this change, were MIT and stay so.

Two folders keep their own MIT licence:

- `ap/znx/`, the Archipelago world, so it can go wherever Archipelago's
  MIT code goes (`ap/znx/LICENSE`).
- `crates/zbic/`, the decoding half of ruzstd, under ruzstd's licence
  (`crates/zbic/LICENSE`).
