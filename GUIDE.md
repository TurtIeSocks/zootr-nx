# zootr-nx guide

The full reference: features, settings, targets and the CLI. The
[README](README.md) has the short version.

## What you need

- Your own dump of the game, version 1.0.0 or 1.1.1, as a `.nup` file or a
  folder of its extracted romfs. zootr extracts the files it reads into a
  cache on first use.
- Somewhere to play it that loads a mod's `romfs` folder over the game's.
  zootr calls this a target. The first launch sets one up from the folder
  you pick, and the Targets page adds more.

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
| Shuffle | Moves items to new places, from chests out to whatever Shuffles, Item Pool and Shops add, with glitchless logic so the seed can be beaten |
| Generate | Writes a mod folder with only the game files it changed, a code patch for progressive items, and a spoiler log |
| Install | Writes the mod into the playthrough's target, plus any settings lines the target needs to load it |
| Track | Ticks off checks and items as Link finds them, from the running game on a target zootr can read (see `bridge`), or from the playthrough's save |

## Features

### First launch

- Three steps: Your Game, Where You Play and First Playthrough.
- Where You Play takes the folder of the app you play on, fills in a target
  from what it finds there, and checks it in plain words: each line passes
  or says what's missing.
- Skipping a step is fine. The Playthroughs page says what the setup still
  lacks.

![The first launch's second step](assets/setup.png)

### Playthroughs

- A playthrough is one seed with its own settings, save, tracker, spoiler
  and log. The Playthroughs page groups them: In progress, Ready to play
  and Not generated yet. Continue on top picks up the last one played,
  with a ring for its progress.
- New playthrough starts one from your defaults, a favorite, another
  playthrough or an Archipelago slot file, and picks the target it plays
  on.
- Its Play page goes Settings, Generate, Play. Generate takes a seed
  number or a share code from its menu, and each seed shows as a row of
  icons.
- Settings stay open until you first play. Then they lock, and New
  playthrough with these starts a fresh one from them.
- A started playthrough's page shows where the game stands: checks found,
  songs, dungeon rewards, time played and the latest finds.
- Play installs the seed and launches the game. The save is the
  playthrough's own: zootr lends it to the target's save folder while the
  game runs, and copies it back when the game quits.
- Its menu saves the settings as a favorite, changes the target before the
  first play, opens the save folder, rerolls the seed or deletes the
  playthrough. A reroll starts the save over.
- Rename a playthrough and edit its description on its card.

![A playthrough not generated yet, on its Play page](assets/run-new.png)

### Defaults and favorites

- The pages under Defaults in the sidebar set what new playthroughs start
  from. Playthroughs you already made keep their own.
- Inside a playthrough, the same pages edit that playthrough's settings
  until it starts. A bar counts what changed since its seed, Generate
  Again makes a new one from them, and Reset to This Seed puts them back.
- Favorites keep setting sets by name. Vanilla+ (nothing shuffled, comfort
  enhancements on) and Randomizer (the usual setup) come built in. The CLI
  takes any of them with `--favorite NAME`.

![The New playthrough dialog, starting from your defaults](assets/new-playthrough.png)

### Archipelago

- Joining a friend's game needs only what the host sends: your `.apznx`
  and the room's server. No Archipelago install.
- Drop the `.apznx` on New playthrough's Archipelago slot. The playthrough
  takes the settings the host generated it with, and its slot file can be
  replaced until it starts.
- Hosting needs Archipelago and `znx.apworld` from the same release. Save
  apworld on the playthrough's page saves the copy built with your app.
  The [setup guide](ap/znx/docs/setup_en.md) has the steps for both.
- Its Room section connects the running game to a room. It sends your
  checks, gives Link what other players find for him, and reports your
  goal.
- An item from another world shows at the top of the screen with its
  sender once Link is in play: "Hookshot from Saria". A big release shows
  3, then a count of the rest.
- A check holding another game's item shows a model colored by its
  Archipelago class, and its get names the player it goes to.
- DeathLink works when your options turn it on.

![An Archipelago playthrough's page](assets/archipelago.png)

### Plando

- Pin an item to a check from the table or the map. The shuffle fills in
  the rest around your pins.
- Save a set of pins under a name and load it again from Saved Plandos.

![The Plando page](assets/plando.png)

### Checks

- Every check in the playthrough's seed, by area. It reads the running game
  and ticks each one off as Link gets it, by itself, or reads the save
  while the game is closed.
- What a check holds stays hidden until you click it. A check marked
  untracked has no flag zootr knows, so it never ticks.
- Filter to every check, those not done, or those you've marked.
- Rename a check, add a note to it, or set it aside as skipped. Report a
  bug on a check sends its details along.

![The checks list](assets/checks.png)

### Items

- An item tracker that fills in as Link picks things up, with counts and
  upgrade levels. Missing items show faded, or in a color you pick.
- Draws zootr-nx's own icons. zootr-nx ships none of the game's art, so the
  game's icons are an opt-in that builds them from your own dump.
- Hover a section to move, hide or resize it. The tracker takes any size
  and background color.
- Pop it out into its own window, sized to the grid, for OBS to capture.

![The item tracker](assets/item-tracker.png)

### Map, Timeline and Live

- Map pins the playthrough's checks on the pause map's pictures, read
  from your dump. Follow tracks where Link is, and the map pops out too.
- Timeline lays out the checks and area loads in the order Link got them,
  with the time of each.
- Live is a log of the game's values as they change, for working out what
  a flag means. Name a value once and it keeps that name, or mute it for
  the session.
- Timeline and Live wait for the playthrough to be playing.

### Overlays

The map, minimap, items and dev panel can lie on the game's window. Open them
from Overlays (in the menu bar on macOS, elsewhere at the top of the app), then
right-click the window and pick Overlay on the game. Arrange overlays unlocks
them to be moved and sized.

- The map and minimap show only during play, and hide in menus, scenes and
  loads. Only during play, in the same menu, changes that for each overlay.
- On Windows, overlays haven't been tried with the real game yet: please report
  what goes wrong. Run the game windowed or Borderless, since nothing can show
  over exclusive fullscreen.
- On Linux the game has to run on X11, which Play sets up. A game you started
  yourself on Wayland can't be found.
- On the Steam Deck, arrange them in desktop mode. Game mode shows them in the
  same spots, but they take no touch or clicks there. The left stick click and
  the controller still work the dev panel.
- With an older SteamOS (gamescope before 3.17), Steam's performance overlay
  and ours can hide each other in game mode.

### Save Editor

Changes the open playthrough's save, without starting a new game.

- Slots: each one shows when the game wrote it, Link's hearts, songs, Gold
  Skulltulas and rupees, and his stones and medallions.
- Inventory: Link's status, then his items laid out like the tracker. A
  click steps an item up a tier, a right click steps it down.
- Flags: every value in the save, grouped by name. Search by name, hash or
  label, filter by type, or show only what differs from a new game
  (Changed) or what you're about to write (Staged).
- Presets: the presets a save can take. Turning one on stages its changes,
  which then show in Flags. Presets that give items or move a quest on
  only work on a new game, so they aren't here.
- Nothing is written until you save. Each playthrough keeps its own
  pending edits, the bar counts them, and Discard drops them.
- Close the game first. zootr won't write while a target is running.
- The old save stays beside the new one as a backup.
- If the game writes the slot after you opened it, zootr says so. Reload
  puts your changes on the new file.

![The Save Editor](assets/save-editor.png)

### Spoiler

- Hidden until you reveal it, so a glance doesn't spoil the run.
- Spheres: what Link can reach at the start, then what each sphere of
  finds opens up, column by column. The start column says where each item
  came from.
- Way of the Hero: the checks Link can't reach Ganondorf without, starred
  everywhere else too.
- All Checks: every check and what it holds, searchable. Entrances shows
  where each door leads when they're shuffled.
- Pick a check to see why it's in its sphere. What it needs glows gold,
  dashed when it's one option of several, and what it opens up glows blue.

![The spoiler's spheres](assets/spoiler.png)

### Cosmetics

- Colors recolors Link's tunics, his gear, Navi and the HUD. Pick a color,
  draw one at random, or keep the game's.
- Audio shuffles the music within each pool, Link's voice and the NPCs'
  voices. Any track can keep its own song or take one you pick.
- Both save as named sets, and a started playthrough can change them and
  install again.

![The Colors page](assets/colors.png)

![The Audio page](assets/audio.png)

### Logs and bug reports

- Logs shows the app's log, or the open playthrough's own. A dot on it
  flags a new error, and an error's toast has Show in Logs.
- Report a bug, in the app menu under the wordmark, saves a zip with the
  logs, the seed's settings and spoiler, and the save's slots (never the
  account), about the open playthrough when there is one. Then it opens
  the issue form.
- Quick Reports, in the app's Settings, saves one while you play: click the
  left stick twice, quickly. Two beeps say it's saved. Each is a folder with a
  picture of the game and that zip, which also says where Link is and his
  latest checks. Keep the picture out of an issue: it's the game's art.
- Any part of the window that breaks shows what went wrong, and the rest
  keeps working.

### For testing

- Test setup picks where a new game starts and what Link holds. Seeds built
  with one are marked, and setups save by name.
- The dev panel gives items, sets values and teleports Link in the running
  game.

### Everything else

- Light and dark themes, or follow the system.
- The app says when a newer release is out, with its notes, and installs
  it on Install & restart. It asks GitHub at launch and every 6 hours.
  Settings turns it off.

## Settings

Each page under Defaults in the app's sidebar, with what every setting
does. Every setting starts at the game's own behavior, so a new seed with
nothing changed is the game as it is. The Randomizer favorite turns on the
usual setup. Plando, Mods, Colors and Audio have their own sections.

### Logic

#### Logic

How items are placed and where Link's story starts.

| Setting | What it does |
|---|---|
| Logic | Glitchless places each item where Link can reach it without that item, so a seed can always be beaten. No logic places items anywhere, so a seed may not be |
| Starting Age | How old Link is on a new file. Adult wakes in the Temple of Time, and opens the Door of Time and the forest, so he can go back to child and walk out. He holds the Master Sword only when the start inventory does: otherwise the pedestal gives its check on his first pull back to adult. Random rolls one from the seed, and opens the door and the forest whichever it rolls |
| ReDeads Need Sun's Song | Logic asks for the Sun's Song, and an ocarina to play it on, before it sends Link into a room or grave with ReDeads or Gibdos: the song freezes them. The ReDeads out in the open, as in the ruined Market, ask for nothing. Off, logic expects him past them all without it |
| Child Story Needs | What brings Zelda's escape over the drawbridge once Link has met her, which a Closed Door of Time opens after. With Bosses, it's Queen Gohma, King Dodongo and Barinade beaten, in any order. With Stones, it's the three Spiritual Stones, wherever he found them. The default is Bosses |
| Adult Story Needs | What brings the story on for adult Link. With Bosses, Sheik teaches the Prelude of Light once Phantom Ganon is beaten, Kakariko burns and she teaches the Nocturne of Shadow once Volvagia and Morpha are too, and Zelda gives the Light Arrows once Bongo Bongo and Twinrova are. With Medallions, each waits on the medallions those bosses hold in the game, wherever he found them: Forest, then Fire and Water with it, and Shadow and Spirit for Zelda. The default is Bosses |

#### Win Condition

What stands between Link and Ganondorf.

| Setting | What it does |
|---|---|
| Rainbow Bridge | What raises the bridge to Ganon's Castle. With Vanilla, Link walks onto the ledge once Zelda has given him the Light Arrows, as in the game. With Six Medallions, it rises once he holds all six, without the Light Arrows first. With Open, the bridge stands from the start |
| Ganon's Trials | With All Six, the barrier to Ganon's tower comes down once Link clears the castle's six trials, as in the game. With Done, all six barriers are down from the start. With Set Number, Trials Standing says how many stay up (0 to 6), and the seed chooses which. With Random, the seed rolls that number too |

#### Both Ages

Items either Link can use.

One toggle per item, all off by default. Logic expects the other Link to
use each one turned on.

- Child Link: Master Sword, Giant's Knife, Biggoron's Sword, Mirror
  Shield, Bow, Megaton Hammer, Hookshot, Longshot, Iron Boots, Hover Boots,
  Zora Tunic, Goron Tunic, Silver Gauntlets, Golden Gauntlets
- Adult Link: Kokiri Sword, Deku Shield, Slingshot, Boomerang, Deku Sticks

The Mirror Shield reflects light only for adult Link. Blue Fire has no toggle:
either Link can use it in the game.

### Access

#### Area Access

What stands open from the start, and at which age.

| Setting | What it does |
|---|---|
| Open Forest | Mido in front of the Great Deku Tree and the Kokiri at the forest's exit stop blocking child Link |
| Open Forest (Adult) | Adult Mido stops blocking the way through the Lost Woods, so adult Link gets past him without Saria's Song |
| Met Zelda | Link starts having met Zelda, with her letter in hand, and Talon and Malon back at Lon Lon Ranch. Her letter's check holds the letter. Impa's check comes at the start (Zelda's Lullaby, unless Songs are shuffled), and Malon's does too when NPC gifts are shuffled. Zelda's Letter and the Weird Egg have been removed from the pool |
| Kakariko Gate Open | The Kakariko gate guard has already seen Zelda's letter, so the Death Mountain trail is open from the start |
| King Zora Moved | King Zora has read Ruto's letter and stands aside for child Link, as he does once he's shown it. Ruto's Letter becomes an empty bottle, shuffled from its spot at the bottom of the lake |
| Jabu-Jabu Open | Jabu-Jabu's mouth is open, so child Link walks in without giving him a fish |
| Adult Jabu-Jabu | Jabu-Jabu waits in the frozen fountain for adult Link too, from the start or once the Water sage is done. Adult Link walks in when his mouth is open (the Jabu-Jabu open preset), but only child Link's Boomerang beats the tentacles and Barinade. With dungeon entrances shuffled, his door leads wherever it leads for child Link |
| Zora's River Waterfall Open | The waterfall at the end of Zora's River already stands split, so Link reaches Zora's Domain without Zelda's Lullaby |
| Adult Deku Tree | The debris in front of the Deku Tree's mouth is gone, so adult Link walks in and out |
| Door of Time | How the Door of Time opens, so Link can grow up. With Closed, Zelda rides out over the drawbridge once Link has met her and Child Story Needs is met. The door opens once he's picked up what she throws in the moat and has the Song of Time. He needn't play it, nor have an ocarina. With Song, the Song of Time alone opens it, on either ocarina, with no stones. With Open, it stands open from the start. With Song or Open, Zelda and Impa stay until he's met them, and he skips Rauru, whose gift comes at the start. In a randomizer Sheik never blocks the pedestal, so he can put the sword back any time |
| Gerudo Fortress | How the four carpenters in the Gerudo Fortress start. With Normal, all four are jailed, as in the game. With Fast, only the one in the 1 Torch Jail, off the fortress floor, is: the other three cells start open, their carpenters at the valley camp, and freeing the last earns the membership card. With Freed, every cell starts open and the valley bridge is up. Link starts with the membership card and the guards let him by, unless NPC gifts are shuffled: then the card can be anywhere, and the guards watch until he finds it. A cell that starts open has no thief, so her check and her key leave the pool. The cell pots stay checks |

#### Entrances

Where doors, warps and spawns lead.

| Setting | What it does |
|---|---|
| Dungeon Entrances | Each dungeon's front door leads into another dungeon, and its way out leads back to that door. On swaps the eleven dungeons. With Ganon's Castle, its door joins them, and Ganondorf waits wherever it leads. A door keeps what it needs to open, whatever is behind it. The Deku Tree lets adult Link in, and blue warps lead where they always do at Link's own age |
| Overworld Entrances | Each way between two overworld areas leads to another one, and the way back leads back. Logic follows the layout for both ages. When the Gerudo throw Link out of their fortress, he lands where its gate to the valley leads |
| Boss Entrances | Each of the eight boss doors leads into another dungeon's boss room, and the way back leads back. Logic follows the layout: a door asks its own dungeon's route and Boss Key, whoever waits behind it. The Deku Tree opens for adult Link too, and blue warps keep Link's age |
| Interior Entrances | Each house and shop door leads into another room, and the room's way out leads back out that door. A locked door keeps its lock and a shop its hours, whatever is behind it |
| Grotto Entrances | Each grotto's hole drops Link into another grotto, and its bean leaf lifts him back out of the hole he fell through. Four grottos only one age visits stay put |
| Overworld Spawns | Child Link and adult Link each start somewhere else in the overworld: where an exit, a warp song or the owl lands, never in a dungeon, and never both in one area. A new file starts at its age's spot, and Warp (N64) takes Link back to it |
| Warp Songs | Each warp song takes Link somewhere else in the overworld, the same spot for both ages: where an exit or another song lands, never in a dungeon, and never two songs into one area. The song's question names where it goes |
| Owl Drops | Kaepora Gaebora's two rides, from Death Mountain's summit and from Lake Hylia, each set child Link down somewhere else in the overworld, never in a dungeon and never two into one area |
| Mixed Entrance Pools | Every shuffled kind of entrance trades with every other, so a dungeon's door can lead into an overworld area and an area's way out into a dungeon |
| Decoupled Entrances | Each shuffled entrance leads somewhere on its own: going back the way Link came can take him somewhere else. Every arrival is still reached by one entrance |

### Shuffles

#### World

Which places and things in the world give a check.

| Setting | What it does |
|---|---|
| Chests | Each chest is a check, Dampe's race and the Treasure Chest Game's prize included. Off, a chest holds what it always does and the other checks shuffle among themselves, though a starting item's chest holds the Starting Item Filler |
| Freestanding Heart Pieces | The fourteen heart pieces lying out in the world are checks. One that holds something else shows it, spinning where the piece was |
| Loose Items | Every rupee and Recovery Heart lying loose in the world is a check, and so are the Deku Nut, Seed and Stick on Lake Hylia's bed. Each is taken once, as in the game. One that holds something else shows it where the rupee or heart was |
| Butterfly Fairies | Each butterfly that turns into a fairy is a check. Hold out a Deku Stick near it, as you do now, and it turns into what it holds instead of a fairy |
| Loose Fairies | Each fairy lying loose in the world is a check: the 14 at the Desert Colossus's oasis and the 16 in the Graveyard. It wears the item it holds, and Link gets it by touching it |
| Fairy Fountain Fairies | Each fairy at a fairy fountain is a check. It wears the item it holds, and Link gets it by touching it |
| Gossip Stone Fairies | Each fairy a song calls up from a Gossip Stone is a check. It wears the item it holds, and Link gets it by touching it |
| Bean Sprout Fairies | Each fairy Song of Storms calls up at a planted bean sprout is a check. It wears the item it holds, and Link gets it by touching it |
| Song Spot Fairies | Each fairy the Sun's Song and Song of Storms call up at their own spots is a check. It wears the item it holds, and Link gets it by touching it |
| Cows | Each of the eight cows gives a check once, for Epona's Song. After that it gives milk, which still needs a bottle |
| Fishsanity | Each of the fishing pond's 19 fish is a check at each age, 38 in all: the first time Link lands that fish, kept or let go. After that it bites as before, and the size prizes stay as they are |
| Master Sword | The pedestal holds an item from the pool, and the Master Sword can turn up anywhere. Pulling or returning the sword still travels through time without it. Adult Link without it has no sword |
| Gold Skulltulas | Each of the 100 Gold Skulltulas drops a check when killed. A token for each goes in the pool, so the House of Skulltula still counts them. Logic wants the Boomerang or Hookshot for every one |

#### People & Quests

What people hand over, teach and pay that becomes a check.

| Setting | What it does |
|---|---|
| NPC Gifts | What people hand over becomes a check: their gifts, minigame prizes, the House of Skulltula's rewards and the Great Fairies' upgrades |
| 10-Token Reward | With NPC gifts on, the House of Skulltula's reward for 10 tokens is a check too. Off, it pays its Adult's Wallet as always |
| 20-Token Reward | With NPC gifts on, the House of Skulltula's reward for 20 tokens is a check too. Off, it pays its Shard of Agony as always |
| 30-Token Reward | With NPC gifts on, the House of Skulltula's reward for 30 tokens is a check too. Off, it pays its Giant's Wallet as always |
| 40-Token Reward | With NPC gifts on, the House of Skulltula's reward for 40 tokens is a check too. Off, it pays its Bombchus as always |
| 50-Token Reward | With NPC gifts on, the House of Skulltula's reward for 50 tokens is a check too. Off, it pays its Heart Piece as always |
| 100-Token Reward | With NPC gifts on, the House of Skulltula's reward for all 100 tokens is a check too. Off, it pays its Gold Rupee as always, and logic never sends Link for all 100 |
| Songs | Twelve songs become checks, given without the lesson: Zelda's Lullaby, Epona's Song, Saria's Song, the Sun's Song, the Song of Time, the Song of Storms and Sheik's six. The Scarecrow's Song stays where it is |
| Adult Trade Quest | Each trade on the way to Biggoron's sword becomes a check, from Anju's Pocket Egg to Biggoron's Claim Check, and the ten trade items join the pool. Showing an item to the one who wants it gives that check, whatever order Link finds them in. Grog or Fado waits at the stump by which item Link holds. The Pocket Cucco still hatches from the egg |
| Running Man's Race | The running man's prize for Link's first win becomes a check. Later wins still pay a Red Rupee. Logic expects it only with Gerudo Fortress Freed, since he offers the race once the valley bridge is fixed |
| Beggar | The first bottled bug, fish or Blue Fire Link sells the Beggar, in the Market or Kakariko, also gives a check. Off, he only pays, as in the game |
| Fisherman's Hat | Handing the fishing pond owner back the hat Link snagged gives a check. Off, he only thanks Link, as in the game |

#### Dogs

Where Richard and the Market's strays are.

| Setting | What it does |
|---|---|
| Dogs | Where the game's 12 dogs are: Richard and the Market's 11 strays. With Within Market, each has a new spot in its streets, for child Link at night, as in the game. With Anywhere, each is somewhere in the overworld, a house, a shop or a grotto, for either Link, day and night. Greeted there, Richard runs home: from then on he is in the Market at night, for Link to bring to his owner |
| Dogs in Dungeons | With Dogs set to Anywhere, they can be in dungeons too. No dog is in a boss's room |

#### Breakables

Things Link breaks, cuts or bonks that give a check once.

| Setting | What it does |
|---|---|
| Pots | Each pot is a check, flying pots included. One placed with no drop of its own brings a Recovery Heart, a Deku Stick and the like to the pool. Its item stays until Link picks it up. After that the pot drops what it always did |
| Crates | Each wooden crate is a check. Link breaks a big one by rolling into it |
| Rocks | Each small rock is a check. Link lifts and throws one to break it |
| Smashable Walls | Each cracked wall Link breaks with a bomb or the Megaton Hammer is a check, in Hyrule and the dungeons. Its item lies where the wall stood and shows only once it's broken. The walls the castle's fall at the end of the game features stay as they are |
| Grass | Each grass shrub Link can cut or lift is a check, like those outside Saria's house, the ones that grow back after a cut included |
| Tall Grass | Each tall grass shrub is a check: the bigger model of the same plant, two behind Kokiri Forest's shop, the rest at Zora's River and Lake Hylia's island |
| Field Grass | Each grass shrub in Hyrule Field is a check: the leafy plants the game places at its Storms grotto entrance |
| Beehives | Each of Kakariko's beehives is a check. Anything thrown or shot but a slingshot seed knocks one down |

#### Dungeons

What bosses and dungeons give, and where keys can land.

| Setting | What it does |
|---|---|
| Dungeon Rewards | The Spiritual Stones and five medallions become checks, given by the scene after each boss. Light stays with Rauru |
| Maps and Compasses | Each dungeon's map and compass, as copies that mark their own dungeon wherever Link finds them. Keys stay where they are. With Vanilla each stays in the chest that held it. With Start with them Link holds all 20 from the start, and the 20 chests that held them become checks, each adding the Starting Item Filler to the pool. With Own Dungeon each copy turns up at a check in its own dungeon. With Any Dungeon each copy turns up at a check in any dungeon. With Overworld each copy turns up at a check outside every dungeon. With Anywhere each copy turns up at any check. With any shuffled pick the 20 copies join the pool and their chests become checks |
| Boss Heart Containers | The heart container each of the eight bosses leaves behind is a check |
| Small Keys | Where each dungeon's small keys are. With Vanilla each stays in the chest that held it. With Start with them Link holds every dungeon's from the start. With Own Dungeon, which waits on Chests, each turns up at a check inside its own dungeon, and every check there stays in reach whatever order Link spends the keys in. A dungeon's checks are the ones only its entrance reaches, so the two chests on the Colossus's hands are the Spirit Temple's. With Anywhere each turns up at any check, its own dungeon's included. With any pick but Vanilla the chests that held them become checks, with Start with them each adding the Key Filler to the pool. The two keys lying in the open stay where they are. Ganon's Castle's boss key goes with the small keys, its chest included, unless a Ganon's Boss Key goal gives it |
| Key Rings | With On, each dungeon's small keys come as one ring that opens all its small-key doors, and one of the chests that held them brings it. With Off, each small key comes on its own. With Random, each dungeon rolls its own from the seed: its small keys come as one ring, or one at a time. Rings land where Small Keys says, which has to be Own Dungeon or Anywhere |
| Boss Keys | The boss keys of the Forest, Fire, Water, Shadow and Spirit Temples. With Vanilla each stays in the chest that held it. With Start with them Link holds them from the start. With Own Dungeon, which waits on Chests, each turns up at a check inside its own dungeon. With Anywhere each turns up at any check, its own dungeon's included. With On Keyrings, which waits on Key Rings at On or Random, a dungeon's key ring holds its boss key too. With Key Rings at Random, a boss key might not be on a key ring: a dungeon whose small keys come one at a time has no ring, so its boss key lands on its own where Small Keys says. With any pick but Vanilla the five chests that held them become checks, with Start with them each adding the Key Filler to the pool. Ganon's Castle's boss key has a row of its own, Ganon's Boss Key |
| Fortress Keys | One Gerudo Fortress key for each cell left jailed: four with Normal, one with Fast, none with Freed. With Start, Link holds them from the start, so every cell opens whatever the thieves drop. With Key rings, one ring opens every jailed cell. With Keysanity, each key comes on its own. With Rings or Keysanity, the seed rolls which. The ring or keys turn up at a random check, anywhere. Except with Vanilla, the keys the thieves carry become checks |
| Silver Rupees | With Shuffled, each of the 85 silver rupees is an item in the pool, and the spot where one lay holds whatever the seed puts there. A puzzle's door opens once Link holds all 5 of its rupees, wherever he found them. With Pouches, each puzzle's 5 rupees come together in one pouch. With Shuffled or Pouches, each puzzle rolls its own from the seed: its 5 rupees come one at a time, or in one pouch |

#### Dream World

The Hall of Fallen Foes and its Boss Rush, a side area only the remake has.

| Setting | What it does |
|---|---|
| Boss Rush Chests | With chests on, the ten chests in the Boss Rush's rest room are checks too. Logic reaches the first eight through a bed once Zelda is met and Sheik has taught the Prelude, each after its rush's monument shows. Off, each holds its Gold Rupee as always |
| Dream World Breakables | The pots, crates and grass in the Dream World's rematch rooms are checks too, each kind while its own setting is on. Logic asks for a bed once Zelda is met and Sheik has taught the Prelude, and for the enemy beaten once outside. The rooms of the Wolfos, Lizalfos and Gerudo Thief rematches drop items, which they never do otherwise. The 12 pots before Ganondorf come only after the seed ends, and one of the Gerudo Thief's stands in a locked cell, so those 13 hold nothing the seed needs |

### Item Pool

#### Pool

Items that join the pool or change how it gives them.

| Setting | What it does |
|---|---|
| Progressive Items | Upgrade chests and gifts give the next level Link doesn't have: Hookshot then Longshot, the Goron Bracelet then Silver and Gold Gauntlets, Silver then Gold Scale, Fairy Ocarina then Time, and each bag, quiver and wallet up a size |
| Bombchus | What caps the Bombchus Link holds. The bomb bag's, as in the game. Their own cap of 40, so they open the same checks bombs do without waiting on the bag. Or three Bombchu Bags in the pool, holding 20, 30 and 40, and none until the first |
| Masks | The eight masks are items in the pool, less any Link starts with, and the Happy Mask Shop lends none. Off, the shop lends them in order, as in the game |
| Ice Traps | Swaps junk (rupees, ammo, recovery hearts) for ice traps. Each looks like an item logic needs until Link gets it, then says FOOL! and freezes him |
| Ice Trap Names | What a disguised trap is called on a shop's shelf and in a scrub's offer. Similar swaps one word for a look-alike from the game's own text (Hoot for Hook). Misspelled changes one vowel. Identical keeps its disguise's name. Revealed says Ice Trap |

#### Abilities & Bags

What Link does or carries only once he finds it.

| Setting | What it does |
|---|---|
| Nut Bag | The Small Nut Bag is an item in the pool, and Link holds no Deku Nuts until he finds it. Off, the first nut he picks up brings it, as in the game |
| Stick Bag | The Small Stick Bag is an item in the pool, and Link holds no Deku Sticks until he finds it. Off, the first stick he picks up brings it, as in the game |
| Kokiri Wallet | The Kokiri Wallet is an item in the pool, and Link holds no rupees until he finds it. Off, a new game starts with it, as in the game |
| Full Wallets | A new game starts with as many rupees as its wallet holds, and each wallet Link gets arrives full |
| Lifting (Power Bracelet) | The Power Bracelet is an item in the pool, and Link lifts nothing (pots, rocks, crates, bombs) until he finds it or a higher bracelet. Off, he lifts them from the start, as in the game |
| Swimming (Bronze Scale) | The Bronze Scale is an item in the pool, and Link voids out of deep water until he finds it or a higher scale. Iron Boots on, he sinks and walks as usual. Off, he swims from the start, as in the game |
| Jumping (Progressive Feather) | Kokiri's Feather and Roc's Feather are items in the pool, worn on Link's cap from the Equipment page. With none on, he can't jump, backflip, side hop or jump attack, whichever button does it. Either brings those moves, and Roc's Feather lets him jump again in midair. Running off a ledge still drops him. Off, he has the four moves from the start, as in the remake |
| Magic Meter | A Magic Meter is an item in the pool, and only it or Doubled Magic turns the magic meter on. Off, the first spell, magic arrow, Lens of Truth or Improved Spin Link finds turns it on, as in the game. With Progressive Items on a Magic Meter joins the pool either way, so the meter always comes before the double |

#### Boss Souls

Whose souls are in the pool. A boss isn't there to fight until Link holds its
soul.

| Setting | What it does |
|---|---|
| Boss Souls | A dungeon's boss isn't in its room until Link holds its soul, and the eight souls are in the pool. Twinrova's covers Koume and Kotake. Off, every boss waits in its room, as in the game |
| Ganon's Soul | Ganondorf and Ganon aren't there to fight until Link holds Ganon's soul, which is in the pool. Off, they wait for him, as in the game |

#### NPC Souls

Whose souls are in the pool. A person is a grey stone statue until Link holds
theirs: no talk, no trade, no gift. A few whom other people's scenes need, like
the old man in the Market, keep moving instead: they're grey too, and only say
that their soul is missing.

| Setting | What it does |
|---|---|
| NPC Souls: Story | Saria, Darunia, Ruto, Nabooru, Zelda, Sheik, Impa, the Great Fairies, Mido, King Zora, Talon, Malon and the windmill man |
| NPC Souls: Quests | The Happy Mask Salesman, the Poe collector, Grog, Fado, the carpenters' boss, Biggoron, the lake scientist, the rolling Goron, the Skull Kids, the frogs, Anju, Ingo, the man on the roof, the dog lady, the Skulltula family, the running man, Link the Goron, Pierre and Bonooru |
| NPC Souls: Games | The shooting gallery man, the Bombchu Bowling lady, the Treasure Chest Shop's man, the diving game Zora, Dampé, the horseback archery Gerudo and the fishing pond's owner |
| NPC Souls: Merchants | The Kokiri, potion, bazaar, Goron, Zora and Bombchu shopkeepers, the bean seller, the carpet seller, Medigoron, Granny, the beggar and the Business Scrubs |
| NPC Souls: Everyone Else | The Hylian guards, the Kokiri, the Gerudo, the Hylians, the Gorons, the Zoras, the four carpenters, Kaepora Gaebora, the know-it-all brothers and Honey and Darling. Guards and Gerudo still catch Link without theirs |

#### Enemy Souls

Whose souls are in the pool. Until Link holds its soul, an enemy is a grey
stone statue, or not there at all. Whatever waits on beating it waits for the
soul.

| Setting | What it does |
|---|---|
| Enemy Souls: Small Enemies | The Keese, Guays, Skulltulas, Skullwalltulas, Gold Skulltulas, Tektites, Deku Babas, Deku Scrubs that fight, Leevers, Octoroks, Shaboms, Bubbles, Stalchildren, Poes, Spikes, Shell Blades, Stingers, Biri, Bari, Tailpasarans, Baby Dodongos and Parasitic Tentacles. They're small in a fight, not in the seed: Skulltulas and Keese hold back the most checks of any enemy |
| Enemy Souls: Tough Enemies | The Stalfos, Wolfos, Lizalfos, Dinolfos, ReDeads, Gibdos, Like Likes, Iron Knuckles, Freezards, Torch Slugs, Dodongos, Peahats, Moblins, Wallmasters, Floormasters, Armos, Anubis and Beamos. Nabooru's Iron Knuckle waits for Nabooru's soul instead |
| Enemy Souls: Mini-Bosses | Dark Link, Big Octo, the Flare Dancers, Dead Hand, the Poe Sisters and the Gerudo thieves. No thief comes to a carpenter's cell without theirs, so the cell stays locked |

#### Resource Pool

The ammo and rupees a randomizer's checks hold.

| Setting | What it does |
|---|---|
| Pack Sizes | How much ammo one check gives, by the table below. Vanilla leaves each check what the game has there, and Custom takes a number for each kind of ammo |
| Unusable Ammo Gives | What a check gives while it holds ammo Link can't use yet. As Needed gives the supply he's lowest on, or the Stand-in Rupee with him full on them all. Rupees always gives the Stand-in Rupee |
| Stand-in Rupee | The rupee that stands in for ammo Link can't use yet |

| Pack Sizes | Sparse | Normal | Plentiful |
|---|---|---|---|
| Bombs, Bombchus | 1 | 3 | 5 |
| Arrows, Deku Seeds | 3 | 6 | 9 |
| Deku Nuts, Deku Sticks | 1 | 2 | 3 |
| Magic jars | small | small | large |

An unshuffled shop or Business Scrub keeps selling the game's own bundles.

### Shops

Shop Prices, Scrub Prices, Merchant Prices and Great Fairy Prices take
the same picks.

| Pick | What it asks |
|---|---|
| Vanilla | What the sale the check replaced asked |
| Cheap Balanced | Steps of 5 from 0 to 95, most of them cheap |
| Balanced | Steps of 5 from 5 to 300, most of them cheap |
| Fixed | One price for every check, up to 1000 |
| Range | Steps of 5 between a lowest and a highest price. Either end can be the higher |
| Set By Wallet | A wallet picked by weight (free, Kokiri up to 200, Adult's up to 500, Giant's up to 1000), then steps of 5 inside it. With every weight at 0, any price from 0 to 1000 |

Affordable drops a rolled price to the cheapest its wallet holds beyond
the last: free stays free, then 5, 205 or 505 rupees. Logic counts the
wallet each price needs.

#### Shops

What the eight shops sell and ask.

| Setting | What it does |
|---|---|
| Shopsanity | Shelf slots in the eight shops sell checks, each once, at the price Shop Prices says. One over 200 rupees needs a bigger wallet in logic |
| Shop Slots | How many slots of each shop sell a check with Shopsanity on. The rest sell what they always did. Random rolls 1 to 8 for each shop from the seed |
| Shop Prices | What each shop slot's check asks, with Shopsanity on. Vanilla asks what the slot sold for |
| Gate Shop Shields & Tunics | A shop's own Deku Shield, Hylian Shield, Goron Tunic and Zora Tunic stay off sale until Link holds that item from somewhere else |

#### Scrubs

What Business Scrubs sell and ask.

| Setting | What it does |
|---|---|
| Business Scrubs | Which Business Scrubs outside the Dream World sell a check once. One-Time Only: the ones that sell once in the vanilla game, the bag upgrades and the heart pieces. All: every one, and those that sold ammo on repeat sell their one item and leave |
| Scrub Prices | What each Business Scrub's check asks, with Business Scrubs on. Vanilla asks what the scrub sold first |

#### Merchants

What people who sell one thing sell and ask.

| Setting | What it does |
|---|---|
| Merchants | People who sell one thing sell a check once: Medigoron's Giant's Knife, the carpet merchant's Bombchus and Granny's Blue Potion. Granny's check needs no bottle. Bombchus and Blue Potions stay on sale after that |
| Early Granny's Shop | Granny's shop opens from the start. Off, it opens as in the game, once Fado takes the Odd Powder |
| Beans | On, the bean seller's first sale is a check and a pack of ten Magic Beans is in the pool. He's sold out after it. Off, he sells them one at a time, less any Link starts with |
| Plant Beans | Every soft soil is planted for Link: once he gets the pack with Beans shuffled, else from the start with starting beans. The beans he holds stay his |
| Merchant Prices | What each merchant's check asks. Vanilla asks his own price. Later sales keep his own price |

#### Great Fairies

What the Great Fairies ask.

| Setting | What it does |
|---|---|
| Great Fairy Prices | What each Great Fairy's offering asks, whether her gift is a check or her own. Vanilla asks her own: 25 to 500 rupees |

### Hints

#### Gossip Stones

What gossip stones tell Link.

| Setting | What it does |
|---|---|
| Gossip Stone Hints | What each gossip stone tells Link when he reads it. With a pick other than Off, its line names where an item Link needs is, with no first-read talk and no closing rumor. Off, the stones read as in the game: the Mask of Truth, then small talk |
| Entrance Hints | How many gossip stones say where a shuffled entrance leads, taken out of the 40 stones. Each stone says "They say the way from Kokiri Forest to the Lost Woods now leads to Lake Hylia", and no entrance is named twice. A way and its way back share one stone, unless entrances are decoupled. Two entrances between the same two areas are never named, nor one moved to another door of the area it led to. 0 leaves every stone naming something else |

#### Reward Hints

Who says what a reward is before Link earns it.

| Setting | What it does |
|---|---|
| Token Reward Hints | The cursed sons freed at 10, 20, 30, 40 and 50 tokens, and the rich man at 100, each name what this seed's reward is. One toggle each. Off, they read as in the game |
| Mask Shop Hint | The sign in the Happy Mask Shop names what this seed's two Deku Theater rewards are, the Skull Mask's and the Mask of Truth's. Off, it reads as in the game |

#### Item Hints

Who says where an item is.

| Setting | What it does |
|---|---|
| Dampe's Diary Hint | The page of the gravekeeper's diary that describes his keepsake names where this seed's Hookshot is, in every age. Off, the page reads as in the game |
| Altar Legend Hint | Each line of the Temple of Time legend names where this seed's medallion for that sage is. Sheik tells the legend in Link's first adult scene, which an open Door of Time skips, so the hint needs the door closed. Skip Cutscenes leaves the scene in while this is on. Off, the legend reads as in the game |
| Zelda's Light Arrows Hint | Zelda's offer in the Temple of Time names where this seed's Light Arrows are. Skip Cutscenes leaves the scene in while this is on. Off, she offers them as in the game |
| Ganondorf Hint | Ganondorf's last word in the Temple of Time names where this seed's Light Arrows are. Skip Cutscenes leaves the scene in while this is on. Off, he speaks as in the game |
| Ocarina of Time Hint | Zelda's memory in the Temple of Time names where this seed's Ocarina of Time is. Skip Cutscenes leaves the scene in while this is on. Off, she speaks as in the game |
| Mido's Kokiri Sword Hint | Mido names where this seed's Kokiri Sword is each time child Link talks to him. Off, he speaks as in the game |
| Biggoron Hint | Biggoron's handover at the summit names where this seed's Biggoron Sword is. Off, he hands it over as in the game |
| Stone Bird Hint | The stone bird over Hyrule Castle's gate tells the hour, then names where this seed's Sun's Song is. Off, it only tells the hour, as in the game |
| Boss Door Hints | A chained boss door Link has no key for can be checked. It names the boss key that opens it, then where this seed's waits, or the key ring it's on. Off, the doors say nothing, as in the game |

### Enhancements

#### Comfort

Fewer stops, pop-ups and waits.

| Setting | What it does |
|---|---|
| Skip Cutscenes | Skips every cutscene that only plays, from the opening movie to each area's first look, and Kaepora Gaebora's talks. His rides still take Link where he offers. One that gives an item, sets a flag or moves Link still plays, and so does one that tells a hint that's on |
| Menus Open | Menu pages skip their guide pop-up the first time they fill, and the challenge tapestry is open from the start, without the reveal it plays the first time it opens |
| Clock Runs | Time passes from the start, as it does once Link first walks into Hyrule Field. Off, the clock waits for the field, even in a seed that starts past it |
| No Tutorials | Every guide screen counts as already shown, so none pops up the first time, such as the Echo Gem's in the House of Skulltula. The Great Fairy's guide still shows |
| No Pickup Texts | Recovery hearts, fairies, rupees, magic jars, arrows and Deku seeds count as picked up before, so the first one doesn't stop Link with its get text |
| Chest Size | All small makes every big chest a small one, which opens without the big chest's long animation. Matches contents makes a chest big when it holds an item the seed needs, the boss key chest when it holds a boss key, and small otherwise. What a chest holds doesn't change |
| Chest Looks Match Contents | A chest's metal turns gold when it holds an item the seed needs, or its dungeon's color when it holds a key. A chest holding a Gold Skulltula token is stained dark with a skull, and one holding a heart is tinted rose with a heart. A Spiritual Stone or a medallion lies in a big chest of pearl and gold. A soul's chest is midnight blue and silver with a spirit on it, and a boss's soul has the grandest one. Anything else looks as it always does. Works with every Chest Size |
| Quiet Navi | Navi never stops Link to talk on her own: the Lost Woods warning, dungeon and quest tips, and reminders. Hints you ask her for still work |
| One-Tap Songs | With the ocarina out and the songbook open (hold ZL), Y on a song plays it, as if Link had entered its notes. A still plays its preview |
| Continue Keeps Progress | After a Game Over, Try Again puts Link back in the area with everything he has found. Off, it loads the last save, and anything since is lost |
| Keys in Dungeon Colors | Each dungeon's keys have a color of their own. Shuffled keys always do |
| Pick Masks and Trade Items | Holding several masks or trade items, Link picks which one to use: A on their pause menu slot, then left or right, or Quick Swap. Always on in a randomizer, where he can hold several at once |
| Randomizer Tab | A tab in the − menu that tracks the checks of each area |

#### Time Savers

Shorter minigames, waits and collections.

| Setting | What it does |
|---|---|
| Fast Fishing | At the fishing pond, a hooked fish tires at once and never gets loose, so it reels straight in |
| Any Fish Wins | Any fish you keep wins the prize |
| Anju Wants One Cucco | One cucco in the pen is enough |
| All Bowling Prizes on One Win | The first win gives all three prizes |
| One Round of Skull Kid's Game | Repeat one round of notes for the prize |
| Fast Deku Theater | Standing on the stage in the Skull Mask or the Mask of Truth gives its check at once |
| Fast Songs | A song Link plays takes effect as soon as its last note is in, with no replay |
| One Big Poe for Both | The first Big Poe sold gives both rewards |
| Sure Win at the Treasure Chest Game | Every room's chests both hold the key |
| One Super Cucco | Talon's game ends at the first super cucco found |
| Biggoron Keeps No Clock | His sword is ready as soon as Link brings the Claim Check, and the mushroom, frog and eye drops never spoil |

#### Gameplay

Changes to what Link can do.

| Setting | What it does |
|---|---|
| Bunny Hood Speed | Link runs half again as fast while he wears the Bunny Hood |
| Gold Skulltulas by Day | Gold Skulltulas that only come out at night show at any hour |
| Blue Fire Arrows | An ice arrow that hits red ice melts it, as Blue Fire does. Logic counts on it, so a seed may ask for Ice Arrows where it would ask for a bottle |

#### Resource Drops

What pots, grass and the like drop, in any game.

| Setting | What it does |
|---|---|
| Bombchu Drops | Pots, crates, rocks, grass and trees that can drop bombs can drop Bombchus too, once Link has found some. Always on in a randomizer, where he can need more |
| Breakables Respawn | Pots, crates, rocks, grass and beehives come back every time Link enters an area, as on the N64. Off, they come back on the game's own timer, about a quarter hour of play after Link first leaves the area |

### Inventory

The Save Editor's item grid and two of its Status fields, on a new game.
Click a tile for its next tier and right click for the one before, set a
count on its badge, and set the heart containers and rupees. A new game
starts with whatever the grid shows. Each item it holds leaves the
shuffle, and wherever it was found holds the Starting Item Filler (a Blue
Rupee by default) instead. Ammo counts swap nothing out. Dungeon keys, maps
and compasses aren't offered here: the Dungeons settings cover them.

### Pro

Each item below has a section of its own. Its first switch turns on every
place under it, and each place also has a switch of its own, so logic can
do without the item there and nowhere else.

#### Lens of Truth

Places logic expects Link through without the Lens of Truth, all off by
default.

| Setting | What it does |
|---|---|
| No Lens of Truth | Turns on every place below. Logic expects Link to find what the Lens of Truth shows without it, wherever it is asked |
| Shadow Temple | Its fake walls and hidden doors, invisible platforms, chests and hook targets, the stone block hidden in a wall, the unseen scythe and spikes, the Floormaster maze, and Bongo Bongo's eye |
| Bottom of the Well | Its fake walls, the unseen floor over its pits, the invisible chest and the hidden pit by Dead Hand |
| Gerudo Training Ground | Its two invisible chests, the Wolfos room's false wall and hidden eye switch (the way to the Heavy Block room), and the unseen platform to the maze's ceiling chest |
| Ganon's Castle | The false wall to the pots and fairy fountain under the bridge, the Shadow Trial's glass floor, and the Light Trial's unseen enemies, chest and false wall |
| Spirit Temple | The two invisible chests in its 3F hallway |
| Gerudo Valley | The invisible chest in the grotto under the Song of Storms, and the pot past it |
| Haunted Wasteland | Crossing the sand without the Phantom Guide |
| Treasure Chest Game | Guessing the key's chest in each of its five rooms: 1 run in 32 wins |

#### Goron Tunic

Hot places logic expects Link through on the heat timer, all off by
default.

| Setting | What it does |
|---|---|
| No Goron Tunic | Turns on every place below. Logic expects Link through hot places on the heat timer without the Goron Tunic, wherever it is asked |
| Fire Temple | Its hot rooms on the heat timer, Volvagia's room included |
| Gerudo Training Ground | The eye statue room and the lava room, and so the ways through them |
| Ganon's Castle | The Fire Trial |
| Death Mountain Crater | The crater's floor and all that is reached from it: the Bolero pad, Sheik, the rocks, rupees and bean sprout by the Fire Temple's door, the rupee ring, the bean ride up the volcano and the walk to the door |

#### Zora Tunic

Underwater places logic expects Link through on the drowning timer, all
off by default.

| Setting | What it does |
|---|---|
| No Zora Tunic | Turns on every place below. Logic expects Link through underwater places on the drowning timer without the Zora Tunic, wherever it is asked |
| Water Temple | The whole temple: every check inside asks the tunic |
| Zora's Fountain | The lakebed: its heart piece, its rupees and what its Octoroks drop |
| Lake Hylia | The dive to the Water Temple's door, and the rupees by it once Lake Refilled is on |
| Forest Temple | The well while it is full: its chest and pots |
| Gerudo Training Ground | The underwater room: its chest and silver rupees |

#### Tricks

What logic expects Link to manage without, all off by default.

| Setting | What it does |
|---|---|
| 3F Deku Without Range | Logic expects Link up the ivy by the Deku Tree's Map chest to its 3F past the Skullwalltulas on it, without killing them first. Off, it asks for something that kills them from the ivy's foot: the Slingshot, Bow, Boomerang, Hookshot, Longshot or Megaton Hammer |
| Reverse Mirage Desert | Logic expects an adult Link back across the Mirage Desert from the Desert Colossus, following the guide the Lens of Truth shows, so its checks open from either end. Off, logic reaches them only from the Gerudo Fortress's side |
| Lake Hylia Bean Hover | Logic expects an adult Link off Lake Hylia's bean leaf in the Hover Boots, onto the small island where the Fire Arrows land. Off, it asks for a full lake and the swim |
| Adult Deku Water Room | Logic expects an adult Link across the Deku Tree's water room, on the platform under its turning spiked log. Off, only a child crosses it |
| Deku Basement by Din's Fire | Logic expects Link to burn the web in the Deku Tree's lobby with Din's Fire and come down on the basement's dry floor, with no swim and no jump. Off, it asks for either |
| Dodongo's Cavern Torches by Bow | Logic expects Link to light the torches of Dodongo's Cavern's torch room with arrows shot through its lit one, each new torch lighting the next. Off, it asks for Deku Sticks or fire |
| Dodongo's Cavern Side Room by Baby Dodongo | Logic expects Link to beat a Baby Dodongo beside the cracked wall of the Gold Skulltula's side room in Dodongo's Cavern, so its blast opens the wall. Off, it asks for a bomb or the hammer |
| Kakariko Village Windmill by Boomerang | Logic expects Link to be able to get the Freestanding PoH check in the Windmill using a boomerang. Off, it asks for adult |

#### Explosives

What else logic counts as a way to break a breakable, all off by default.

| Setting | What it does |
|---|---|
| Explosives Break Breakables | Logic may count a bomb or a Bombchu as what breaks a pot, a crate, a small rock, a shrub of grass or a plant, and reach its check that way. Off, it asks for something else at those checks: a blade, the Megaton Hammer, lifting it and throwing it, a roll, or a shot. Either way the game breaks them to a blast, as it always did |

## Targets

A target is where a seed installs and where the game runs from. Each one
has these fields:

| Field | What it is |
|---|---|
| `name` | Shown in a playthrough's target picker |
| `app` | What Play opens. Without a `bridge`, its process also tells zootr the game is running |
| `mod_dir` | The mod folder. Install writes `romfs/` and the code patch, `exefs/zootr.pchtxt`, here. The same patch goes in `cheats/` too when a settings line names `{cheats}` |
| `args` | Optional launch arguments. `{game}` becomes your game dump |
| `save_dir` | Optional. The folder holding `slot_00`, `slot_01` and so on |
| `settings_file` | Optional. A `file` and the `lines` to set in it on install, for apps that read the mod path from a settings file |
| `control` | Optional. A file the game reads input lines from, for the play harness. A settings line names it with `{control}` |
| `bridge` | Optional. A control socket the app opens for zootr: a socket path on macOS and Linux, a pipe name on Windows. The tracker, Live log and dev panel read the game through it, and the game counts as running while it answers |
| `env` | Optional. `NAME=VALUE` lines set when Play starts the app. `{bridge}` becomes the socket, and `{save}` the playthrough's save folder |
| `release` | Optional. The game version it runs, `1.0.0` or `1.1.1`. Left out, it takes a seed of either, for an app that picks the patch by build ID |

Some apps apply the code patch only when they build the game, not each
time it starts. With one of those, rebuild the game in that app after
installing a seed from a new version of zootr. Seeds from the same version
share one patch, so a new seed on its own needs no rebuild.

In a settings line, `{romfs}` becomes the mod's romfs folder, `{cheats}` its
cheat folder and `{control}` the target's control file. Install replaces
lines with the same key and keeps the rest of the file.

Check on a target card, or `zootr target check`, tests the setup and says
what's wrong: its app, mod folder, save folder and patch list.
`zootr target detect FOLDER` prints the target a folder pick would fill in.

![The Targets page, after a check](assets/targets.png)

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
too, when its files sit in a `romfs/` inside). Add them on the Mods page,
switch each on or off, and drag them into order. The page lays them out as
the game loads them: your colors and audio on top, then the seed, then the
mods, then the game. Under Defaults it sets the mods for new playthroughs,
and inside one, that playthrough's. On the command line, pass `shuffle
--overlay DIR` once for each, the first on top.

![The Mods page](assets/mods.png)

- Higher in the list wins: where two mods change the same file, the higher
  one's goes in. The Mods page shows each overlap under the lower mod.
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
share them with the Randomizer tab. Switch off In-Game Randomizer Tab on
the Mods page (`shuffle --no-randomizer-tab`), and seeds leave the tab out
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

Shapes the map doesn't name are hidden. Add `my-model/` on the Mods page
and generate a seed.

## The CLI

The app is also the CLI: run it with arguments and it skips the window. Each
release has the CLI alone too, as `zootr`. From a source checkout:

```sh
cargo run -p zootr-cli --no-default-features -- --game path/to/oot.nup shuffle --help
```

`--game` defaults to the dump set in the app, then `dump/oot.nup`.

| Command | What it does |
|---|---|
| `shuffle` | Generate a seed into a mod folder |
| `extract` | Extract the files zootr reads into the cache and print where |
| `target` | Add a target from a shared preset, print one to share, fill one in from a folder, or check one |
| `save` | Read, compare or edit a save slot by flag name |
| `colors`, `audio` | The palettes and music tracks a seed can use |
| `ap` | Open an Archipelago slot's seed, or connect the running game to its server |
| `census`, `items`, `exits`, `spawns` | What `shuffle` can name: every placement, item, exit and place to start |
| `model` | Export a model to glTF, or import a glTF over one as a mod |

`zootr help <command>` explains each one. Without `--no-default-features` a
build from source also has the developer commands, and uses the play
harness's targets in place of yours ([CONTRIBUTING.md](CONTRIBUTING.md)).
