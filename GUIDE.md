# zootr-nx guide

The full reference: features, settings, targets and the CLI. The
[README](README.md) has the short version.

## What you need

- Your own dump of the game with the 1.1.1 update, as a `.nup` file or a
  folder of its extracted romfs. zootr extracts the files it reads into a
  cache on first use.
- Somewhere to play it that loads a mod's `romfs` folder over the game's.
  zootr calls this a target. You add targets in the app's settings: the app
  to launch, the mod folder to install to, and optionally the save folder
  and settings lines.

On Linux, the `.deb` and `.rpm` add zootr-nx to your apps with its icon.
The AppImage runs from anywhere, but shows its icon only once an AppImage
manager such as Gear Lever adds it to your apps.

The builds aren't signed yet, so macOS and Windows warn the first time:

- macOS says it can't check the app for malicious software. Try to open it
  once, then choose Open Anyway in System Settings, under Privacy &
  Security. The CLI from the `.tar.gz` needs
  `xattr -d com.apple.quarantine zootr` instead.
- Windows SmartScreen says it protected your PC. Choose More info, then
  Run anyway.

## What it does

| Step | What happens |
|---|---|
| Shuffle | Moves items to new places, from chests out to whatever the Shuffles settings add, with glitchless logic so the seed can be beaten |
| Generate | Writes a mod folder with only the game files it changed, a code patch for progressive items, and a spoiler log |
| Install | Writes the mod into each target's mod folder, plus any settings lines the target needs to load it |
| Track | Watches the running game and ticks off checks and items as Link finds them, on a target zootr can read the game from (see `bridge`) |

## Features

### Play

- The Play page has four tabs: Standard, Archipelago, History and
  Favorites.
- Generate a seed from your settings, from a seed number, or from a friend's
  share code, which carries the seed and its settings together. Generate &
  install (⌘↵) installs it, Generate only (⇧⌘↵) just adds it to History,
  and the button shows each step while it runs, with Stop on hover.
- Each seed shows as a row of icons instead of a number.
- Every seed stays in the history with its spoiler, a name and a note, and
  can be installed again. History filters by Standard or Archipelago.
- Favorites keeps setting sets by name. Save your current settings, then
  Use, Update, rename or delete them. Vanilla+ (nothing shuffled, comfort
  enhancements on) and Randomizer (the usual setup) come built in. The
  CLI takes any of them with `--favorite NAME`.
- A bar flags settings you've changed since the installed seed (or from the
  defaults, before the first seed, or the last standard seed while an
  Archipelago slot is installed), lists them, and makes a new seed from
  them.
- Play launches the game through whichever target you pick.

### Archipelago

- Joining a friend's game needs only what the host sends: your `.apznx`
  and the room's server. No Archipelago install.
- Hosting needs Archipelago and `znx.apworld` from the same release. The
  Archipelago tab's Save apworld saves the copy built with your app. The
  [setup guide](ap/znx/docs/setup_en.md) has the steps for both.
- The Play page's Archipelago tab installs your slot from its `.apznx`
  (drop it on the window, or Browse…), with the settings the host
  generated it with.
- Its Room section connects the running game to a room. It sends your
  checks, gives Link what other players find for him, and reports your
  goal. The server and password are kept for each seed, and the room's
  status shows under the installed seed from every tab.
- Its Client log lists what was sent and received, filterable by items or
  room notes.
- An item from another world shows at the top of the screen with its
  sender once Link is in play: "Hookshot from Saria". A big release shows
  3, then a count of the rest.
- A check holding another game's item shows a model colored by its
  Archipelago class, and its get names the player it goes to.
- DeathLink works when your options turn it on.

### Checks

- Every check in the installed seed, by area. It reads the running game
  and ticks each one off as Link gets it, by itself.
- What a check holds shows as hidden until Link gets it. A check marked
  untracked has no flag zootr knows, so it never ticks.
- Filter to every check, those not done, or those you've marked.
- Rename a check, add a note to it, or set it aside as skipped.

### Items

- An item tracker that fills in as Link picks things up, with counts and
  upgrade levels.
- Draws zootr-nx's own icons. zootr-nx ships none of the game's art, so the
  game's icons are an opt-in that builds them from your own dump.
- Each section can move, hide and change width, and the tracker takes any
  background color.
- Pop it out into its own window, sized to the grid, for OBS to capture.

### Save Editor

Changes a save you already have, without starting a new game. It reads the
saves in the target's save folder.

- Slots: each one shows when the game wrote it, Link's hearts, songs, Gold
  Skulltulas and rupees, and his stones and medallions.
- Items: Link's status, then his items laid out like the tracker. A click
  steps an item up a tier, a right click steps it down.
- Flags: every value in the save, grouped by name. Search by name, hash or
  label, filter by type, or show only what differs from a new game
  (Changed) or what you're about to write (Staged).
- Presets: the presets a save can take. Turning one on stages its changes,
  which then show in Flags. Presets that give items or move a quest on
  only work on a new game, so they aren't here.
- Nothing is written until you save. The bar counts your changes and
  Discard drops them.
- Close the game first. zootr won't write while a target is running.
- The old save stays beside the new one as a backup.
- If the game writes the slot after you opened it, zootr says so. Reload
  puts your changes on the new file.

### Live

- A log of the game's values as they change, for working out what a flag
  means. Name a value once and it keeps that name, or mute it for the session.

### Spoiler

- Rounds: what Link can reach at the start, then what each round of finds
  opens up, column by column.
- Way of the Hero: the checks Link can't reach Ganondorf without, starred
  everywhere else too.
- All checks: every check and what it holds, searchable.
- Pick a check to see why it's in its round. What it needs glows gold,
  dashed when it's one option of several, and what it opens up glows blue.
- The installed seed's stays covered, so a glance doesn't spoil the run.
  Reveal it if you're stuck.

### For testing

- Test setup picks where a new game starts and what Link holds. Seeds built
  with one are marked in the history, and setups save by name.
- The dev panel gives items, sets values and teleports Link in the running
  game.

### Everything else

- Light and dark themes, or follow the system.
- Any part of the window that breaks shows what went wrong, with a button to
  copy it for a bug report, and the rest keeps working.
- The sidebar says when a newer release is out, with its notes and a link
  to it. It asks GitHub at launch and every 6 hours. App → Settings turns
  it off.

## Settings

Each page under Randomizer in the app's sidebar, with what every setting does. Every setting starts at the game's own behavior, so a new seed with nothing changed is the game as it is. The Randomizer favorite turns on the usual setup.

### General

| Setting | What it does |
|---|---|
| Menus open | Menu pages skip their guide pop-up the first time they fill, and the challenge tapestry is open from the start |
| Clock runs | Time passes from the start, as it does once Link first walks into Hyrule Field |
| No tutorials | Every guide screen counts as already shown, except the Great Fairy's |
| Chest size | All small makes every chest a small one, which opens without the big chest's long animation. What a chest holds doesn't change |
| Progressive items | Upgrade chests and gifts give the next level Link doesn't have: Hookshot then Longshot, the Goron Bracelet then Silver and Gold Gauntlets, Silver then Gold Scale, Fairy Ocarina then Time, and each bag, quiver and wallet up a size. Business scrubs, cows and the three merchants give the level too, and a scrub's offer names it. Minigame prize chests give the level too, as any chest does, and a Red Rupee in place of arrows, seeds, bombs or Bombchus until Link has what fires them. A shop shelf shows the level Link would get, moves up once he buys one elsewhere, and keeps the level it sold. The spoiler calls each strength level Strength |
| Bombchus | What caps the Bombchus Link holds. The bomb bag's, as in the game. Their own cap of 40, so they open the same checks bombs do without waiting on the bag. Or three Bombchu Bags in the pool, holding 20, 30 and 40. Until Link has what caps them, a check holding Bombchus gives a Red Rupee, as bombs do before the bag |
| Quiet Navi | Navi never stops Link to talk on her own. Hints you ask her for still work |
| Fast fishing | At the fishing pond, a hooked fish tires at once and never gets loose, so it reels straight in |
| Gossip stone hints | Each gossip stone names where an item Link needs is hidden, without the Mask of Truth or any small talk |

### Enhancements

Changes to how Link plays. All start off.

| Setting | What it does |
|---|---|
| Bunny Hood speed | Link runs half again as fast while he wears the Bunny Hood |
| One-handed swords and shields for both ages | Child and adult Link can each wield every one-handed sword and every shield, and logic expects them to. Biggoron's Sword, the Giant's Knife, tunics and boots stay adult Link's, and only he can aim the Mirror Shield at light |

### Logic & access

Its sections are Logic, Win Condition, Area Access and Entrances.

| Setting | What it does |
|---|---|
| Logic | Glitchless places each item where Link can reach it without that item, so a seed can always be beaten. No logic places items anywhere |
| Gerudo Fortress | Normal has Link free all four carpenters. Fast frees all four with the first. Freed starts with them free, the membership card in hand and the valley bridge up. Their thieves still stand, and beating one frees no one twice |
| Met Zelda | Start with Zelda met: her letter in hand, her lullaby learned and Talon and Malon at the ranch. Impa's and Malon's checks come at the start |
| Rainbow bridge | Vanilla raises the bridge once Zelda has given Link the Light Arrows. Six medallions raises it once he holds all six. Open has it standing from the start |
| Ganon's trials | All six, or done: every barrier in Ganon's Castle down from the start |
| Open forest | Mido and the forest exit stop blocking Link, as child or adult |
| Open Kakariko gate | The Death Mountain trail is open from the start |
| Door of Time | Open has the door standing open from the start, so Link can grow up without the stones or the Song of Time. Closed, the default, opens it as in the game |

### Inventory

The Save Editor's item grid and two of its Status fields, on a new game. Click a tile for its next tier and right click for the one before, set a count on its badge, and set the heart containers and rupees. A new game starts with whatever the grid shows. Each item it holds leaves the shuffle, and wherever it was found holds a Blue Rupee instead. Ammo counts swap nothing out. Dungeon keys, maps and compasses aren't offered here: the Dungeon keys setting covers them.

### Shuffles

| Setting | What it does |
|---|---|
| Chests | Each chest is a check. Off, each chest holds what it always does and the other checks shuffle among themselves. A gift that can't give its item by what Link has, like a pot holding a bag upgrade, keeps it too |
| NPC gifts | Heart pieces and items people hand over become checks, from the Skull Kid to Darunia's bracelet. A gift dealt arrows, seeds, bombs or Bombchus gives a Red Rupee until Link has what fires them, as a chest does |
| Songs | Twelve songs become checks, given without the lesson. The Scarecrow's Song stays where it is |
| Freestanding heart pieces | The fourteen heart pieces lying out in the world are checks |
| Cows | Each of the eight cows gives a check once, for Epona's Song. A cow dealt arrows, seeds, bombs or Bombchus gives a Red Rupee until Link has what fires them |
| Fishsanity | Each of the fishing pond's 19 fish is a check at each age, 38 in all: 18 bass and the loach, child and adult. Landing a fish gives its item once, whether Link keeps it or lets it go, and the pond's size prizes pay out as before. Needs the rod rented, and as adult the lake refilled |
| Gold Skulltulas | Each of the 100 Gold Skulltulas drops a check, and a token for each goes in the pool |
| Pots | Each pot placed with a drop is a check. A broken pot may come back when the area reloads, and its item with it |
| Crates | Each wooden crate placed with a drop is a check. Link breaks one by rolling into it |
| Rocks | Each small rock placed with a drop is a check. Link lifts and throws one to break it |
| Beehives | Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down |

### Shops & Merchants

A section of the Shuffles page.

| Setting | What it does |
|---|---|
| Shopsanity | 1 to 8 slots in each of the eight shops sell a check once (Random: each shop rolls 1 to 7), at the price Shop prices sets. A slot dealt arrows, seeds, bombs or Bombchus shows a Red Rupee until Link has what fires them |
| Gate Shop Shields & Tunics | A shop's own Deku Shield, Hylian Shield, Goron Tunic and Zora Tunic stay off sale until Link holds that item from somewhere else. A Shopsanity check slot isn't gated |
| Business scrubs | Which Business Scrubs outside the Dream World sell a check once, at the price Scrub prices sets. One-Time Only: the ones that sell once in the vanilla game, the bag upgrades and the heart pieces. All: every one, and those that sold ammo on repeat sell their one item and leave |
| Merchants | Medigoron's Giant's Knife, the carpet merchant's Bombchus and Granny's Blue Potion are checks. A merchant dealt arrows, seeds, bombs or Bombchus sells a Red Rupee until Link has what fires them |
| Early Granny's Shop | Granny's shop opens from the start. Off, it opens as in the game, once Fado takes the Odd Powder, and logic waits for that |
| Beans | Shuffled, the bean seller's first sale is a check and a pack of ten Magic Beans is in the pool |
| Shop, Scrub and Merchant prices | What each seller's checks ask, each check its own price. Vanilla: the price it asks in the vanilla game. Cheap Balanced: 0 to 95, mostly cheap. Balanced: 5 to 300, mostly cheap. Fixed: one price you pick, up to 1000. Range: anything between two prices you pick. Set By Wallet: a wallet picked by the weight you give each (free, Kokiri, Adult, Giant's), then any price that wallet holds. Affordable drops a rolled price to the lowest of its wallet: 0, 5, 205 or 505. Logic counts the wallet each price needs |
| Shuffle the Beggar | The first bottled bug, fish or Blue Fire Link sells the Beggar (the Market as a child, Kakariko as an adult) also gives a check. Its vanilla item is a Purple Rupee |
| Shuffle the Fisherman's Hat | Handing the fishing pond owner back the hat Link snagged with the rod gives a check, as an adult. Its vanilla item is a Purple Rupee |
| Full Wallets | A new game starts with as many rupees as its wallet holds, and each wallet Link gets arrives full |

### Dungeons

A section of the Shuffles page.

| Setting | What it does |
|---|---|
| Dungeon rewards | The Spiritual Stones and five medallions become checks. Light stays with Rauru |
| Maps and compasses | Each dungeon's map and compass turn up at random checks anywhere, and mark their own dungeon wherever Link finds them |
| Boss heart containers | The heart container each of the eight bosses leaves behind is a check |
| Keys | Start with every dungeon's small keys and boss key, and their 43 chests become checks |
| Fortress keys | Start with the four Gerudo Fortress keys, and the keys the thieves carry become checks |

### Cutscenes

| Setting | What it does |
|---|---|
| Skip all cutscenes | Turns on every skip below. Cutscenes that give an item, set a flag or move Link still play |
| Skip the intro | A new game starts with Link in control |
| Skip Saria's greeting | Link leaves his house without Saria running up |
| Skip Kaepora Gaebora | The owl never stops Link to talk |
| Skip meeting the Great Deku Tree | His mouth is open from the start |
| Skip area intros | Reaching an area for the first time skips its camera pan |
| By area | For each of 27 areas, dungeons and events, skip every cutscene that only plays, changing nothing |

## Targets

A target is where a seed installs and where the game runs from. Each one
has these fields:

| Field | What it is |
|---|---|
| `name` | Shown in the Play picker |
| `app` | What Play opens. Without a `bridge`, its process also tells zootr the game is running |
| `mod_dir` | The mod folder. Install writes `romfs/` and the code patch, `exefs/zootr.pchtxt`, here. The same patch goes in `cheats/` too when a settings line names `{cheats}` |
| `args` | Optional launch arguments. `{game}` becomes your game dump |
| `save_dir` | Optional. The folder holding `slot_00`, `slot_01` and so on |
| `settings_file` | Optional. A `file` and the `lines` to set in it on install, for apps that read the mod path from a settings file |
| `control` | Optional. A file the game reads input lines from, for the play harness. A settings line names it with `{control}` |
| `bridge` | Optional. A control socket the app opens for zootr: a socket path on macOS and Linux, a pipe name on Windows. The tracker, Live log and dev panel read the game through it, and the game counts as running while it answers |
| `env` | Optional. `NAME=VALUE` lines set when Play starts the app. `{bridge}` becomes the socket |

Some apps apply the code patch only when they build the game, not each
time it starts. With one of those, rebuild the game in that app after
installing a seed from a new version of zootr. Seeds from the same version
share one patch, so a new seed on its own needs no rebuild.

In a settings line, `{romfs}` becomes the mod's romfs folder, `{cheats}` its
cheat folder and `{control}` the target's control file. Install replaces
lines with the same key and keeps the rest of the file.

A target is plain JSON, the same as in `config.json`:

```json
{
  "name": "My target",
  "app": "~/Games/target/app",
  "mod_dir": "~/Games/target/mods/zootr",
  "settings_file": { "file": "~/Games/target/env.txt", "lines": ["MODS={romfs}"] },
  "save_dir": "~/Games/target/save"
}
```

Presets are shared in the community, not in this repo. To take one in, use
Import on the app's Targets page and paste it or open its file, or run
`zootr target import FILE` (`-` reads stdin). The app adds it as a new
target for you to check with the Browse buttons, then save. The CLI saves it
straight away. A name already taken gets ` 2`, ` 3` and so on, and a key
zootr doesn't know is an error that names it. A leading `~` is your home
folder. To share your own, use Copy or Download on a target, or
`zootr target export NAME`.
Both write your home folder back as `~`.

## Mods

Folders of files laid out like the game's romfs (a mod's own folder works
too, when its files sit in a `romfs/` inside). Add them in App › Settings ›
Mods, switch each on or off, and drag them into order. On the command line,
pass `shuffle --overlay DIR` once for each, the first on top.

- Higher in the list wins: where two mods change the same file, the higher
  one's goes in. Settings shows each overlap under the lower mod.
- The seed wins over every mod. Item names, hints, maps and the seed's
  other changes stay, so a mod never breaks a seed.
- An archive both sides changed (a pack, a language's text) merges file by
  file, and text line by line: each mod adds what nothing above it
  changed.
- Your Colors and Audio apply on top of the mods: a tunic color paints the
  mod's tunic, a song swap moves the mod's songs. The Colors previews show
  the on mods too, and a palette says which of a mod's files it can't paint
  (`zootr colors preview --overlay DIR` does the same).
- After each seed, the app lists what each mod lost and to whom (the CLI
  prints a `mods:` line each).
- A file at a new path is added, sized from a file like it in the same
  folder of the game.
- A size table (`ResourceSizeTable`) is skipped: the seed writes its own,
  sized for your files too.
- Code patches (`exefs/`) aren't applied, only the mod's files.
- Links, paths outside the folder and files outside any of the game's
  folders are refused.

Name each file as the game does, `.zs` and all: zootr reads it by that name
and writes it into the seed the way the game stores it.

A mod with its own code that changes the − menu's tabs (a co-op mod) can't
share them with the Randomizer tab. Switch off App › Settings › In-Game
Randomizer Tab (`shuffle --no-randomizer-tab`), and seeds leave the tab out
of their code patch: the − menu keeps the game's own tabs. The next seed you
install rebuilds a game that builds patches in, once.

### Swapping a model

`zootr model import` writes a mod folder that puts your glTF's
meshes in place of a model's shapes. Start from the model you're replacing:

```sh
zootr model export MODEL --out base/
```

That writes its skeleton in bind pose, one skinned mesh per shape (named
after it) and each albedo as a PNG. Fit your model to that skeleton in any
3D tool, keeping its bone names, then export a glTF with its `.bin` beside it.

Each mesh needs:

- triangles, with positions, normals and one UV set
- a skin on the base's bones, at most 8 bones a vertex, if the shape it
  replaces is skinned
- at most 65,536 vertices

Then a `map.toml` beside your images says what goes where:

```toml
# Your glTF mesh named MyBody replaces the shape named SHAPE_A.
[[mesh]]
gltf = "MyBody"
shape = "SHAPE_A"

# my_body.png (or .dds), beside the map, becomes a new texture NEW_ALB,
# which the model samples in place of OLD_ALB. NEW_ALB must have as many
# letters as OLD_ALB, and the image OLD_ALB's size.
[[texture]]
image = "my_body.png"
replaces = "OLD_ALB"
as = "NEW_ALB"

# Shader maps that follow the base's UVs, not yours, read a flat copy
# instead, by the last part of their name.
[neutral]
maps = ["Nrm", "Rgh", "AO"]
```

```sh
zootr model import --base MODEL --gltf my.gltf --map map.toml --out my-model/
```

Shapes the map doesn't name are hidden. Add `my-model/` in Settings › Mods
and generate a seed.

## The CLI

The app is also the CLI: run it with arguments and it skips the window. From
a source checkout, run the `zootr` binary:

```sh
cargo run -p zootr-cli -- --game path/to/oot.nup shuffle --help
```

`--game` defaults to the dump set in the app, then `dump/oot.nup`.

| Command | What it does |
|---|---|
| `shuffle` | Generate a seed into a mod folder |
| `extract` | Extract the files zootr reads into the cache and print where |
| `target` | Add a target from a shared preset, or print one to share |
| `save` | Read, compare or edit a save slot by flag name |
| `live` | Print game values as the running game changes them |
| `give`, `set` | Give Link an item (with the game's own grant, needs the dev panel seed) or write one value in the running game |
| `census`, `items`, `flags`, `flag`, `exits`, `spawns`, `cutscenes`, `chest-events`, `effects`, `flow`, `logic`, `probe` | Research: questions about the game's data |
| `selftest` | Round-trip the game's files through the format code |
| `set-drop` | Make one placed actor drop a different item |
| `model` | Export a model to glTF, or import a glTF over one as a mod |

`zootr help <command>` explains each one.
