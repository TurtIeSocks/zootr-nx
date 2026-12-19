# Changelog

What changed in each release of zootr-nx, newest first. Releases before
0.5.0 have their notes on the GitHub Releases page.

## [0.38.0] - 2026-12-19

### Added

- Water rows, read from limits.toml and arsenal.toml
- Step, drop and jump rows played by age; derive keeps its numbers
- --to prints the joins that put two spots in one part
- Name every hand entry that lost its derived entry
- `N of` in the rule language, with named groups
- One goal, read by the game, logic and progress
- Goal lines compare and take goals
- Grant Ganon's boss key once its goal holds
- The bridge and Ganon's boss key wait on goals
- Offer Ganon's Boss Key and the new bridge goals
- A text box for a goal setting
- Print a BoolExp's program from the running game
- Plain words for a goal, and a strip that follows a save
- Goal lines in the items state, and a goal_check command
- The Custom goal field says what it reads as
- A goal strip above the item grid
- A level of an upgrade line counts as a goal word
- Cards, the goal builder's view of a goal
- An `or` goal's progress shows each way, closest first
- The goal builder replaces the goal's text box
- The strip lists each way of an `or` goal
- A goal counts bottles and hearts

### Fixed

- Roc's feather lore text
- A frog song or reward's added grant counts as its own
- Count an `N of`'s ways exactly, so a huge one can't pass
- Check a goal from the command line when the seed reads it
- Read Ganon's boss key goal through the BoolExp getter
- A Skulltula Hunt gate turns Gold Skulltulas on in the world
- Link holds up Ganon's boss key from a goal
- The golden answers take the world's own forces
- The key's event binds every flow its get calls into
- A chest drops a turning get copy of each medallion and stone
- The goal strip says what's needed, not a count it holds
- Every item word reads, the Lens and our own items too
- A goal that doesn't read still opens in the builder
- A goal names any item the starting inventory does
- The goal builder's Add a goal sits on the right
- A shuffled Small bag fills its ammo on its get
- An Int constant in a BoolExp is an I32, as the game keeps it
- The constant test matches the program as it is
- A soul spins, as every pickup does
- A stone names a progressive line, not its first level
- A dedicated hint skips a copy the opening gives
- A dedicated hint names a progressive line by its label
- A needed stone skips checks Link has or can't reach
- The bug rock and bug grass drop their item on the break, not the lift
- A dealt bug rock lets no bug out on the lift

## [0.37.0] - 2026-12-18

### Added

- Links between the game's dungeon rooms
- Draw the links between the game's dungeon rooms
- Label the game rooms' links where they cross
- The game rooms' links as dots with a card
- A link a place its rooms meet, and an icon a way
- One dot a pit, lettered on both floors, and a click to the other
- Frog Songs, the frogs' five song rewards are checks
- One Frogs choice for all seven of their checks
- Hold the prize at Link's next level
- The dev panel's warps go by plain names
- A Common menu for the dev panel's values and quests
- A lens floor is a hole, so falls leave its edges
- A fall off a lens hole's rim crosses to a clear drop
- Floor zones, each room's floor cut by surface
- The Floor zones (game) layer
- Floor zones read their surface from the pause map's paint
- Objects in zones, every placement Link interacts with
- The Objects (game) layer
- Invisible walls, placed as objects with their footprints
- Invisible walls on the Objects layer
- Hookshot reach, the floor Link fires at each target from
- The Hookshot reach (game) layer
- The hookshot sticks in convex hulls too
- A hookshot target is whatever the tip sticks in
- Pull to what the hookshot sticks in
- A pull to an invisible chest pays the Lens
- Shuffle the boss doors
- Offer Boss Entrances
- Zones take derive's collision floors and unmeshed water
- One-hit KO, any health Link loses is all of it
- A Difficulty section with damage, enemy health and speed
- Scale Link's damage and each enemy's health and speed
- Damage, enemy health and enemy speed as sliders
- Enemies' legs keep pace with their speed
- The Difficulty sliders go lower
- Carry the hood's speed through hops and stops, as a slider
- The Randomizer favorite runs the Bunny Hood at 150 too
- Anju's Cucco Count, 1 to 7
- Big Poe Count, 1 to 10
- Mask Quest Done
- Ruto in Jabu-Jabu, a start past her meeting
- Skip Epona's Race starts with Epona won
- Start with the Scarecrow's Song
- A test course of stone blocks for measuring Link's limits
- Great Fairy Prices, a price block for her offerings
- Set a bone's rest translation
- Songs show a glass note in place of a medallion
- Thicker notes, tinted through both glass shells
- Notes stand 1.4 times the medallion's size
- Notes twice the medallion's size, brighter inner glass
- Slimmer notes, lifted in the get window
- Each note's heads etched with its songbook icon
- Stone hints say more, and no two say the same
- A read stone's check, and its hint under the check's area
- Gossip stones say where a shuffled entrance leads
- A read stone fills in its entrance
- Course rungs up to 5 m, two blocks stacked past 2.5
- Kaepora Always Flies (#1541)
- The stone bird over the castle gate names the Sun's Song
- Course gaps, lanes that end in a gap and a block past it
- Course gaps past the arena's width run north
- Course gaps rise to their landings, with steps for the child
- The icon file a soul's icon is drawn from
- Boss souls and Ganon's soul in the pool, and logic for them
- A Souls section in the tracker
- Repose and shrink a skinned model
- Each soul shows its boss, small
- A boss waits for its soul
- 23 building keys, and logic that asks for them
- Lock the buildings' doors in the game
- Name the files Impa's front door needs
- Hang doors in the open front of Impa's house

### Fixed

- A sold check slot puts up the Sold Out board
- Give the score test's links a floor
- The frogs say "Here, take this!" before they give it
- Tick the checks given at the start
- Start leaves out the drops No Pickup Texts marks
- The controller's ring shows on every control it lands on
- Start over when the pot's actor is remade
- Set the prize down on the ground, not in it
- A fall's wall test starts a step back on the floor
- No step back off a climb's face
- The X's drop is the hall's alone
- A link dot lists each way once, counted
- A gap across a fake wall is walked, not jumped
- Leave jumps and swims out of the room links for now
- Zones end where their surface does, and rock over lava is ground
- Draw floor zones lowest first, one see-through layer
- A target's housing is no hookshot target
- A target isn't seen from under the floor it stands on
- A pull lands Link under where it stops him
- Goron City's Maze Chest 4 asks smash or silver gauntlets
- Two chests take the hookshot pull derive found
- A taken breakable stays gone until it would respawn
- A break the hook copies is saved like the game's own
- The warp out of a boss's room asks his dungeon's inside
- A boss door takes Link however he goes through it
- Barinade and the Iron Knuckle start for a shuffled door
- A boss door takes only a Link who walks through it
- The warp out of a boss's room asks the same, doors moved or not
- The bridge to Volvagia waits for a Link who comes back
- Saving goes on after a shuffled boss door
- A boss left alive no longer stops the saving
- Link no longer lands off Bongo Bongo's platform
- Dodging Gohma no longer walks Link out of her room
- The way out of Gohma's room can't be outrun
- The Iron Knuckle's way out, nearer his door
- A face crossing a surface is cut even when its corners agree
- Cut a water's top only where its zone starts or ends
- Regenerate the bindings for the kept map commands
- Regenerate the bindings for the kept hooks command
- Read the hook's new taken.rs
- The mask salesman knows Link with the quest done
- Let the spend sim pass a gate by its edge's own need
- Her pen should hold as many cuccos as she wants
- The Poe collector names the points his prizes come at
- List the fountains' Pay among names under the 4-byte floor
- A stone says "Ocarina of Time", not "Ocarina of Time Item"
- A way moved to another door of its own area is never told
- Bump the AP contract to 9 for the Stone Bird Hint option
- The Stone Bird Hint needs Songs on
- The contract goes to 10, past Kaepora Always Flies' 9
- An added item placed by plando is dealt once, not twice
- A credit's value is two bytes
- The all-on preset turns on both soul shuffles
- A soul sets nothing as it's found
- Barinade's door stays shut without his soul
- Hit a spider on a house's outside wall from the street
- Size the lockable doors like the roomiest lender

### Faster

- Keep a map's zones and objects on disk
- Keep a map's hook reach on disk
- Ask a map's floors by where they lie when building its zones

## [0.36.0] - 2026-12-16

### Added

- Water levels and level markers in the rule files
- A place per water level for the Water Temple's parts
- The benchmark compares a need level by level
- Saria's gift with no scene under the Saria skip
- Class each chain lock by what it opens on
- Name each small-key door with a lock word
- Hand rules name the small-key door they cross
- Wall each one-room small-key doorway and cut its room
- Derive each dungeon's small key rules by the worst spend order
- The spend sim checks each filled seed against the worst spends
- The spend sim's worst player wastes keys with Link's own items
- Vanilla keys open the Fire Temple's loop door
- Write main stored plain, for a Switch 2 loader
- Roll the logic and shuffle settings at random
- A Randomize settings button with Undo
- Randomize settings rolls only what Archipelago offers
- Floor under deep water takes the Iron Boots
- An exclusion list in the extras, share code and favorites
- Excluded checks hold filler only
- The spoiler lists the excluded checks
- The Locations pane writes the exclusion list into the draft
- The tracker dims excluded checks and leaves them out of its totals
- A check's whole row moves it between the columns
- Barren hints, on the pause map's areas
- An area is barren off the Way of the Hero
- Ghost buttons as base components
- A tree of the app's nameable folders, and the file rules on for dev
- Two lint rules for hooks that bundle and memos that never skip
- A lint holds every import to its layer
- Seven routes and four features join the lint zone
- Hookshot Select, the Hookshot slot cycles between the Longshot and the Hookshot
- Two routes and four features join the lint zone
- The lint rules cover the whole app
- A lint rule keeps a component's groups apart
- A lint rule holds a component's groups in order
- The lands rule counts local state and a picked child
- The lands rule counts a local setter's uses
- The shell store holds each area's moments
- Rooms outlined, their links, and the edits behind them
- The map's Rooms layer, its room card and bulk check edits
- Name a room's parts in a part-name entry of yours
- Key doors are a layer of their own, each with its keys
- The benchmark judges a check by its whole need
- A dungeon's rooms keep the game's floors, and maps list their landmarks
- A Landmarks layer, and one arrow per pair of parts
- The dev layers' marks open the map's hover card
- Read and click the running game's inventory grid
- A dev header that names the place once
- Items grid, Quest Step in Values, one list for Warp and Actors
- A Show menu, a Follow icon, and Link's place in the dev header
- Open the app make release built
- Every area keeps its badge, at 0 when nothing's left
- Back walks the map's own history of panes
- The checks filter is a dropdown, on the map and the Checks tab
- The Show filter is a dropdown
- A size each for checks, hints and dev mode's doors and landmarks
- The background's key colours and picker share one row
- A padlock on an area logic says Link can't get into
- The checks and Show dropdowns sit beside their names
- The dev mailbox takes an item with the game's own take
- The dev grid gives and takes as the game does
- The card the grid gives stands the guards down at once
- An unshuffled ability is held from the start
- Every pane floors a line a new game holds
- Click a dev grid cell from the command line
- A drawn place reads hand-drawn baseline files
- Death Mountain Trail's rooms from the maintainer's drawing
- Hyrule Castle's rooms from the maintainer's drawing
- Shuffle the Magic Meter, off as the game plays
- Each part's fewest keys spent well, beside the worst case
- Name which new items opened each check
- Bench a seed without writing its mod
- Shuffle, hold and install a bench seed
- The map and checks load a seed source
- A bench store that follows the settings and the logic
- The map draws the bench seed at its step
- A Dev map tab shown with Developer Tools
- Ask what opened the checks of one round
- The bench store reads a pick's chain and a round's arrows
- The Dev map draws a pick's chain and a step's arrows
- The clock runs in every randomizer, with no setting for it
- A landmark's mark reads its actor, not only its needs
- The dev map's arrows leave the pictures' gold
- An ability word says whether a player reads it, with `root`
- Probe unmapped says why each check is off the map
- The Dream World's chests pin at each bed that leads there
- A Vanilla+ game keeps its gifts as the game has them
- Biggoron Keeps No Clock, and Vanilla+ has the time savers
- Room plans, each grotto and each room past its picture drawn as its own plan
- A check in a room pins on its room plan, where it stands
- Room badges open each grotto's and room's plan, and Follow goes in
- A room plan takes its place's own name
- Every count badge counts the hints there not yet read
- The Dev map's card reads a check's whole way in
- The mask shop sells out with masks shuffled, and the running man is always there
- The mask shop's sign names the Deku Theater rewards
- Add the Reverse Mirage Desert trick
- The Wasteland opens from the Colossus with Reverse Mirage Desert
- Four comforts every seed had are toggles, off by default
- The comfort toggles start on in an Archipelago game
- Return to Start is a setting, a card tells of it, the escapes go
- A Vanilla+ game gets the small bags with its first nut or stick
- A Vanilla+ game starts without the abilities' items
- Blue Fire Arrows, an ice arrow melts red ice
- The seen Bools a check's reveal sets, and the tracker's reads
- The seen poll marks a breakable's check when it breaks
- Reveal walk-up pickups by Link's reach
- The app marks and filters the checks Link knows
- A skipped check has its own icon and colour
- The known filter is a dropdown, on the map too
- An area counts its checks by how they stand
- The checks Link knows wear teal
- Decode R8G8 textures
- Keep each dungeon floor's water levels and states
- The game's dungeon rooms, from each floor's room mask
- The Rooms (game) layer and a dungeon floor's state picker
- Label the water levels L1 to L3
- Read which way the game draws each dungeon floor
- The map follows the game's way of drawing dungeon floors

### Fixed

- Judge the live bounds at every water level
- The bypass audit folds water level copies to their part
- Show a flag's source whose need can hold
- Say the water levels a check's rule holds at
- Check the water words of exits, rides and regions at load
- No fade-in before Saria's gift under the Saria skip
- Walking out of adult Jabu lands on the ice before his mouth
- Adult Jabu-Jabu opens once child has opened him
- Adult Link can't walk through Jabu-Jabu's shut mouth
- The Jabu-Jabu open preset's first arrival survives door shuffle
- Join each small-key door's two sides by a door arc
- Cross a lock that faces along its wall the other way
- The Fire Temple's False Door route into the upper Flare Dancer is real
- A block shuts the Shadow Temple's lift down to the boat room
- The Training Ground maze is a one-way chain to its center
- The Well's two locked rooms open only by their doors
- The Fire Temple's lock 5 gates the fire wall maze
- Push a door's leaves out across its doorway, not along it
- The bypass audit holds the items the shuffles add
- Keep the Training Ground's east climb off the hidden ceiling chest
- A get event that hands to a chat opens its chest's size
- Turn main green after the derived key counts
- Typing a new playthrough's name no longer reprices every source
- The store list test types its matches
- A click in the Locations list draws only what moved
- The sidebar's excluded badge imports the draft store
- Count only the room derive's files beside the keys file
- Global's draft read no longer goes through an empty run id
- UseDraft selects inside the subscription for a run too
- The targets notes and Save's complaint go when the page does
- A Check that outlives its card writes nothing, and the cards seed from the config
- Randomize loads the run's draft itself
- The map's actor list keeps its own name
- A ghost button's title is its name, not a native tooltip
- Check for last separately from ok
- The dev app signs on every start, so a restart can read the game
- The live log's lines keep their identity across a resize
- The spoiler's checks search runs once per change
- The checks list works its sections out once per change
- The move button counts its slots without building a list
- The memo rule leaves hooks alone
- Strict mode asks the updater once
- A failure after the card closed isn't kept for the next one
- A running install outlives the places that show it
- The HUD preview loads the hearts' sheet once
- The colors preview keeps its textures across tabs
- The starting inventory loads its arsenal beside its items
- A setting row skips looking for what it affects on redraws
- The load order shares only what it shows, not the mods
- A dev map error no longer rebuilds the dev map
- Collecting one check redraws only its pin
- A rebuild's request outlives its build going away
- A new session leaves the live log's rows alone
- A Play's ask made after its dialogs are gone shows nowhere
- A share string is kept under its own key, dots and all
- A share read that throws shows as failed, and can be retried
- A card finds its mark when a twin takes its pin over
- A card moves to its new mark before paint
- The frame reaches a route's own folder and no deeper
- Segmented's full stretches again and stays off the DOM
- An eye dropper pick that throws in onChange is swallowed again
- Segmented passes its className to the group again
- Wave 4's merged moves keep their places and their hints
- Wave 4's moved state keeps its old lifetime and derives once
- Rooms keep to their own floors, and their areas and links click
- The spoiler's virtual table keeps its header cells medium weight
- Landmarks, key doors and gossip stones ride the pin size
- The dev panel's Items grid fits its card
- The dev panel's Items grid draws the game's icons
- Bindings as the generator writes them
- The age and floor pickers' glass is rounded again
- Roc's Feather wears nothing of the Stone of Agony's
- The row test asks contains_key
- The grid keys our own items by their counts
- A shuffled Kokiri Wallet is our copy on the grid
- An item the base starts with and an option takes is held under the base's value
- An item no check shuffles counts once the save holds it
- The weeding reward needs its grass cut, the Kokiri Sword chest nothing
- The Great Deku Tree's meeting is cut where it happens
- The castle's map tests read its drawn zones
- The Forest Temple's falling ceiling room waits on the frozen eye
- The Forest Temple's keys file asks 5 for Phantom Ganon
- Volvagia's door takes the pillar or the Hover Boots, not a jump
- An alternative opener opens its check alone
- A check no gain opens alone takes any of the round's gains
- Leave the found-items setting to the maps that aren't the bench's
- A junk kind the trade takes whole stays trappable
- A random age opens the door and forest only on an adult roll
- The slingshot room, Navi and the Fire loop door only where needed
- The bench words each check's rule, as a seed does
- The map shows a grotto check where its mouth is
- A silver rupee stacked on another's pin is on the map
- Outside Ganon's Castle draws as an area, not a dungeon
- Checks past the picture's edge pin where their walk comes onto it
- The skipped field arrival leaves 7:30, not 6:00
- Sheik waits in the crater in any randomizer
- Every randomizer checks for the Kokiri Sword before equipping it
- A restarted store waits for the stopped one's undo
- A room plan whose drawing changes draws again, so no stale floor
- A room past the edge names its picture plainly, so it loads
- A check derive puts in no grotto pins in the one it stands in
- A room's badge counts its checks as an area's badge does
- Every Great Fairy fountain is a room plan, found once
- Horizontal scrolling on dev panel
- A card names the word its check's rule names
- The castle's and the trail's Great Fairies ask for the wall once
- A vanilla seed's test expects Zelda's scene left alone
- Ganondorf's refill, the mask shop and the lake's wall wait for their cause
- The mask shop, the warp pads and the fortress edits run in randomizers
- What a seed takes out of a map is gone, the Water Temple's wall too
- Gerudo Fortress Freed shuffles the card with the gifts
- Bump the AP contract to 6 for the Mask Shop Hint option
- Bump the AP contract to 7 for the Reverse Mirage Desert option
- A warp pad takes Link only in the middle of its light
- The well's camera wall pot stands alone
- A take during a get marks its holder once the get ends
- Golden cases say a comfort toggle is off
- The Return to Start card's table gets room for its row
- The frozen Zora shop waits for Morpha
- Read a twin's gate eagerly, and give the NO_TWIN pots their twins
- A Vanilla+ game keeps the city's own doors and scenes
- The game's own chests and doors stay as the game has them
- Add game/known.rs to the SOURCES list
- The known poll runs in play, on Link's map, a few spots at a time
- An older save takes back the marks it doesn't hold
- The bench's rows say they aren't known
- Known means seen and not got, and a trap keeps its disguise
- The known marks' spots drop the case main removed
- Maps and compasses leave the main fill two starting checks
- Doors and starts roll again when the pool wouldn't fit
- Say so when the folder added as a mod is the folder of mods
- Keep the link test off Windows

### Faster

- Mounting a Play's dialogs writes no store
- A run's closed dialogs mount when they first open
- A playthrough row draws when its own run changes
- A check row's index moving, or a write elsewhere, draws no cells
- The map's list search, tags and headings skip a check's change
- A check's change leaves the map's controls undrawn
- The spoiler's Checks tab draws only the rows in view
- The actor list draws at once, its distances on demand
- Slight rendering performance improvement for `link-spot.tsx`

## [0.35.0] - 2026-12-12

### Added

- A frame of the running game, its picture alone
- A relay, so a lead plays through the same server

### Fixed

- Leave a game an agent's run holds alone
- A new game doesn't flip the toggled overlays
- Adult Anju offers the item her check was dealt

## [0.34.0] - 2026-12-11

### Added

- The play server plays the Mac game too
- A start names the game it waits for
- Reach a game with no socket, as the Mac's
- The logic parser crate
- The check panel shows the way to a flag the check waits on
- The summed-up card shows every set the search kept
- The bean seller names the item his check sells
- A shuffled start rolls only where Link can leave
- Add the 3F Deku Without Range trick

### Fixed

- The potion shop shows the item its quest hands over
- The potion gift shows like a shop shelf item
- Spin the potion gift about up, not about the bottle's turn
- The LH Grotto's candlesticks need a fire source, not sticks
- The Goron City spinning pot needs fire or a lullaby-lit stick
- The schema keeps an era to child or adult
- Only the bomb flower breaks the rock before Dodongo's Cavern
- A soil's bug flag is set at the soil, not the map's root
- A bean's ride reads as planting it, not its soil's word
- The Colossus bean checks take derive's rules
- Restore styling to split button
- Hold a bagless Deku stick or nut buy when the bags are shuffled
- The carpet merchant's check sells once across map loads
- The bean seller's check stays ticked after a map load
- Measure a hookshot to the face its tip sticks in
- Read a box primitive by its own word, and pin a plain target
- Shadow Temple's Before Boat pots by the Hookshot
- Only the Longshot reaches the crater's pocket under the Fire Temple's doorstep
- The pocket's Longshot link cites the Hookshot's measured reach
- Settle Gerudo Training Ground's Pierre bypass
- Only the Hookshot to Pierre reaches the crater's Scarecrow platforms
- A pop out's bug report names the build
- Pin the Market Lost Dog where Link hands Richard back
- The hammer kills a Skullwalltula from 10 m
- Deku Tree basement waits on the lobby's web
- Bump the AP contract to 4 for the 3F Deku trick
- The ranch ends at its polytopes, not the boxes round them
- Link is in an area while his body touches its volume
- Move each polytope by its offset in its shape file

## [0.33.0] - 2026-12-10

### Added

- One form per report, prefills in their own fields
- A shortcut to the tower escape in Ganon's Castle's warps
- A dev-only render watch names what is beating
- Say how the save shows each event and boss defeat done
- Count a held-back source as one more thing to find
- Name where each event happens beside it
- Count items and events together as Needs N
- Bonooru's Scarecrow's Song as a static check
- Reinstall a seed from its report, every placement pinned
- Settle drift between a frozen seed's report and the code
- Stamp an install's version, and let Continue keep it
- Reinstall a run with this app, and show what built it
- A template for a share string or a seed, built whole
- Change seed replaces Reroll, with a share string or number
- A Share button on the playthrough page
- Restore vanilla game on Home, beside New playthrough
- Snapshots of a run's save folder
- Snapshot before every launch, reinstall and seed change
- Restore a run's save from a snapshot
- Progress reads the picked slot, else the most played
- Slot picker and Restore a save dialog
- Settings-only codes start with ZRS-
- Latest leads the slot picker, earlier slots are only viewed
- The Checks search box sits by the help button
- A Have filter for the checks Link holds
- Every Checks section folds, kept across restarts
- A wide Checks list spreads each row's actions across it
- The Checks search waits behind a button by the help
- How near each check is to Link, for the Checks page
- The Checks page sorts by how near Link is

### Fixed

- The tower escape needs a jump or the Hover Boots
- Keep the tower escape's Longshot scene
- Play the final battle and the ending whole
- List the tower escape shortcut on the world map's Ganon's Castle
- The tower escape shortcut lands as the game does, Zelda running
- List shortcuts by map text, and give items from a file of their own
- A pop out the display won't grow isn't asked again
- The tracker window stops re-asking for a size it just asked for
- The dev logic read keeps its object between renders
- Drift is measured per seed, not in one shared slot
- A draft overlay is kept per pair, not in one shared slot
- A clock that hasn't moved keeps the object it already gave
- A segmented picker that measured the same place stays put
- The scroll edges' no-marks default is one array
- A zoom frame compares equal to itself even with a NaN in it
- Give the stones and medallions once their boss is beaten
- Hold an event back until the game says it's done
- The menu's Report a bug opens the report dialog again
- The potion shop's quest ends on its last step, and says no bug
- Home's progress no longer shows 0 from an idle tracker
- Home's row menu opens on one click, and holds more
- Read a frozen seed's report only once a build is due
- The AP room's password eye stays put on press
- The Checks page and items read the slot progress shows
- Home stops looping between two measures of one run's drift
- The Checks list's columns keep their width while scrolling
- Checks stones follow the filter, and folds work mid-search

### Faster

- The map's pins, its stones and their fan are kept between renders
- Play measures a run's drift on the click, not every render
- Find a run's latest slot from file times, not every save
- The Checks page draws only the rows in view
- Tracker reads probe running games once a second, History once

## [0.32.1] - 2026-12-10

### Fixed

- 3F logic hover-boots
- Crate in HF needs swim
- Checks near Forest in SFM need swim/minuet
- A check's way prefers a door Link reaches
- DMT's summit path needs hover-jump past Boulder 3
- A boulder's item lies on the floor, not in its rock

## [0.32.0] - 2026-12-10

### Added

- A Time Savers section with four minigame toggles
- One Big Poe for Both
- Anju asks for one cucco, in English
- A sure win at the Treasure Chest Game, and one super cucco for Talon
- Dampe's first paid dig finds the prize, with no extra fee
- Open the bug issue without a report zip

### Fixed

- A golden case rolls its starts again until they beat the seed
- Anju's reworded lines skip a label the dump lacks
- The names table reads message labels from their tables
- Anju promises the item her check was dealt
- A spot a live area map lacks lands no one through any door
- Dampe's first dig on a plain soil digs it in place, not through the demo
- Child out of the Ice Cavern lands at Zora's Domain's arrival
- The runs' lock test waits for the lock to free before calling it stuck

## [0.31.0] - 2026-12-09

Archipelago games started on v0.30.0 can't carry on in this release: the AP contract went from 1 to 3.

### Added

- Offer the tricks and Roc's Feather
- One AP contract bump a release
- Pick a target's game version in the app
- Warn when a crash left the next start without the hook
- Offer the map and compass regions
- The world rolls each price, and the seed file carries it
- Offer Starting Age Random, rolled by the world
- Each choice option carries its AP name
- Offer Mixed keys and Random shop slots, rolled part by part
- Golden and the world's tests carry each part
- Read a 1.0.0 game with 1.0.0's offsets
- Score the benchmark on maintainer-verified rows alone
- Offer the dedicated hints, answered from the multiworld
- Toasts, and a CommandError for what the backend already logged
- Requests toast their failures unless they say inline
- The crash screen's error goes to the app log
- Toast a generation off its page, and split the seeds error
- Count which page holds an unsaved bar
- Errors only, a Logs dot and Show in Logs, and gold dots for drafts
- The Targets and Save Editor dots outlive their pages
- Keep playthroughs beside the history
- The trim spares the seeds runs point at
- Migrate History's installed and starred seeds into runs
- The app's commands for runs and their drafts
- Build the bug report zip
- Save a bug report zip from a command
- One Report a bug, and the old ways folded into it
- The seed stamp names its colors, audio and mods
- What a run's seed builds with, and a reroll's wiped save
- A scope names the Global draft or a run's
- A build can install onto one run's target
- Generate, reroll and restyle a run
- The plando's options and the colors catalog take a scope
- The world rolls the dungeon entrances itself
- Replace a save folder with a copy, keeping the last one aside
- A target takes a run's save from a {save} env line
- Swap a run's save through a target's own folder
- Launch a run, copy its save back on quit and at app start
- Read a door an enemy counter holds shut
- A run's lines carry its id and go to its own app.log
- A run's generate, reroll, restyle and launch log as the run's
- Tell where a run's save is now
- A bug report about one run
- An install onto this machine's game makes a test run
- The maze's right side opens by the lava room's west door or 2 keys
- A store of the playthroughs
- The sidebar, breadcrumb and Find follow the open run
- The Playthroughs page and its creation dialog
- The world rolls the overworld's doors, mixed or decoupled
- Each silver rupee is its own route, and its counter opens the door
- Run actions that generate, reroll, restyle and launch a run
- A run's menu with Change Target, shared by its card and page
- Play inside a run
- Drift follows the scope: a run's seed, and Apply to This Run
- Replace an Archipelago run's slot file before it starts
- Tell the run that's playing by its target's stamp
- The status names each target's run, and the header's dot follows it
- Checks, Items and the map follow the open run, live or from its save
- Live and Timeline wait for the run to play; Spoiler by the run's seed
- The Save Editor edits the open run's save
- The map's dev cards, rescues and Archipelago follow the run
- A run's Logs page shows the run's own log
- Report a bug in a run packs that run
- The live watch follows the open run's target
- The Save Editor keeps pending edits per run
- A dungeon's exits are no way into an area
- The maintainer's play joins the Colossus statue's outside hands
- Global pages say they set the defaults for new runs
- Mods get a page of their own, in Global and in a run
- Inside a run, Reset to This Seed
- Fill a target in from the shape of its folder
- Check a target's setup in plain words
- Zootr targets check, to test a target's setup
- A check_target command for the Targets page
- Check on each target card
- A detect_target command for the first launch's folder pick
- A first-launch stepper in place of the welcome screen
- A banner on the first run's Randomizer pages
- The Playthroughs page says what a skipped setup still lacks
- A playthrough's note reads as its description
- The New Playthrough dialog's Archipelago slot file is optional
- Rename a playthrough and edit its description on its card
- One Generate button per run, on its card, with the seed box
- More room under the way back in a run's sidebar
- Shuffle the starts in Archipelago
- A playthrough's states and default name in the app's words
- A playthrough's mark, its progress ring or its state
- A playthrough's hero for every state, and one Settings section
- Playthroughs as Continue and grouped rows, and a dialog with sources
- The wordmark is the app menu, the foot has one status row
- A scope banner on every settings page, and the Mods page as a load order
- New playthrough with these on a locked settings page
- Draw a choice as a switch, segmented control or select from its schema
- The sidebar's Defaults group, and the run as its own Play item
- Each playthrough's progress from its last save, and its launches
- Every started playthrough's ring reads its progress from its save
- A started playthrough's page shows where the game stands
- Each check's Holds reveals on a click, the Spoilers switch goes
- A game with a builder is played through it, never from a build folder
- The flag map traces Triforce marks to what they set
- One ability word per song
- A song spot joins an event proxy's setters
- Song of Time blocks by their sign
- A way inside a check's area, from its doors
- A check's needs are its area's door, then its area's way
- The check panel and the issue form show the area's door
- `zootr target detect FOLDER` prints the target a folder pick fills in

### Fixed

- Pin a hand rule's part by its spot as well as its letter
- The Deku Tree compass alcove is settled, no longer a guess
- Roll an Archipelago seed's prices on the export's seed
- Let an Archipelago seed start adult
- AP contract 2 for the new options, and the adult preset
- Leave Zelda's Notes out of a 1.0.0 seed
- Size a 1.1.1-stamped name as the build's own file
- Rewrite the schemas for Roc's Feather
- The Shadow trial's switches by the maintainer's playtest
- Gerudo Training Ground as the maintainer played it
- Leave the fortress cell pot's twin out
- One pin for the Boulder Room's stacked silver rupees
- An adult start boots adult wherever it lands
- A scene a graph asks for by name keeps its gold block
- The pause menu's child test answers in w1, so an adult wears his tunics
- A launch writes its own target's settings lines
- An arrival sealed under the floor lands nowhere
- Adult dives the lake's tunnel only once the domain thaws
- The chest's roof in Gerudo Fortress opens to the Longshot, Hover Boots or the jump with the Hookshot
- A given Scarecrow's Song comes with the take its card replays
- A Scarecrow's Song no Bonooru taught gets its melody and take
- A run list is always made for a folder
- Refuse to delete a seed a run points at
- Name the run's seed helper apart from generate
- A reroll wipes the save only once its seed is built
- A fighting Deku Scrub needs what lifts it out of the ground
- The contract takes the dungeon entrance option, and logic/mod.rs stays under 1000 lines
- A Gold Skulltula's token stays where it died
- Any projectile trips a Gerudo Training Ground eye switch
- A door's set starts where Link stands coming in, and a hookshot pull is seen from any floor
- The Silver Gauntlets chest opens from the Mirror Shield hand too
- A shared target's hidden fields are shown and confirmed before it's added
- The upper Anubis room's enemy counters clear on the fire trap's kills
- A dump run leaves the AP export to a newer run once main moves on
- A door's lattice bars one side only when each side numbers its own
- An enemy counter's air wall is its door's other leaf
- The app's tests stub run_progress and the timeline, and one loader reads a timeline
- An adult holding both bracelets sees the Goron Bracelet
- Refused floor rising into a level gap closes it
- One ask for Reroll and Delete, a hamburger run menu, and a clickable Continue card
- Generation's toast shows on every page, with Stop and the right step count
- Toast a run only while its own step list is off screen
- Gohma's door asks nothing, her fight lives on her checks
- Tick the Treasure Chest Game prize by the game's clear flag
- A started run's launch steps show on its own page, not in a toast
- A reroll wipes the save on loan in the game's folder too
- The Deku Tree's 3F waits on the ivy's Skullwalltulas
- Zora's River's gifts stand past the boulders at its mouth
- King Dodongo's door asks nothing, his fight lives on his checks
- Barinade's door asks nothing, its fight lives on its checks
- Phantom Ganon's door asks nothing, his fight lives on his checks
- Volvagia's door asks nothing, her fight lives on her checks
- Bongo Bongo's door asks nothing, his fight lives on his checks
- Twinrova's door asks nothing, her fight lives on her checks
- A run moved to another target leaves no save behind, checked by random play sequences
- A loan remembers its folder, and a copy back compares saves
- Hold a launching game's target as running until it quits
- The plain Play holds its target as launching until the game quits
- The checks list is the only thing that scrolls
- Watch a swap target's game that outlived the app
- Keep a save write and a launch from overlapping
- Save set and give respect a running game and a lent folder
- Lock the runs' folder across a load, a change and a save
- Flush save copies and kept files to disk before they count
- A second launch of the installed app shows the first and quits
- Adopt a folder only when it was saved on the run's seed
- One loan per save folder when targets share it
- Prune old set-aside saves at the app's start
- Bump the contract for the chest game prize's clear flag
- The exported world carries contract 3
- Child Link reaches Darunia only through his door
- The Lost Woods dive swims out of its pool onto Zora's River
- Settle the Lost Woods dive's way out by the maintainer's play
- The crater's child pots by the Goron City door are impossible until Both Ages' Hover Boots
- A launcher profile's mod gets the same hook patch every seed
- A graph that only starts its scene is the scene's once guard
- Skip the Great Deku Tree's death whole, Emerald after it
- A scene that faded back in itself loses its caller's fade-out
- No fade to black between Saria's wave and her gift
- No camera swing as Link first enters Hyrule Field
- The lake owl's ride lands by map change, not his landing scene
- No fade to black into Saria's wave either
- The Master Sword's discovery never starts under its skip
- Hyrule Field opens on its morning sky under Skip All
- Cut Saria's gift scene to a plain get window
- Run the field's first entry in the bridge's arrival
- Never call Saria to the bridge when her scenes are cut
- The Boomerang fetches the Graveyard's heart piece
- The launcher profile test writes its mod folder as JSON
- Don't show `where` on map
- Rederive Zora's River's child map
- The fountain's floes ask for a jump or the Hover Boots
- Hand links over a running jump keep asking for the jump
- A child hookshots or floats to the crater's pots by the Goron City door from the Bolero pad
- Buttons come back as soon as a launched game quits
- The dev app signs only a new build, so a restart keeps its seed
- A shuffled Kokiri Wallet starts Link at no rupees
- Name the Poe collector's bottle and the archery prizes by the remake's thresholds
- A rupee the wallet has no room for still ticks its check
- A Gold Skulltula hidden in a crate pops out when dealt a stepped item
- Leave Forest Temple's arrow refill pot out of the shuffle
- Rederive the actor kinds for the arrow refill pot
- Rewrite the kinds schema for the moved kind
- Count one pot fewer now the arrow refill pot is left out

### Faster

- Hold far less memory in the export and its tests
- Sum a pool row from its changes, not every assignment
- Check the derived areas two at a time
- Settle each way of wording a rule once per seed
- Hold the dev dump for the whole test binary
- Read the flows through the dump's hold

## [0.30.0] - 2026-12-08

### Added

- Audit every derived gate for a way round it
- List every check reached holding nothing
- Benchmark derive against the hand rules it was overruled by
- Tell floor the navmesh leaves out from a pit

### Fixed

- Shut the Dodongo's Cavern leaks the bypass audit found
- Rederive Goron City's spots after the maze wall
- Simplify the words a check card shows
- Shut the Shadow Temple pit door's walk past its locks
- Shut the Spirit Temple leaks the bypass audit found
- Shut the Forest Temple leak the bypass audit found
- Shut the Fire Temple leaks the bypass audit found
- Wall the Lizalfos room off from the torch room in Dodongo's Cavern
- Split the Training Ground statue room's walkway from its floor
- Judge held-out entries by reach
- The race's end room doesn't walk out into the graveyard
- Settle Fire's maze chamber locks as ok by play
- A jump over a pit asks for a jump, and a drop into deep water swims
- A Cucco glide asks for lift
- Finish ends the run only for the start that began it
- Lake Hylia's grave over its grotto is pulled
- A bean leaf's shot must see its Gold Skulltula
- Close the Bottom of the Well's lens wall and coffin room leaks
- Ask for the Forest Trial's silver rupees and the Spirit Trial's Armos
- Ask for Spirit's Boulder Room song, false door and Lobby climb
- Close the Water Temple's lobby current, boss door and gate pots
- Ask a blast for the Shadow Temple's triple skull pot Skulltula
- Set a placed flag in the part of its room its spot is in
- Ask the Deku Tree's platform hops and its torch room door
- Ask the Hammer for the training ground's hidden eye switch
- Spirit and Deku rules from 2026-12-07 playtests
- The Deku Tree gate Skulltula's token needs a jump
- No backflip over the fence to the DMT heart piece
- No shot from the Forest Temple's hall opens its east grate
- The Kokiri Forest stream's raised rupees need a jump or a swim
- A drop into Zora's River doesn't carry Link past the boulder
- The Fire Temple's near boss pots need the Hookshot
- The Hover Boots don't reach Goron City's grotto platform
- The windmill's ladder asks the Longshot
- The well's coffin room asks Zelda's Lullaby
- The Skulltula above Dodongo's Cavern asks the hammer
- Say what move's hour is read from, and why face missed
- Fire the hook, cast Din's Fire and aim at the live target
- A stalled go says what stands in the way
- The card says how Link swims and how a hook fires
- Din's Fire doesn't reach the Deku gate Skulltula
- The child's Boomerang doesn't reach the Spirit lobby Skulltula
- No Hookshot hop from GTG's maze ledge to the hammer room
- The Shadow Trial's Like Like pots ask the Bow and a fire
- The Forest Trial's high candle asks an arrow, not the Hookshot
- The Shadow Trial's core asks the Golden Gauntlets, not the Hammer
- A use that marks its placement's own check came to something
- Say which things' checks are already taken
- A hook says whether it fired, by its tip in flight
- Turn Link within a few degrees of the target
- A movable block asks push
- A block parts its floor, not its room
- A crawl's end is the room it leads into
- The silo's heart piece asks push
- The Gohma Skulltula's count asks the stick bag too
- Roll each region alike, and Lake Hylia is one
- Cut the AP export PR from main's tip
- Cut the export PR again when it conflicts with main

## [0.29.0] - 2026-12-07

### Added

- A check's Needs opens in place to the way, what Link has and lacks
- Hyrule Castle goes live
- The Desert Colossus goes live
- The Graveyard goes live
- Gerudo Valley goes live
- Zora's Domain goes live
- Death Mountain Crater goes live
- Kakariko Village goes live
- Zora's Fountain goes live
- Zora's River goes live on derived rooms
- The Temple of Time legend names where each medallion is
- The Temple of Time reveal names the arrows and the ocarina
- Mido and Biggoron name where their swords went
- Carry an AP game on across an update under the same contract
- Words for reading Hyrule Field's notes 7 and 11
- Hyrule Field goes live
- A word for getting past the Gerudo Fortress's guards
- The Gerudo Card keeps its locks once the fortress is live
- Gerudo Fortress goes live
- The Haunted Wasteland goes live
- Take Outside Ganon's Castle live
- The Dream World's rest room chests, by their rush
- The Both Ages toggles join logic
- Both Ages moves to Logic & Access
- A bean ride lets Link off where its leaf slows
- A check a bean leaf reaches at a stop is reached from the ride
- Link's marker and the map and tracker backgrounds take an opacity
- Let any session read the game the maintainer plays
- Let any session read the game the maintainer keeps
- Open the pop outs again at launch
- Explain lists the gap hops a part joins by
- Write each grotto under its mouth into its map's spots
- Say which grotto holds each check and stone
- Draw a grotto's checks and stones at its mouth

### Fixed

- A moved door lands at its target's spot in a live area
- Pass the map consts as they are in the valley landing tests
- A placement's hash finds that placement
- A warp onto a point watches for the game's throw-back
- Item takes the boots by a player's words and says which pair Link wears
- The ocarina plays the Scarecrow's Song, the melody the save recorded
- Face finds which way Link faces before turning him in water
- Give nothing before a file loads or while an arrival waits (#1090)
- A request waits out an arrival's black (#1090)
- A hook's shot is a hit only when it pulls Link
- A hook's pull counts height too
- Each step's cue waits its gap from the cue before it
- A hint names its place the way the game's English does
- A hint keeps the voice its line opens with
- The Ocarina of Time hint follows its progressive line
- The Temple of Time reveal's hints read as whole sentences
- Ganondorf's hint fits the one page a subtitle shows
- Mido's and Biggoron's hints read as whole sentences
- Check the contract's game-named parts with the dump
- The child climbs down the drained well
- The adult climbs the burned village's windmill ladder
- The adult potion shop's shelves sell from the counter
- The adult hops the floes to the Ice Cavern's ledge
- The child fountain's hidden cave pots are impossible
- The valley's crate ledge and Octorok grotto chests
- Name Dampe's race flags for the graveyard's repeat chests
- Dampe's lines name the ammo his chest's Red Rupee copy gives
- A live room's check takes over from its source
- The Lake's islet, crawlspace and lab crate once the field is live
- A shelf holding the beans' pack takes the bean's caption
- Give a ride the settles around each of its legs
- Game Over's Try Again keeps progress since the last save (#551)
- Try Again brings Link back where he last entered the map (#551)
- Attacks name the Biggoron's Sword by its word
- Every give of the Scarecrow's Song records its melody
- A start with the Scarecrow's Song gives it again in play
- An adult start holds the sword it was given
- An ocarina a holder drops tilts in its own pose
- A flying pot's take reaches where it broke on Link
- A holder's own stand-in finds it at any distance
- A new game unticks the last save's checks
- A child reaches Kakariko's back yard with a cucco
- Rock steps take Link down to the Gerudo Valley grotto ledge
- Link drops off the Nocturne pad's ledge into the graveyard
- An idle Randomizer page sets no text, so it stops blinking
- Lend into the files a mod points Link at
- The Nocturne pad is open ground, not a fenced ledge
- The plain bow row names the Bow, not Ice Arrow
- Zora's Fountain's scarecrow chest takes the Hookshot to Pierre
- A gravestone takes the Power Bracelet to pull
- Every painted copy measures as its host's mesh
- Measure the Bombchu Bags and Magic Meter as the build shows them
- A lying step drop becomes the next step where it lies
- The back yard rule goes on the Odd Medicine building's pots
- Build floating pop outs unfocused
- Charge a step's actor for the drop it gained
- Wall the Goron City maze's south pocket shut
- Ganondorf's room asks for the Longshot, for the collapse
- The collapse also takes walls down, so the goal asks for smash
- Pose a skinned model by every bone its clip moves
- Compensate a parent's scale as Maya's joint does
- Dodongo's Cavern's switch ledge waits on the torch room's door
- Refill Link before Ganondorf when his scene is skipped
- Wall the graveyard's graves off from Dampe's race tunnel

## [0.28.0] - 2026-12-06

### Added

- A button two steps in a row name stays down between them
- Item puts on only what Link holds, and aims it in one call
- Use picks its way by the target and closes what it opens
- Shuffle enemy kinds by habitat, behind the Enemies setting
- `defeat` asks for what beats the kinds the seed drew
- Room flags an enemy sets say `defeat`, with its placements
- The spoiler lists each swap by area and room
- The Enemies settings are experimental
- Warp goes to a map spot or a target, holding values through the load
- Around answers from the placements, the navmesh and the live actors
- Name how long a warp and a use may take, and find's check
- Around, read, find, warp, go and use reach the game
- Name the check on the dev panel's actor rows, and search by it
- Show the dev search's tags as chips under the search
- The budgets and checks the play server's last tools take
- Move, face, act, press, item, ocarina, push, slay, apply, play
- Link's attacks are a logic file
- Breakables need what the damage model says breaks them
- A breakable check needs what reaches it
- A -high word for what breaks a holder up off the floor
- Set writes a number array
- A given Scarecrow's Song comes with L R L R L R L R
- Small rocks need what the damage model says breaks them
- A seed can leave the Randomizer tab out of its code patch
- A Settings switch for the in-game Randomizer tab
- A rule in words drops an `or` branch another one covers
- Enemies need what the damage model says kills them
- Enemies that fight some way the model misses stay guesses
- An enemy out of melee reach needs what kills it from there
- Gold skulltulas need their kill words
- Bosses and phased mini-bosses get hand rows
- Anubis falls to fire alone, as play says
- Enemy rules read their kill words, and hurt goes
- The Spirit Temple Anubis rooms open by their fire traps
- Climb a ladder or a climbable wall by its placement
- A climb tool that rides a ladder or a climbable wall
- Point use and go at climb when they meet a ladder
- The climb pointer lives beside the kinds it speaks of
- Judge the ride by its highest look, say why each ends
- Fire-arrows, ice-arrows and light-arrows are ability words
- Shorthand words for groups the rules repeat
- A place's source can give a flag
- Add all/none button to map layers
- Maps and compasses pick where each copy lands
- The play server knows its build and refuses another's start
- Name the items that turn the meter on
- Every shelf item takes one size, in every shop
- A warp pad out of Dampe's grave until Link owns a Hookshot
- Dampe's lines name what his Hookshot chest holds
- The Kokiri shopkeeper's Deku Shield is a check, given once
- Shuffle each age's start, and warp back to it

### Fixed

- Keep Kaepora's rides under his skip
- A use earns its word only when it came to something
- A door's load is not something a use closes
- Item keeps Link's count, gives nothing to aim, and counts its shots
- Use reads its map once, and a pickup keeps its frame and close
- A close lasts as long as a chest takes to open and say its get
- Item refuses a word that names no item as that, with the closest
- A close keeps its twelve presses, and a chest's wait for its window
- A gone pickup fails as collect says, and fired is absent when unknown
- Item takes what the menu puts on, and says so of the rest
- A load during a chest's wait closes nothing, and reads as a load
- The spoiler and dev slay draw with the seed
- What live play on a slot found in foreign spots
- The Flare Dancer stays out of the draw
- Around lists every placement once and leaves out what Link carries
- A warp to a target resolves it before writing the held values
- A held name the game lacks is refused as typed, before anything
- A warp to a target decides where Link lands before writing
- Around leaves out only what stands inside Link, and counts it
- Hook five functions so an ahead-of-time build can lift them
- Read the Baba drops file for its field offsets
- Hook the drop reader, not its two calls
- A run's end stops its steps before any call says why
- The play tools refuse bad names before the game, ids read as text
- Go with use says what the use came to, and reads never guess
- The last tools refuse what they can't, and say what they did
- Each item word find lists is given or says what to pass
- A breakable is broken from the floor just over its root
- A breakable behind an obstacle it pays is broken from there
- Loose pickups and switches find the floor just over their root
- A check standing in a part closed off pays what closes it
- The Shadow Temple's skulltula near the ship takes the scarecrow
- A held song's scene gets long enough to end before B
- An apply an event halted says how to go on
- A start's give takes the words apply's give takes
- One wording for a give that is no item, and review's small items
- ReDeads are mechanic kinds too
- Koume and Kotake need the Mirror Shield alone
- Link by the end of a climb is at it, not 3D within a metre
- A shop slot over a counter is bought from its room's floor
- The soil Gold Skulltulas pop to bugs from a bottle
- Zora's Fountain's floor heart piece takes Iron Boots and Zora Tunic
- Lake Hylia's tree Gold Skulltula takes the Longshot
- Lake Hylia's lab crate Gold Skulltula takes Iron Boots and Hookshot
- The Goron City pot's heart piece needs its torches lit first
- A source records that it gives a flag when it's read
- The lost dog waits on the Kakariko gate
- The Happy Mask Shop opens with the Kakariko gate
- Read a manifest that names mods by their id
- The queue reads a manifest that names mods by their id
- The arsenal holds Roc's Feather
- A flag need finds its giver under the flag's name or its hash
- Only a chest takes an ammo swap
- Magic jars wait for the Magic Meter (#907)
- The Kokiri Sword stands straight up on the ground
- The Kokiri Sword leans off the shelf, as the Master Sword does
- The ocarinas tilt in their own pose as they turn in a get
- A chest dealt the Master Sword holds it up turning and leaning
- A shuffled silver rupee stands upright, as the game's does
- Impa's heart piece needs the summit owl and Din's Fire
- A word that only names a shorthand word reads as its items
- A held map or compass brings the started items' filler
- A seed without logic keeps each map and compass in its region
- The menu's page lists are the game's own pouch table
- A Business Scrub stuns to any hit its damage table lets through
- Any shield sends a Business Scrub's nut back
- A start for another build is refused before its names are checked
- The server's own build is one plain word, and small tidying
- The race's ever-got question keeps its cases
- Magic jars wait for any magic, the chests for the meter (#907)
- Tall shelf items shrink to fit, and key copies measure as their key
- A shelf item with a lean pose leans first
- The Megaton Hammer stands angled in its own pose on a shelf
- Shelf items hover over their plank, so its lip shows them whole
- The Kokiri Sword chest needs a jump (#908)
- Press plays every step in a paused menu and says it pressed
- A menu call's later steps keep their spacing
- A press cut short in a menu waits once, not twice
- Press's menu line says what is known, and a test spans the call
- A long model on a shelf is sized by the box's width alone
- Read the vanilla adult start from Spawns in the check's tests
- Leave shuffle-spawns out of the Archipelago world

### Faster

- Around reads the ground in tens of milliseconds, not seconds

## [0.27.0] - 2026-12-05

### Added

- Base64 is open to other crates
- A run has boxes, frames, answers and a report
- The app can take the controller for its dev panel
- Dev takes the controller's buttons and reads what's held
- The dev panel takes the controller while a click has it up
- The controller moves through the dev panel and presses its controls
- The mode menu's picks get a controller path in the dev panel
- One target for every verb, a hash, a point or a name
- Find, the exact names the other verbs take
- Play says what it did, and refuses an event the game lacks
- A move, a song, a weapon and a push's way read from JSON
- An apply and a value print themselves
- A bounds reader hands back the dump it was given

### Fixed

- A frame id is this run's, once
- Old runs are pruned, never a live one or a stranger's folder
- A read that fails for good drops the connection
- An act that never saw the screen quiet leaves it busy
- A refused call does nothing, and its reads are timed
- Answers cite frames by name, and a run with no slot has no report
- A run that can't keep its files gives its slot back
- The game's input lives as long as its connection
- A call refused for its arguments never reaches the game
- An overlay steps aside for the fullscreen game's title strip
- An app's take ends on its own once the app stops renewing it
- Pop outs close with the main window, so the app quits
- A move's and a push's clock hour and time are checked in the library
- Play sends any event, and offers the dump's like it
- A name the map doesn't place says what it does place close
- Every target takes a point with a leading minus
- A point is three finite numbers
- Find says where it looked, and lists a start's own words
- Shop slots stand in their shop's part
- Name the stand-ins map for clippy
- Every shuffle sells every shop slot
- A hash past i64's max no longer reads as broken TOML

## [0.26.0] - 2026-12-05

### Added

- Read a check search's tags in dev mode
- Narrow the map's pins and badges by the list's search
- Find where the game's window sits on screen
- Floating and docked pop outs
- Floating pop outs are non-activating panels on the Mac
- The mode menu is a system menu, so a collapsed pop out can open it
- Count the left stick's clicks and hold the minimap hidden
- Overlay pop outs, placed on the game's picture
- The overlay page, its look, and the minimap
- Map dev mode is one switch for every map window
- The mode menu's docked sides go into a Docked submenu
- Close in the mode menu, and one mode button on the dev panel
- A map's Look can fade its controls until hovered
- Overlays live with the game
- An Overlays menu in the Mac menu bar
- An overlay being arranged shows its edges and resizes by them
- The minimap always follows Link, at his age
- Overlays snap to the game's edges while arranging
- The minimap opens a check's card in a drawer beside it
- An overlay steps aside for a window over the game

### Fixed

- The search's tag hint is a Tip, not a native title
- Give the windmill's check whether Link holds the song
- A panel never changes shape, so switching modes reopens it
- Make and unmake panels on the main thread
- A floating pop out leaves the game its key window
- A click on a floating pop out gives the game its key back
- A floating pop out takes key only to type, so clicks never flicker
- Hand key back to the game without the panel blinking
- The game's window is its largest, not its front one
- An overlay made before the game is seen takes its spot later
- Overlays stay visible while there's no game
- The minimap pop out gets the app's permissions
- A pop out's mode menu opens over the fullscreen game
- A late overlay spot waits for the game's window to hold still
- Give the game's minimap back when the app attaches
- A pop out's Look background shows behind the page
- An overlay wears no window shadow
- A map overlay's controls fade by where the cursor is
- The Overlays menu builds on Linux and Windows
- The minimap's drawer fits its card
- The minimap's drawer closes as a window, not a panel
- An overlay on a second monitor knows when it's hovered
- The sweep's always list names the areas' derive test as it's called now
- The table credits a name by its hash, so every seed fits
- A pouch name the same as its drop is written once
- A slow start is never taken for a stuck arrival
- A report too long for a link goes on the clipboard

## [0.25.1] - 2026-12-04

### Fixed

- A pickup's pouch row names the instrument it wears too
- Let the day end when a seed never crossed Impa

## [0.25.0] - 2026-12-04

### Added

- The cursed skulltula family names each token reward

### Fixed

- Keep time by the game's system tick, not the counter registers
- Wait 5 s for an arrival before rescuing it
- Read a rescue's stuck arrival from the game when its rows lag

### Faster

- The cheat writes once, not every frame

## [0.24.1] - 2026-12-04

### Fixed

- An area's warp menu opens without dragging the map
- The snapshot knows the diary toggle

### Faster

- A verdict reuses the warp's level when the waters are off
- A level keeps what its graph worked out

## [0.24.0] - 2026-12-04

### Added

- The build packs the hook into its rooms
- Six more rooms for the hook, far7 to far12
- Skip FreeType's unused drivers and pack into their code
- A deadline on the bridge to the running game
- One deadline for the game's memory and its buttons
- A process can name its session and its game once
- Dismissing text says how many presses it took
- Zootr quit quits the game on this session's slot
- The nightly release waits for the dump tests' sweep
- The server's frame, and state as its first tool
- Serve over a stream only the protocol writes to, and stop once
- Start files, read into one start
- Check a start before a player is spent on it
- Start and finish a run, and end it once however it ends
- A start's seed takes every option that makes the seed
- A hold kept with the queue alone, that a blip doesn't lose
- Turn the map's dev mode on and off
- Dev mode shows every check, seed or not
- Warp to a check or an area from dev mode
- `--side auto` warps where Link can use the thing, by default
- Both warps pick their spot from one split button, Auto first
- A warp spot picked in any window leads in every window
- Read the game's clock, on the map and in the dev panel
- Pick the colour behind the maps, in the map's settings
- A warp turns Link to the mail's yaw, frame by frame
- A warp by a thing turns Link toward it
- Tracker sections pop out onto windows of their own
- JSON Schemas for the logic files, for the editor
- A check's schema by its shape, so an error lands on its field
- Every value in the logic schemas has hover text
- What the solver adds to a check comes from one place
- A check's waterfall, its rule's source, and overrides
- Dev mode reads the checkout's logic, colours pins by rule and shows the waterfall
- The item sets that get a check, cheapest first
- A check's card in dev mode sums up the item sets that get it
- An undealt check's card reads its whole logic, and the sets say they're the cheapest found
- Dev mode warps to every map, room and area share of a map
- A dungeon room with no door warps beside its own placement
- A size for the checks, and the legend as layers
- A hidden layer comes off an area's count too
- The stones pick how they speak, and Dampe's diary names the Hookshot

### Fixed

- Dev step waits for the step's event to end
- The age button reads the typed age answer
- Set prints what it learned when it fails
- A failed set hands back its cause untouched
- Running out of time is no unreadable actor
- Dev slay and mem actors end on time
- A warp out of time is not tried again
- Mem actors sets no total time
- A game that stops answering ends the actor walk
- A placed seed says so even when its record fails
- A connect to the game never waits for ever
- A game with a full queue counts as up at once
- The test threads get 8 MiB of stack
- The bridge reads a reply the game sent before closing, on macOS
- The run never leaves the line, and each call ends with no deadline
- A broken standard error can't crash the stop or hold the exit
- Serve only where calls keep their order, and test it through the SDK
- The tool list checks out with LF on every OS
- A failed session says so, clock has its shape, tests wait on events
- A start's defaults and goals are checked by value
- A single value for a list option joins the standard list
- A start is read only from its own folder
- Each bad name refused once, by the list its path uses
- The check reads the seed's build, and the small ones
- The check reads a start's seed options once
- The seed step passes on the start's number
- A game is the run's only once it launched it, and an end waits for the boot
- A queue that can't be reached isn't a lost turn
- Every step that writes to the slot checks the hold first
- The grant is whole or it isn't, and leaving the line says how it went
- No slot held idle, and an end stops the renewals
- One kind of end, which runs once even if it panics
- A start's random colors and music come from its own seed number
- Smaller ones from the reviews: deadlines, notes, cancels, words
- A step on the line never waits for an end under way
- A start's seed options are parsed once, and QUIET goes
- The ends wait for the seed, and no keeper outlives an end
- Start refuses off Linux, before it joins anything
- State settles first, then reads the map it judges on
- A line holder that meets an end answers with that end's reason
- The boot doesn't hold the record through a quit
- A pickup's pouch row names what its item wears
- A warp's side is by the way the thing faces
- Auto judges a spot at Link's feet, not the warp's lift
- Auto judges a spot by floors and walls, never by logic
- Spot derives its Default, as clippy asks
- The tracker's background uses the shared color picker
- A turn writes half what's left each frame, so it settles at 30 fps
- A warp turns Link with the controller's rotation setter
- A side warp lands a small thing's reach off, not 2 m
- The plain signboard is read from its back
- A side warp lands on the floor under a thing hung on a wall
- The logic schemas check out with LF on every OS
- A check's card stays open until its warp answers, and shows why it failed
- A warp beside a thing says when the game threw Link back
- A warp beside a thing skips the teleport when Link is already in its map
- A warp beside a thing keeps each map's floored level between warps
- A teleport to an alternative map switches to its map's age
- The world's own hint test names a pick

### Faster

- A merge's dump run takes only the tests it owes
- Keep the verdict's level while Link stays on its map
- State reads where Link stands through one reader per run
- What Link holds is read in one request
- State reads the game's state once, and serve times its calls
- The dump's package is opened once, not once a file read
- Lines that lie together walk the wall tree once
- The floors' grids and corners hash with a fast hash
- A floor is told terrain's by the walls where it lies
- A file is found in the dump's list, not by a walk of its tree
- The waters' flags are read from the game in one pass
- A dot and a cross product compile into their callers
- A floor's ceiling is looked for in the wall tree

## [0.23.0] - 2026-12-02

### Added

- Death Mountain Trail's derived rooms and confirmed backbone
- Death Mountain Trail goes live
- Logic explain tags collision floor with its slope
- A Pro panel for tricks, first No Lens of Truth
- The Pro panel's icon and page bubble
- Pro tricks No Goron Tunic and No Zora Tunic
- A bare dev slay beats every enemy in reach
- Aim, a ZR item fired at a target above or below Link
- Act, Link's movement tricks with their displacement
- Collect, a pickup taken by touch with its flags as proof
- Judge whether a spot is in bounds, measured on labelled spots
- Dev where, and the verdict after move, go and warp
- Ocarina plays a song and says whether the game heard it
- Kakariko and the Graveyard's derived rooms
- The crater floor is its own part once the crater is live
- Link climbs down the crater wall to its heart piece
- Death Mountain Crater's derived rooms
- Boss Keys, a setting of their own
- Build a graph of our own
- A fourth tab in the − menu's header
- The Randomizer tab, empty, in every seed
- The Market's and Hyrule Castle's derived rooms
- The Market goes live
- Act slash at a target
- Pool rows count as sums of each option's effect
- Add a file to an archive, in as many copies as it needs
- The Randomizer tab gets a layout and message file of its own
- The hook writes the page's title, from a fourth far room
- Ways into scorching dungeon rooms ask the Goron Tunic
- A damage word for every attack that does damage
- A Dream World section, holding the Boss Rush chests
- Add a text box, a copy of another, at the end of a layout
- The Randomizer tab lists areas with their found and total
- Keep the zoom and pan while the window's open
- Keep the list's search
- Keep the map's level and Items drawer
- Move the icon key to its own legend popover
- A web takes a Deku Stick lit at a flame in reach
- ZOOTR_AP_TIMINGS writes the export's phases to stderr
- A Shops & Merchants section for the economy settings
- A Number setting kind, a slider with a number box
- A confirmed file records each pushable, moved or in the way
- The Deku Tree records both its blocks as moved
- Dodongo's Cavern asks push for its pushed statues and block
- The Fire Temple records its two pushed blocks
- The Water Temple records two of its pushed blocks
- The Shadow Temple records its three pushables
- The Spirit Temple asks push for its statue and mirror
- The Ice Cavern records its sliding ice block
- Gerudo Training Ground records its silver block
- Ganon's Castle records the water trial's ice blocks
- The Forest Temple asks push for Amy's portrait
- A price block for shops, scrubs and merchants
- Business Scrubs picks Off, One-Time Only or All
- Shop Slots Random rolls each shop's count
- Early Granny's Shop, a toggle
- Gate Shop Shields & Tunics
- Shop Slots Random rolls 1-8 per shop
- A setting waiting on its own section folds away
- A seed can add UInt64Array entries
- `set NAME '?'` reads an array or a binary
- X and Y sort the Randomizer tab's areas, with footer hints
- A detail panel for the area under the Randomizer tab's cursor
- No model in the menu's 3D view on the Randomizer tab
- Push and pull blocks a step at a time
- A check view under the Randomizer tab's areas
- Full Wallets
- The Beggar ✅ and the Fisherman's Hat ✅
- Warp to a thing's top or the floor below it, clear of its body
- Color the Randomizer tab's mark and what's done
- Name disguised traps after look-alikes of their disguise
- Keep capitalised words, leave out the credits
- The Hall's chests give to Link's own pouch, once
- The songbook's guide strip shows Y's "Play this melody"

### Fixed

- A grotto's hole lands under its model and pays its cover
- A fall from the floor under a rock pays the rock
- Read the floor beside chests, obstacles by their corners
- Cut a rock at Link's waist, and score a held-out set
- No void out on a long walk, judge where Link settles
- Slay fights every foe at once within a budget
- Bare slay keeps to Link's room in a dungeon
- Slay finishes a Floormaster and its hands for good
- Burning Kakariko is entered through the village's exits
- Kakariko's beehives hang in their grotto and need knocking down
- A gold skulltula that pops out of a tree drops to the floor
- A gold skulltula on a ladder leaves its token where Link climbs
- An exit to a spot a live area map lacks lands no one
- The adult fountain's rooms hold the copied Jabu door
- The frogs' heart piece needs only the Song of Storms
- A grotto hole falls through its mouth, past its cover
- The hookshot strikes Pierre in his body, not his marker
- The child's Gerudo Valley map has a place word
- The wallets past the Kokiri Wallet have item words
- Key defaults leave choice_edits for clippy
- List the Goron City child silver rocks and the forest's west ledge chest as impossible
- Take a floorless ledge's check from the bean plant that stops beside it
- Fall through the Fire Temple's hammer face blocks into the pillar room
- The − tab state animation spans its four shapes
- A grotto hole lands past its model's own floor
- Bombchu bowling needs the Goron's Ruby, not Bombchus
- The Door of Time's exit leaves from the Master Sword
- Equip reaches the Items page and reads the age's ZR item
- Equip finds gear's page by name, with or without the dump
- Our page's layout drops Key Items' animations, so it shows
- The hook's pieces come back as an array
- Loose arrows, seeds and nuts wait for what fires them
- The Fire Temple stays adult-only without the tunic at its door
- The hot rooms test drops the tunics with a loop, not drop()
- A flag reads as the rule that sets it, never its hash
- A check both ages reach reads both ages' ways
- The basement's sticks chest is free, the basement asks a swim
- Both basement blocks ask a push
- The Deku Tree's webs burn to a lit Deku Stick
- The Deku Tree's vines down to B2 end over the pool
- Refuse the jump at the game's jump check
- Say Link can't jump, not that X can't
- The Deku Tree scrubs' heart and rupee leave the pool
- Come back to the map where it was left
- A check slot asks its stand-in's price
- Scrub prices by .asking, AP tests take numbers
- Number words match, unreachable checks get filler
- Every shuffle deals every Business Scrub
- Granny's late gate asks the Odd Powder, not an event
- A layout the seed adds is painted, not counted
- The Shadow boat asks push, for the block under the dock's ladder
- Spirit's lobby block and statues recorded, its mirrors ask push
- Water's red block points at the rule that already asks for it
- The Forest boss room asks push, for the rotating walls
- The panel's marks in words, and dealt rewards by their name
- Key Items' detail button off the Randomizer tab
- Music swaps copy their calls before the others read their places
- Keep the scan inside the checkout it's given
- Push grabs from a ZL-centred camera, A before the stick
- The summit owl flies a child holding Din's Fire to Kakariko
- The child drops off Impa's roof into the pen with her heart piece
- The adult drops from the Fire Temple's doorstep into the rupee pocket
- Ganon's Spirit Trial Armos statues are recorded as in the way
- Full Wallets fills through the hook, as the spec says
- Read the hook's Full Wallets file
- The hat's description thanks Link
- The hat's reward waits until his hat is back on
- The Beggar is a man
- Push sizes a block from its pack, retries a no grab
- Leaving the Randomizer tab clears it, and moves are quick
- Make room in the fifth far room after the wallet fill
- A keyless holder's twin waits for the next map load
- Add_string64s keeps its whole doc comment
- The dev teleport moves to the fourth far room
- A trap on a shelf reads its disguise's description
- Read the placement hash from the chest's game actor
- Leave the Hall's chests to the hook, not a level copy
- Name the Beggar and the Fisherman's Hat checks
- The adult pond owner gives the Fisherman's Hat

### Faster

- Read each spot's rule once for all the export's seeds
- Compare the seeds' edges without writing each one out
- Keep per dump what every seed reads again from the game
- Hold the parsed maps while the export reads the game's data
- Look up a node's eras, read each place's map once
- Hash a name once where it's asked of many
- Find a check's gift by its hash
- Count the pool on every core, each variant's key read once
- Drop the variants' seeds on a thread of their own
- Fill four of the tab's lines a frame

## [0.22.0] - 2026-12-02

### Added

- A parallel map that keeps only a few items in work at once
- `zootr logic derive` takes several areas in one run
- Bring back Roc's Feather (#775), reverted in #778
- Kaepora Gaebora's feather is Roc's Feather's look
- CityHash64, which UI layouts key their names with
- Read a UI layout whole and write it back
- Replace every copy of a file
- Roc's Feather gets its own cell on the Equipment page
- A way out when the seed history won't load
- History says how many seeds a newer build saved

### Fixed

- Link's treehouse ladder is a ladder
- Cut the quill out by its brightness
- Draw the quill on the frame's material, not the stone's
- X jumps once Link owns the feather
- Cut the get model's mesh to the feather's outline
- Satisfy clippy's manual_is_multiple_of
- The Equipment page cell follows the feather, not the Stone
- The get model fits the get window
- Rederive Goron City and the Fire Temple for the jump word
- The meadow chest test keeps the Song of Time from its giver
- Keep entries this build can't read, and record who saved it
- Settle four Kokiri Forest and Lost Woods checks by play

### Faster

- A derive reads the whole game's inputs once, beside its floors
- A scope's quest gates read its own maps' files alone
- Every soil is read once per dump

## [0.21.0] - 2026-12-01

### Added

- Effects, what a passing items cell's get changed
- Where each check stands in logic for what Link holds
- Logic-aware Checks tab
- Simplify compiled rules where people read them
- Explain a check in its rule file's words
- The check detail reads its rule in words
- `logic sample` lists a dungeon's checks each item set reaches
- Enemies are kinds, so beating a room's sets its flag
- `logic sample --places` lists the places each era reaches
- A torch needs a lit stick or magic fire
- A nuts word, for what a Deku Nut stuns
- An empty name field lists every name on focus or click
- Offer Fortress Keys Key rings and Mixed
- Walk across floor the dump leaves out, as a guess
- Hookshot pulls link the floor that sees a target to its foot
- The silver block needs the silver gauntlets
- `logic sample` says which ages the inside rule lets in
- The Hover Boots cross level gaps within their float
- A bomb flower in reach blasts a cracked wall
- A Glass Truth's Lens comes from its pack, not its name
- A moving floor on a rail carries Link between its stops
- Room files and the solver know room parts
- A confirmed [[part]] cuts its room (parts by hand)
- Show each face's walk floor
- The Ice Cavern's room files drive logic (LIVE)
- The pause map's pictures, where each lies, and its menu
- Pin each check on its map, and find each dungeon's door
- A Map tab and a map pop out that follows Link
- Floor plans where the game has no map, and alternative maps
- Link's mark on the map pop out
- Follow in the Map tab, and the check detail in the pop out
- Checks read Available and Unavailable, not in or out of logic
- Follow has three states, as a locate control does
- Follow is an icon button over the map, its state in a tooltip
- Link's mark is the pause map's arrow, turned the way he faces
- Link's arrow is bigger, drawn in a colour you pick
- Hide a dungeon's floors until Link finds its map
- The map's controls sit over the map, and Show hides what the game would
- Map overlays settle: fixed search, centred floors, back gesture
- The map's age picks its checks too
- A check's details show in a card beside its pin, not a drawer
- A clicked card stays while others preview, and tidier details
- Pin silver rupee checks, and leave the Dream World out
- The list beside the map shows the checks the map shows
- Where each way out of a map stands, for the map state
- An area's map offers its neighbours
- The checks off the map are a list of their own
- The Boss Rush's rest room chests wait on a setting
- Pin each gift where its giver stands
- An Auto age that follows Link's age in the game
- Pierre is a hookshot target that needs the Scarecrow's Song
- The Fire Temple goes live
- Shuffle the Kokiri Wallet into the pool
- Make the Kokiri Wallet a copy of the Adult's Wallet
- A pin shows what holds its check
- Offer dungeon keys as Key rings or Keysanity
- Offer silver rupees as Shuffled or Pouches
- Bottom of the Well goes LIVE
- One table of every exit, and a roll for any pool
- Fast fishing, a comfort setting
- Nearby --unplaced lists actors no placement made
- The catch names the fish Link landed
- A second far room, for the code the first can't hold
- Fishsanity, with names and logic for the pond's 38 fish
- Each pond fish gives its own item once landed
- Offer fishsanity and fast fishing, and document both
- Each pond fish shows the item it gives
- An item fish skips the size talk and swims off
- `dev fish` lands a pond fish
- The Checks tab and map show what the Archipelago room knows
- Room hints ring purple, on the pin and in the map's list
- Cross-age badge, got by hand, report a bug, tick times
- Dodongo's Cavern goes LIVE
- Overworld regions, places a map splits into where an obstacle cuts off an arrival point
- A map's own region takes links, and arrivals are spelled in kebab case
- Gerudo Valley's fortress side is a region
- A source can stand in a region of its map
- Death Mountain Crater's floor is a region
- Regions name their map by its place word, and the AP export names them
- The Haunted Wasteland's two ends are regions
- Goron City's woods tunnel and Darunia's chamber are regions
- The trail's summit, the Graveyard's ledge, behind King Zora and outside the fortress's gate are regions
- Read and write a shape's mesh with its skin
- Model export writes a model as glTF
- A skinned write keeps a vertex's heaviest bones when it has more than the shape holds
- Read a DDS image's first level as RGBA
- Model import puts a glTF's meshes in place of a model's shapes
- ModBuilder writes a shipped file the dump doesn't hold
- Shuffle --overlay writes a folder of custom files over the seed
- A smooth matrix for a bone with only a rigid one
- A confirmed wall splits a walk floor
- Jabu-Jabu's Belly goes LIVE
- Ganon's Castle goes LIVE
- Gerudo Training Ground goes LIVE
- The Power Bracelet, lifting as tier 0 of the strength line
- The Power Bracelet's model and icon files
- Pushing and pulling blocks waits for the Power Bracelet
- A push word, on the blocks and graves Ship gates
- A bag bomb lifts without the Power Bracelet
- A child wears the Power Bracelet on his wrist
- The Shadow Temple goes LIVE
- Overworld Entrances, Mixed Entrance Pools and Decoupled Entrances
- Every shuffled way, not only dungeon doors
- Every listed target reveals, not only dungeon doors
- Each door row carries its kind and its name as a target
- Entrances group by kind, picks offer each kind
- The tracker knows any shuffled way, not only dungeon doors
- Place exits one at a time
- An open exit leads to each target it might take
- Place exits one at a time after 20 blind tries
- Experimental settings show only with developer tools
- Skip reinstalling a seed the targets already hold
- A build counts as one of a machine's games
- The Spirit Temple goes LIVE
- Gossip stone hints and your items elsewhere on the tracker
- A taller gossip stone bubble
- Return to Start in the hook
- Return to Start's prompt, warp and spoiler lines
- Logic counts Return to Start
- Return to Start's prompt names where it goes
- Call Return to Start "Warp (N64)" in the game
- A Custom Files folder in settings, and a guide to making one
- Mark a gossip stone read when Link reads it in the game
- A third far room, for the code the second can't hold
- Golden checks each joint group's pairs, not every combination
- Teleport --as an age, whatever the map's
- The Water Temple goes LIVE
- Return to Start in the hook
- Return to Start's prompt, warp and spoiler lines
- Logic counts Return to Start
- Rescue Link from a stuck arrival's black screen
- A third far room, for the code the second can't hold
- The rescue lands as Return to Start does, tells Link after, and moves to the third far room
- Dev state shows the black screen rescue
- Show what Link found on a done pin
- A nightly build updates only to newer nightlies
- Land every target both ages
- Name where the other age lands
- The overworld's terrain, from each map's terrain scene
- A run timeline of every check and area load
- An area load reloads the live timeline
- Trace every bean ride from the maps, and probe beans
- Derive an overworld area's rooms, report only
- Stitch Hyrule Field's navmesh from its tiles
- List an area's quest-gated placements, and tie each sage to its boss
- Sample an overworld area the way a dungeon is sampled
- Widen the kinds catalogue to every map
- Name the eras whose maps hold each sampled check
- The Forest Temple goes LIVE, the twelfth dungeon
- Add unsaved String64s at given hashes
- Land a marked door by Link's age
- Mark doors with no era that take a target landing by age
- A target landing by age lands Link's age through any door
- Rewrite the next reserved map change, for spikes
- Pin items to checks on the map
- An item drawer beside the map that pins what it holds
- The drawer shows every item, greying what the pool leaves out
- Hearts, fairies and silver rupees draw real art
- The drawer lists items as rows, grouped as the Items page
- Stack mods in priority order, with Colors and Audio on top
- Area map files written, loaded and live like a dungeon's rooms
- An area's quest-gated placements pay their step's word
- Bean rides as links that need their soil's bean
- An area check both age maps place stands in each map's part
- A grotto's hole drops Link past its cover to the grotto
- The previews draw through the on mods
- Kokiri Forest goes live for both ages
- Report a black screen rescue from the log and the save editor
- Keep a black screen rescue on its seed's History entry, report it from Play
- Write a manifest beside the exefs patch a game builds in
- A dungeon's key ring shows once Link finds it
- An overlap note names the files it counts
- The Lost Woods go live for both ages
- A check may stand in several parts of one map
- An area's gold skulltula is taken from each part in its weapons' range
- Void Link out of deep water without a scale
- The Bronze Scale's model and icon files
- The Bronze Scale, swimming as tier 0 of the scale line
- Offer the swim shuffle and the Bronze Scale
- Swimming and falls into water ask for the swim word
- A pickup under deep water asks for swim or Iron Boots
- The overworld's swims ask for the swim word
- Read Link's swim state and restart point
- The Water Temple's and Kokiri Forest's swims ask for swim
- Paint the model the game draws, by material on a mod's
- The Sacred Forest Meadow goes live for both ages
- One name for every line, and plando lists lines alone
- A progressive line's id and word stand for it wherever items go
- Persist run, a check got stays got across a reload
- Prefer a free slot already baked with the session's hook patch
- `zootr logic gated` measures what closing the jumps costs
- X doesn't jump without Roc's Feather when jumping is shuffled
- Roc's Feather's model and icon files
- Roc's Feather, and the setting that shuffles jumping
- A jump asks for Roc's Feather when jumping is shuffled
- A listed check no item reaches stays vanilla
- Count the fewest items that get each check
- A check reads Available or Needs N items
- Checks read Available or Needs N items, and list them
- Goron City goes live, Darunia's door confirmed
- Goron City's derived rooms, the adult kept out of the chamber
- Great Fairy visits skip to the offering and the gift
- `shuffle --again N` makes the next seeds in the same process

### Fixed

- The bomb bundle is held as bombs, not a flag of its own
- Cap the check detail's height
- Our own items read without "Rando"
- Keep the logic world inside the crate
- An exit takes the room of the spot its door lands on
- A Wall Crack is an obstacle though its name has no prefix
- A cracked floor drops Link to the floor under it
- A pool Link only drops into takes the room above it
- A live dungeon's entrance is its front door's room
- The Deku Tree's boss and basement web as both references have them
- King Dodongo's heart container needs his kill tools
- The Water Temple's entrance corridor is part of its Lobby
- The Deku Tree's basement web burns only from the upper ledge
- Name a progressive line by every level it gives
- Refuse a seed with no junk rupee for an added item
- Deku Above Gohma skulltula waits on its web
- A lock flag read only negated holds nothing
- A link pays the way across its room to where it leaves
- A flesh gate links like a door
- A hit switch needs an attack that reaches it
- A link pays the flags of shutters on its way across the room
- Deku Tree basement ways off the upper ledge wait on the ledge
- A floor claim crosses the seam between navmesh pieces
- Import HashMap only where the room link tests use it
- A moving floor's deck is its lowest short top with headroom
- A level gap is jumped both ways
- A lift may stop a step over the floor Link leaves it for
- A bomb flower is carried 16 m to a cracked wall
- A low gold skulltula falls to a blade or a bomb too
- The Dodongo's Cavern broken stair needs a blast or a strength upgrade
- Deku Tree (live): the last unsettled checks, pinned
- Dodongo's Cavern: fire walls, the hover, the seed chest
- Ice Cavern: blade room, compass room, Freezard hall pins
- Ganon's Castle: the trials' rooms pinned
- Fire Temple: the flame maze, the boss key loop, the Song of Time blocks
- Forest Temple: the poe paintings, the basement elevator, Phantom Ganon
- Water Temple: five pins while the water levels wait on derive
- Shadow Temple: the boat, the guillotines, the boss's drop
- Spirit Temple: room 4's pit, the sun switches, the Lullaby flags
- Gerudo Training Ground: the Lens eye switch, the statue's eyes
- Bottom of the Well: the Lullaby drain, the fake wall chests, the boulders
- Ice Cavern: the back exit's pots, pinned
- Well cage bars and cell skulltula tokens, from a playtest
- Gerudo Training Ground hammer room switch chest needs the hammer
- Well's way to Dead Hand, from a playtest
- Well's Dead Hand room pots wait on Dead Hand, from a playtest
- Lava is no floor
- Shadow Temple: the boat room's far landing is its own part
- Well's Dead Hand room pots wait on Dead Hand, from a playtest
- Room places come in the same order on every build
- Link's arrow shows, at a size you can see
- Dungeon floors draw without the glow mask over them
- Link's arrow shadow is a soft shadow, not a black box
- One click on a hovered pin keeps its card
- The map list's search is the shared SearchInput
- A world badge and its area's list count the same checks
- A dungeon's door on both ages' maps, and its way back out
- Drop a deref clippy flags in the links test
- Read a check's need back in ability words
- The volcano heart piece needs the crater floor
- Ways in and out of the field land in the area they reach
- Fire Temple: the scarecrow route up to the lava chest room
- Import murmur3 only in the tests
- A dungeon entered from an area opens on Link's floor in
- Keys can turn up in their own dungeon
- A check behind key doors asks one ring under Key rings
- Fortress cell pots ask their key under every Fortress Keys value
- Pins on one spot fan out so each shows
- Fire Temple: the lava room's south platforms reach the bombable cell
- Ganon's Castle: the Shadow Trial's front chest takes the Hover Boots, not the Lens
- Ganon's Castle: the Water Trial block room's pot needs only blue fire to reach
- Dodongo's Cavern: the Far Bridge sits behind its own gates
- Bottom of the Well: the west inner room and the first chest want their gates
- Name dungeon maps by string in the table, so a run without the dump finds them
- A hooked fish never gets loose, whatever the rod does
- Fast fishing tires every fish, out in the middle too
- Clippy's lints on the display and the looks probe
- The dev panel asks nearby for placed actors only
- A look plays the fish's own animations, so the fish bites
- A heart piece fish shows its red heart, not grey glass
- A look's file list covers boss hearts, shop wares and milk
- `dev fish` keeps its turn through a long run
- Spirit Temple: no climb from the silver rupee hall to the statue room
- Spirit Temple: the climb room's 1F is its own part
- The child gets his sword back only while he holds it
- Dodongo's Cavern: the broken staircase and the upper walkway are their own parts
- Dodongo's Cavern: no way up from the main hall's stray upper scraps
- Jabu-Jabu's Belly: the Boomerang hits the switch over the boss corridor
- Jabu-Jabu's Belly: the map room opens toward the scrub room only from inside
- A child's first ZR item is one he can use
- Ganon's Castle: the Shadow trial's pots and switches wait on its crossing
- Ganon's Castle: the Forest trial's candles want fire
- Ganon's Castle: the Spirit trial's mirror room wants Bombchus and the Bow
- Forest Temple: the east twisted corridor joins room 19 to room 20
- Forest Temple: the map courtyard's island and balcony are their own parts
- Forest Temple: the main hall reaches the east courtyard only through its grate
- Forest Temple: the courtyard wells want a way down, or the drain
- A tag goes once the game has the check; history edits one at a time
- Dodongo's Cavern: the bomb bag ledge from below wants only the float or the Longshot
- Dodongo's Cavern: the blade hall's high pots want a ranged item or the far ledge
- Dodongo's Cavern: the Bomb Staircase skulltula hangs over the stair's top
- Dodongo's Cavern: the scarecrow ledge's skulltula wants the long chain or the Scarecrow
- Deal a placed sale that holds its own item
- Granny's offer picks buy and no as a scrub's talk does
- The pack is a bundle actor of ten beans
- The pack is one of our own actors
- Jabu-Jabu's Belly: the Biri Tentacle Room's high skulltula is 7.1 m from the upper floor
- Zora's River: child bombs the boulders at its mouth to get upriver
- Model export refuses a texture name that isn't a plain file name
- Model export passes its texture path function straight to map
- Model import refuses a texture name in the map that isn't a plain file name
- Find the first block past 64 KiB when the pool grows
- Fill the config's overlay with its default like every other field
- Flat maps take the median of the map they replace
- Imported vertices take what the glTF lacks from the nearest
- A flat map's name differs from its source's in more than case
- Water Temple: the Near Compass pots take the compass chest's rule
- Water Temple: the river pots wait on the Song of Time, as the river's token does
- Water Temple: the Central Bow Target Chest takes the playtest's rule
- Water Temple: the skulltula behind the cage wants low water and the cage's switch
- Shadow Temple: the Boat Room skulltula wants the Longshot
- Spirit Temple statue hall: the balcony's block cuts the east side off
- The Well's examples read their room rules
- Dodongo's Cavern really goes LIVE
- Name Granny's check, Kak Granny Buy Blue Potion
- Rerun probe looks for Granny's Blue Potion
- Rerun probe heights for the Blue Potion's shelf rows
- Ganon's Castle's barrier pots stand inside the barrier
- Gerudo Training Ground's slope door needs the Hookshot
- The Dinolfos room locks its lava door too
- The underwater silver rupees chest needs its gear
- Split Gerudo Training Ground's ledges into room parts
- Only bombs kill Gerudo Training Ground's Beamos
- The fifth heavy block chest waits on the crack wall
- Only explosives kill a Beamos
- The Power Bracelet in the all-on preset, the tracker grid and the name guard
- Pots break to a blow, and the Power Bracelet's own pause menu model
- The pause menu preview shows the steel bracelet
- Read the bracelet hooks' file for field offsets
- Jabu-Jabu's checks past Ruto need the Power Bracelet
- The Shadow Temple's Beamos room walls are fake brick
- The Shadow Temple's Huge Pit splits at its two gaps
- The Shadow Temple's east crossing and the chasm before the boss
- The Shadow Temple's chasm takes a bomb, and its pit ledge is one way
- A moved exit leads nowhere for an era whose map lacks its arrival
- An exit that leads nowhere still uses its rule
- A dungeon's front door goes by its dungeon in every row
- Clippy, one take a statement in Lane::land
- Every item a seed can hold gets a look, masks included
- The writer check accepts an int selector with no input plug
- Measure the Power Bracelet's model
- No jumping through a shut shutter in three LIVE dungeons
- A dungeon key given in its dungeon opens its doors
- Slay ends a boss by the death event its pack names
- Play says whether the game started the event
- A Beamos also dies to its own laser off the Mirror Shield
- A gold skulltula's token stays where it hung
- A sun switch takes the Mirror Shield, not a Light Arrow
- The Spirit Temple's child climb switch takes a shot
- The Spirit Temple's boss key switch needs the Bow and Hookshot
- The Spirit Temple's statue head, shutter jump and shot tokens
- The Spirit Temple's moving climb walls ask the references' rule
- Read a curve whose keys are floats
- The hint sections name their heading text, not title
- Count what the game already holds when the app attaches
- Fixed starts move out of the seed's table
- The Water Temple's pillar foot waits on the Lullaby
- The Water Temple's cracked wall alcove needs the low water
- The Water Temple's river carries Link to room 12
- The Water Temple's block room opens east to room 15
- The Water Temple's Stinger Room crack and a hanging token
- The Water Temple's spike pit candles and boss key crossing
- The Water Temple's Stinger Room crack waits on the middle water
- The Water Temple's cracked alcove skulltula takes a fetching weapon
- The Water Temple's lobby has no jump into the boulder corridor
- The Water Temple's Torches Chest room opens off the lowered hall
- The rescue learns of a map load from the load itself
- Only the map load arms the rescue's watch, and one update acts
- A rescue to the start takes the flow's map change, not the warp
- Send Link to an exit's arrival in his age's start map
- Draw a found item's art in plain SVG
- An added item Link starts with takes no junk rupee
- Drop the mut the refactor left on the added list
- Take what the game holds as the app attaches
- Merge archives and size new files from the whole game
- The menu shows the Goron Bracelet once Link has it
- The menu icon keeps the Goron emblem red
- Drop nup-format's read test's unused path import
- A grotto's enemies fall to anything that hurts them
- A check in a derived room shows its dungeon's ways in
- The meadow's upper grotto needs a bomb and the Song of Time
- The meadow's upper grotto is SFM Near FT Grotto Chest
- The Shadow Temple's hall reaches the pit floor on Hover Boots
- The Shadow Temple's moving floors reach the pit floor without the Lens
- A kept tick stays on the timeline whatever the tracker reads
- Nightly Linux builds leave out the rpm
- Drop two needless borrows clippy flags
- Confirm three overworld rock kinds the generator gets wrong
- The Fire Temple's flying tile Skulltula asks the hammer, as its red boulder's kind now does
- Audio tabs width
- The Forest Temple's drain switch stands on its ledge
- The Forest Temple's poes wait on their paintings
- A confirmed flag's part reaches the baseline
- The Forest Temple's west pillar line isn't a jump
- The Forest Temple's west courtyard ledge is its own part
- The Forest Temple's falling ceiling room is entered from above
- The Forest Temple's main hall has no sewer swim, and its eye ignores the Hookshot
- The Forest Temple's straightened corridor drops to the upper ledge, and its drain ledge is closed to the Longshot
- The Forest Temple's eye switch chest pad is walked onto, not hovered to
- Make Goron City's door from Death Mountain Trail a plain door
- Spawn Darunia's son in every new game, as the cut scene did
- Make Goron City's door from the crater a plain door too
- Every item in the drawer has art, under any of its names
- The Treasure Chest Game's room chests aren't pinnable
- Satisfy clippy in the config migration test
- Areas start where Link lands, and the adult rides the child's beans
- A climb from collision floor also starts on the navmesh beside it
- A confirmed link stands only on the map holding its room
- An area's gold skulltula over roomless floor takes the nearest part
- Dodongo's Cavern: the closet at the stair ladder's top is part of the stair top
- The rescue's message asks the player to restart the game
- The tracker's background picker gets a row of its own
- A scene a logic graph reads is never played from the start
- Each age's map sets a flag with its own placements
- A flag both ages' maps set exports as one event
- Use settings brings the draft along with it
- No file a mod writes gets a smaller size entry than its own table gives it
- A kept scrap of area floor takes the scraps it touches
- In an area, a hookshot target high over its ledge drops Link onto it
- The Spirit Temple's Boulder Room token is in sword reach once the Song of Time clears its alcove
- Jabu-Jabu's Belly's high Biri room skulltula needs a weapon that fetches its token
- Leave the swim shuffle out of the AP world for now
- A chest holding the Bronze Scale opens
- The Bronze Scale glows bronze, not silver
- The Bronze Scale's icon keeps its water drop teal
- The menu shows the Silver Scale once Link has it
- A no-swim void brings Link back to dry ground
- Keep safe ground only where Link stands on it
- The swim hook lives in the third far room
- The Lost Woods ledge chest by the bridge rides the bean
- Only a plain file name from a mod's files makes a path
- Bug reports name a source build's commit
- Leaving Jabu-Jabu's belly lands in Zora's Fountain before the fish
- One door each way through Goron City's woods tunnel
- A live area's place is where the area next door lands
- The span test turns its corners by TAU
- Name what `joined` keeps for each edge
- Ruto's Letter and the Gold Skulltula Token by their own names
- Find a line by its Name, not the name's text
- The queue's tests don't wait on the test machine's memory
- The Lost Woods maps drop the tunnel's unmade after door
- Persist reports its harness, not the get's or a play's
- Sweep_start's doc names room without a link
- A check in a live area's unreached part names the link it lacks
- The port reads the feather's hook file
- A hand-built new game reads each setting's default value
- A skipped scene leaves no fade behind in its caller
- No black hold after Zelda's last skipped scene
- The meadow's north chest needs the Song of Time as child too
- The Fire Temple's Megaton Hammer chest is reachable
- Jabu-Jabu's Belly's swaying floors need the Boomerang
- The Fire Temple's upper Flare Dancer needs its fire stripped
- Settle the Swaying Floor Room's Boomerang crossing
- The Fire Temple's Goron cell and upper Flare Dancer need explosives
- Settle the Fire Temple's Flare Dancers, False Door and hammer chest
- An area's rocks part the floor under them
- A confirmed wall holds against jumps and shares its line
- An item source's hand region resolves through its live part
- A link's way into a rock counts from its faces' centers
- An area's rock that is a check is broken from beside it
- Goron City's child gap up to the maze level is walled
- An area's link takes any one edge's rocks, not all of them
- Wall the maze's south pocket off from its west strip
- Shut Medigoron's room in the child map but for its crack
- Maze chest 1 opens from its front, behind a hammer rock
- Link the Goron stops to a bomb flower too
- The Ice Cavern's Block Puzzle skulltula needs only the Hookshot
- The held maps' test module is built on Unix only
- The Water Temple's chest past the dragon's gate is the Dragon Chest
- The Water Temple's Dragon Chest takes low water, the Iron Boots and the Hookshot
- The Water Temple's Torches Chest is room 18's, and an arrow lights its torches
- Name the live rooms' places and every map without a place word
- The place namer's test reads map names from the dump, so it skips without one

### Faster

- Paint the chest looks once per dump and build
- Find a chest copy's host without allocating
- Keep the map's dump data on disk, read floors once
- Read every area's placed actors once per dump
- One budget of threads for every call, and a two-way split
- Let add, sub and scale inline across crates
- Find the triangles a line can touch through a box tree
- Skip the faces whose bounds a spot is outside
- Spread the edge, arc and triangle passes over the cores
- The nearest few swims by selection, two stretches at a time
- An area's maps and a map's obstacle tests over the cores
- The last whole-list scans
- Build the flag map beside the maps' floors
- Give builds a pool of their own, gated on free memory
- Encode every mip level of a texture in one pass over the cores
- Prepare each decoding dictionary once, read old sizes from the frame header
- Parse every map once for a seed, not once for each walk
- Load the placed logic graphs once for a seed
- The catalogue reads the flows its caller already loaded
- A seed with no color picked reads no model
- Read the pickup kinds of every map on every core
- Read what the write needs of the dump while the items are placed
- The way of the hero's playthroughs run on every core
- Each spot's rule is found and worded on every core
- The ASTC encoder stops at a block that decodes exactly
- Decode a big texture's rows of blocks on every core
- Decode each host texture once, not once a song
- Find the graphs that hold a class with a fast byte search
- Find each name with a fast byte search
- Each pending file is written by the core that compressed it
- Asking for a flag hashes it alone, not every flag held
- Read the host textures on separate cores

## [0.20.0] - 2026-11-29

### Added

- One-click Magenta and Green backgrounds for the item tracker
- Counters count markers that follow Link's rupee count
- The puzzle table says what lies behind each door
- Logic asks for a puzzle's rupees behind its door
- Deal the silver rupees and their pouches as items
- A warp pad out of the well's basement while its gate is shut
- The shop cursor moves onto a stand-in's middle
- Each shelf stand-in writes its cursor entry

### Fixed

- A grown Mido chest opens before its get
- A song off the shelf stands up facing the camera again
- A delete cut short leaves the mod folder ours
- Close Gerudo Valley's fortress side to child Link
- Keep child Link out of the Wasteland from the Colossus
- Give the Desert Colossus's checks their own rules
- Route the Spirit Temple's hand chests through the temple
- The Colossus's raised ledge rocks ride the bean plant
- Find the Life of ReDeads and Gibdos for slay
- A puzzle's need takes then_some, as clippy asks
- The puzzle table loads without the game's names
- A spot holding its own puzzle's rupee still gets a stand-in
- The vanilla Serenade of Water asks for the Block Puzzle's rupees
- The well's basement stairs are behind the basement's rupees
- A resized chest opens before the get in scene events too
- A scene opens a small chest by calling its flow
- A scene twin's event binds the chest flow it calls
- Place every pickup kind in a dungeon's rooms
- Rename Spirit Temple 2F GS Sun on Floor Room to Statue Room
- Slay waits out a moving enemy's death

## [0.19.0] - 2026-11-28

### Added

- Grey a setting out while a choice sits at a pick
- Write golden.json small, one case a line

### Fixed

- One table for the carpenters quest, and every mode built from it
- Freed starts with the head carpenter's intro played
- Meeting the head carpenter late never moves the quest back
- A thief's stepped key shows only the step it gives
- The Light Arrows and Mirror Shield lean on the shelf
- The potion shop's bug tutorial ends with its gift on every seed
- A thief's key rises to its own placement, not a missing pack
- Count every starting item the way logic and the pool name it
- The Bombchu Shop's checks wait for King Dodongo
- Random draws a color family evenly, lifting orange and yellow
- Trials Done marks the tower barrier scene played, so the lift comes down
- A Shopsanity shelf sells bombs before Dodongo's Cavern

## [0.18.0] - 2026-11-28

### Added

- --place tours only the places named
- A black hang says how many frames it saw
- Sound effects pool, cues across users
- More enemy and animal sounds, horse hoofsteps
- Count the checks a seed kept vanilla
- The meter counts shuffled checks, and kept ones when any
- A missing-item color that keeps icons opaque
- Up to ten columns, every move right shows a change
- Optional section titles and an adjustable gap
- Heart pieces and containers counted from the checks
- Every icon fills its square the same
- Each bag shows a painted icon of its own
- Every trade item gets its own Quick Swap entry
- An egg shares its cell with what hatches from it
- Loads, every module-made holder's map loaded per item kind
- Loads say how many maps they load
- A hung load tries its map again before it fails
- --place names a load's holder by its hash
- Decode this game's Hermite animation curves
- One anchor for every holder, from a table of posed hulls
- A shelf item sits on its plank, read from the shop's collision
- Too tall to spin, a shelf item stands still on the diagonal
- The Master Sword and bow lean in Biggoron's pose and spin

### Fixed

- Shuffle chests, which keys one by one need
- Review round 1, from the local reviewer
- Talk through arrival text, review round 2
- Review round 4, from the local reviewer
- No overflow past an unlimited load, review round 5
- Give the game back after a run, as the spec says
- Stop on a lost turn, no boot for no cells
- Check the turn before a round installs its seed
- One watch loop, a frame for every place, review round 6
- One match on the frame, grey+alpha tested, review round 8
- A cell's hang names its frame only when one came
- Text on the wrong map is a wrong map, review round 11
- Unread reads say for how long, review round 13
- A load ends the talk-through, Claude review round
- A failed shot keeps the last frame, review round 15
- Probe's window starts at its first look, review rounds 16-17
- A torn shot leaves no half-written frame, review round 18
- A failed frame move cleans up too, review round 19
- Check the game takes keys, quit fast, no orphan frames, review round 22
- A watch's evidence is its own, review round 24
- Loose stand-ins drop the Fire Arrow's flames and crackle
- One check per rock spot, none where it can be missed
- Ganon's Castle's barrier pots spawn with the trials done
- Spirit Temple's lobby pots each sit at their own age
- The rock circle Kokiri pays after the story moves on
- A check ticked by its key no longer reads as untracked
- Give the find test's check row its tracked field
- Bombchus wait for whatever caps them
- Talon takes the Pocket Cucco as well as the egg
- A plando pin the pool lacks leaves the key stand-ins
- A load finds its holder's map in the dump, not the plan
- A hung load tries each of its map's spots, up to five
- The Shadow Temple's freestanding key copy stands on its gate
- A chest's first Bomb Bag gives one level, with its model
- The pickup window shows a key ring's dungeon key count
- A hovering stand-in no longer needs a sphere in the token's body
- Undo a model's bind before its clip sets the root bones

## [0.17.0] - 2026-11-28

### Added

- Each dungeon rolls its ring or its keys one by one

### Fixed

- Persist pinned dev window
- Remove lost comment
- Z for search icon
- Give Darunia's check after his dance, not inside it
- Give capacity with first progressive weapon
- Progressive display in chests
- Scan the weapon bag hook in the porting tool
- Take the wall out of the Water Temple's mouth

## [0.16.3] - 2026-11-27

### Fixed

- Deku baba drops with shuffled bags
- Keep the Magic Meter in the line when progressive items are on
- Single bombs wait for bomb bag
- A step copy at a module-made holder stands on its gate
- A thief's key keeps its node and her call's switch
- Skulltula reward gravity
- Remove token outline
- No sign for a sale of one
- A model too long for its shelf lies flat
- Freestanding tokens clipping into the ground

## [0.16.2] - 2026-11-26

### Fixed

- Answer the Yes/No Quiet Navi steps over
- Drop the hidden Shuffle items switch, so Chests shuffles chests (#531)

## [0.16.1] - 2026-11-26

### Fixed

- One Voices tab holds the three voice pools

## [0.16.0] - 2026-11-26

### Added

- Loose Items deals every rupee and Recovery Heart lying loose
- The Colors engine and the texture palettes
- The Colors pane and its texture previews
- Chest size matches contents
- The Audio engine, music shuffled within its pools
- Material params, hair gradients and the B gear
- The Silver Gauntlets' matte goes on a copy
- Effect constants, and the rupee sparkle
- Effect palettes write whole effect sets
- Effects keep Navi's glow, drop the effects that can't move
- The Audio pane, song previews and one Apply cosmetics
- The ocarina songs shuffle as a pool of their own
- A HUD group: hearts, magic, rupee, pause header, text, Navi
- A Model tab that draws each palette's model, turning
- The maintainer's Model tab notes
- The maintainer's second round of Colors notes
- Chest looks match contents
- Skull and heart emblems on the chest lids
- Key colours a chest look can tell apart
- The Training Ground's keys are cream
- Shuffle Link's voice within his age
- One-tap songs, A in the songbook plays the song
- One set of actions for Colors, Audio and Plando
- A clear button on every text field
- Placement positions and Link's position for the dev panel
- Stars on every list, sorting for the actor lists
- The cucco takes the Weird Egg's place with NPC gifts on
- Hand-written check names, loaded from logic/names
- Name the Water Temple's checks
- The Water Temple Lobby's pots name their map floor
- Every Water Temple name carries its map floor
- The draft tool names each check's landmarks, and Hyrule Field takes LH and LLR
- Name Kokiri Forest's checks
- Name the Lost Woods' checks
- Name Sacred Forest Meadow's checks
- Name Hyrule Field's checks
- Name the Market's checks
- Name Hyrule Castle's checks
- Name Outside Ganon's Castle's checks
- Name Kakariko Village's checks
- Name the Graveyard's checks
- Name Death Mountain Trail's checks
- Name Goron City's checks
- Name Death Mountain Crater's checks
- Name Zora's River's checks
- Name Zora's Domain's checks
- Name Zora's Fountain's checks
- Name Gerudo Valley's checks
- Name Gerudo's Fortress's checks
- Name the Haunted Wasteland's checks
- Name the Desert Colossus's checks
- Name the Dream World's checks
- Name the Deku Tree's checks
- Name Dodongo's Cavern's checks
- Name Jabu-Jabu's Belly's checks
- Name the Bottom of the Well's checks
- Name the Ice Cavern's checks
- Name Gerudo Training Ground's checks
- Name the Fire Temple's checks
- Name the Shadow Temple's checks
- Name the Spirit Temple's checks
- Name Ganon's Castle's checks
- Name the Forest Temple's checks
- The Colossus hand chests take OoTR's Spirit Temple names
- Breakables Respawn, breakables come back on every area load
- Shuffle NPC voices by voice type
- Each seed's report in a file of its own
- Star seeds to keep them
- Select many seeds, draw a page at a time, keep 1000
- NPC voice chaos, each line any voice's clip of its emotion
- The ice-trap chests become checks, dealt as plain chests (EIE)
- Bottom of the Well and Jabu-Jabu's Belly checks start "BotW" and "Jabu"
- Boulders and red boulders are checks, their item lying where the boulder stood (EIE)
- Leave the seven boulders over grottos vanilla
- Silver rocks are checks, their item lying where the rock stood (EIE)

### Fixed

- The Both Ages items are tested, drop their Untested badge
- The bindings for the colours config and draft types
- Fill the colour fields in the full config
- Dev requests run an entry of their own, so a notice never takes over a doorway
- Listen scores a jingle crossing a window's edge
- Listen leaves near silence unscored
- Paint the rupee sparkle the game loads
- An effect palette's slots follow by hue too
- Length under the track name; a dump test for the decode
- Scheme responses allow any origin, so song previews load
- Adult Link's map page and minimap show after a dev age change or an adult start
- A long pick in an ocarina slot may be cut off, not play on
- Deal exactly 5 less the starting bottles, and shop slots bring their goods
- Leave Pack files out of the single files the dump extracts
- Talon's cucco game talks again with its check dealt
- The spinning pot's roulette and drop scenes play
- A played flag a logic graph reads is set where its scene plays
- Count vanilla keys, with a key table for every dungeon
- Goron City loads with pots shuffled
- Reach the app's own schemes on Windows
- Received items no longer flicker the HUD
- One-line descriptions on Colors, Audio and Plando
- Dump tests fit two jobs a box again (6.6 GB to 4.5 GB)
- A kept pointer that no longer reads is found again
- No mod folder warning for a game the seed's build skips
- Talon's wake hands over Malon's check when she didn't
- A skipped Talon wake puts away the cucco Link held up
- The boss rush's pot copies before Ganondorf are no checks
- Deal the chests placed with no item (EIE)
- Compare the trap chest holder by value, as clippy asks
- Keep the voice pack table one row a line
- Draw the first 20 rows on the click, the rest after
- Move the old history.json once when loads race
- Load again on opening the tab after a failed load
- A dealt ice-trap chest goes under a fresh hash, so it opens (EIE)
- A stand-in seat isn't gated, and the tracker counts a seat by its key (EIE)

### Faster

- Count History's changes in its rows, not on every edit

## [0.15.0] - 2026-11-24

### Added

- Both Ages, one toggle per item
- A slot from the room page fills in its room's server

### Fixed

- Warn when the mod folder holds another seed than the installed one
- Regenerate the bindings for the foreign mod warning
- Received items wait until Link is in play, so Try Again can't lose one
- The room strip forgets a lost game from an earlier connection

## [0.14.0] - 2026-11-24

### Added

- The Iron and Hover Boots for a child
- Open the equipment slots' boots gate to a child
- The boots reach a child only in a seed that asks, with the adult's clips
- Offer Ice Traps, swapping the app's share of the junk for traps
- The child's boots clank, float and raise dust like the adult's
- Offer Progressive Items, with each line's levels named either way
- Write each progressive fork as its off form alone
- A "Forced in AP" badge for settings AP seeds hold on
- The child's Hover Boots play the adult's float sound
- The child's D-pad Down swaps his boots and shows their icon
- Offer the goal and rules options
- Terrain heights into derive, its links marked as guesses
- Offer the comfort options
- The child's Iron Boots land with the adult's stomp
- One AP name per upgrade line, and offer the starter bags and magic
- Shrink world.json by merging single-item anys and sharing repeated rules
- Offer gossip stone hints, picked across the multiworld
- Loose rupees and hearts in the ledger, with room rules
- Source builds show their commit
- Read ZBIC frames: our table reader in the vendored decoder
- Read NSO executables, LZ4 and ZBIC segments both
- History shows which seed is installing
- List the area Link is in first under Warp > Places
- Make a param-less tag in the file's own width
- Game 1.0.0's offsets, V65536, from the port
- Read the romfs of the dump's build, 1.0.0 without an update
- Build the hook once per game build, and patch each build's main
- A 1.0.0 seed says so, in its spoiler, history and the app
- Every seed names its build, 1.1.1 too
- Favorites, setting sets kept by name
- The Deku Tree's room files drive logic (LIVE)
- Child Link wears the Zora, Goron and Kokiri Tunics
- Extract the child's cloth and vest textures for his tunics
- Paint child Link's headband with his tunic
- Every setting defaults to the game's own behavior
- A target names the game build it runs

### Fixed

- The child model path lives in a files module the name guard skips
- A trap the room sends reads "Ice Trap" in its notice, not its disguise
- Sweep the play folder's step marks, tabs and drops
- Sweep the save editor's stamp, stale warning, staging races and resets
- Sweep launch arguments, card keys and settings page smells
- Sweep an event with no way in, an empty search word, shared table and search parts
- Sweep search tags, a stale live read, the count field and icon retries
- Sweep a Mark popover reopening, refused clipboards, a stale load frame
- Sweep the shell and backend commands
- Sweep container checks, update checks and store resets
- Sweep bounds checks, shared readers and parse steps
- Sweep save, mod folder, xlink and tagfile guards
- Grow the child's equipment file entry with its parse, not its bytes
- Sweep slot imports, mem input checks and command plumbing
- Sweep shared helpers, a checked cow event rename and the room file writer
- Sweep setup gives, enemy life reads and flow walk helpers
- Sweep Banc rereads, patch read errors and duplicated graph wiring
- Sweep lost start errors, quit waits and step checks
- Sweep probe argument panics, a one-shot GameData load and lost session logs
- Sweep short spot arrays and stale notes
- Sweep the pause-menu check and archive bounds
- Sweep the bench's flag dedup, zip size caps and stray docs
- Sweep the rebuild's pipe reader and stop, and name repeated keys
- Sweep the starting inventory and quest steps
- Sweep the turn service, vision replies and tool table
- Compile and clippy errors from the sweep, found on CI
- Sweep flag search, backups and room loading
- Sweep shared sale setup and names
- Sweep shop slot finding and stand-in tables
- Sweep kind filter, hash lookup and duplicates
- Sweep install cleanup, test scratch folders and exp tests
- Sweep grant placement, shared helpers and nits
- Compile and clippy errors from the sweep, found on CI
- Point the new Value users at the known field const
- Sweep trims, atomic writes and docs
- Sweep the key table, labels file and ledger
- Sweep the live reader, world building and the meter icon
- Compile and clippy errors from the sweep, found on CI
- Sweep solids, floors, jump limits and shared geometry
- Sweep reach and trace limits, border kinds and shared water geometry
- Compile and clippy errors from the sweep, found on CI
- Point the sale flow edits at the known Value field const
- A preset's choice options go by AP's spelling
- The Deku Tree scrub room has no way down, and baselines rederived
- Take the value param's name from the known fields
- Open the dump before boot, mem and sweep report read names
- Take the flow value key from the game names
- Walk the empty bow's way to Link with null checks
- Name the setter's value by its known field
- Read the flow value key from the known fields
- Read a quest's steps from its own keys only
- Suggest actor names, not list positions, in Test Setup's Near
- Keep a log line that reaches the Logs page out of order
- Only say a target is running when the dialog names one
- Name the flow value key through the known field
- Warn when a live flag read for the waters fails
- Read the setter's value key from the known names
- Refuse a rebuild when the config can't load
- Check out the floors table with LF on every OS
- Bring back the label helper the merge dropped
- Put an enemy's Life back on any failed fight
- Refuse a never-ending settle on a leap, before any side effect
- Reject directories whose child ranges overlap
- Find a header that just fits, and keep name read errors
- Fail a link or a source swap before marking its output read
- Keep every animation offset from the file in bounds
- Load the small key's pack only for a seed with copies
- Test the opening's grant itself when nothing leads to the autosave
- Keep a written save saved when its new stamp can't be read
- Stop a failed step's clock as soon as the run ends
- Keep the rebuild dialog's buttons as they were while it fades
- Let a late failed start clear only its own run
- Check and change the Archipelago client's page in one lock
- Name an imported target clear of every game's targets
- Satisfy clippy on the free-name check
- Regenerate the bindings for import_target's doc
- Report a stop that left the mod on as a failure
- Give every atomic save its own temporary file
- Replace a kept save by swapping, never by deleting first
- Prune every old log past a stuck one, and say so
- Test a same-second backup for real, keeping its permissions
- Let a sweep that died without a word lapse after the lease
- Judge only a real empty reply, not a broken endpoint
- Never delete the only copy of an earlier keep
- Give a sweep from an older state file a lease from the load
- Put an enemy's Life back on an error only while it's there
- Size a shape header by the furthest field read
- Loose rupees and hearts count as EIE debt
- Catch a build info call that throws before it returns
- A numbered choice takes its own number in a player's YAML
- An export to a new folder keeps the ids the world gave out
- An install or uninstall stops the running Archipelago client
- A failed Connect in the installed-seed header shows its error
- Give an item from outside the slot's pool instead of jamming the queue
- Count only a rise of one in the death counter as a DeathLink death
- Trim the server address before connecting
- The Installed card counts checks, not chests
- Read the item add from the build table's entries
- Every new game starts the Deku Tree's slingshot room solved
- Clean another slot's names, and page a stone too long for its box
- Wrap stone lines at 50 characters, not 67
- Pick the highest stamp by number, in a folder and a package alike
- Find the frozen call and its shells by the file's structure
- The Get Started card stays gone after the mod comes off
- Connect refuses until the stopped client has ended
- Every install and connect checks the seed's world version
- Each game on a machine keeps its own installed seed
- A socket another build shares runs only the build a process is in
- A start inventory's names from the other progressive mode count
- A received item that lands counts as given, whatever fails after
- A location the room doesn't know no longer blocks every send
- A trouble that lasts is said once, and a dead game says so
- The save isn't held against the server's items before they arrive
- A save loading never reads as Link's death
- The Connected strip says when the game isn't answering
- Uninstall keeps the settings lines that don't point at the mod
- A root curve's data lands in the same room every run
- Regrowing grass copies its group instead of a loud node
- Put the child tunic on where the armor actor is created
- Let child Link take a tunic off with the Kokiri Tunic
- Mark the tunic child Link wears in the equipment menu
- Skip the intros guarded by their own played flag

### Faster

- Ask once per level whether Link owns it
- Work out each check's forbidden items once, not once per seed
- Read the game data once for the export's many seeds

## [0.13.0] - 2026-11-24

### Added

- Rooms that lock until cleared, rising chests, the Boss Key chest

### Fixed

- The hook freezes any trap by name, so traps stop filling the table
- A line left with one level isn't climbed
- A failed install takes its half-written mod off, and the app shows why

## [0.12.0] - 2026-11-23

### Added

- A local room for tests and a standard bench
- All-on gains the stage 3 options
- Derived baselines for the other eleven dungeons
- `dev here`, Link's spot and dungeon room for a room file
- Room-set, room-add and rooms, writing confirmed room files
- Start with any of the eight masks, each its own cell
- Link keeps every mask the shop lends and every mask he sells
- Start with any of the eight masks, each its own cell
- Shuffle-masks puts the eight masks in the pool
- Set-exit and set-inside, and each ledger row's ways in
- Mask select, cycling the Equipment page's mask slot
- Live bench metrics and connect timings
- Rooms and the bench on another machine
- A name for every dungeon room
- A Trade section with a cell per trade item
- The fifth bottle
- A Masks section, one cell per mask
- Swap Link's age where he stands on maps with no other-age version
- Business Scrub Seeds get a cell in the grid
- Several games on one machine, as slots
- Beside a sweep, a machine plays one game more at most
- Offer pots, crates, rocks, grass, hives, scrubs and the race
- Mark the settings Archipelago doesn't offer
- No stones or medallions in the starting inventory
- Hearts from heart containers and pieces
- Rupees as a Quest cell, and no Status fields
- Columns of Inventory, Trade and Songs beside Equipment, Upgrades, Quest and Masks
- The world runs the pool trades, offering Shuffle Masks and Bombchu Bags
- The starting inventory follows the bag settings

### Fixed

- Enter a shutter's far part from every room entered at its near one
- Drop the test module's unused map import
- Show each check's need as it reads in its era
- Move the far code out of the padding after text
- Draw the mask slot's picture and keep a mask pick for both ages
- Bench rows there go to a mktemp file; refills as the spec names
- A room started over ssh outlives the session on Linux
- The pipe to a room there writes each line through
- The server's shell line is unix-only, like its users
- Keep the shared list clear of sloperinaGZ's slots
- The arsenal fills the Giant's Wallet, 1000 rupees
- The arsenal holds Improved Spin
- The arsenal holds 100 Gold Skulltula tokens
- Magic shows its tier as pips, like the upgrades
- The Kokiri Tunic shows held and locked on the Inventory page
- Wait a frame between starting grants
- Only a broken holder takes a drop's tick
- Take filler from the pool these options hold
- The Inventory panel's wallet starts at the child's
- Starting heart containers draw full on the HUD

### Faster

- One flagmap graph a test process
- Derive borrows the flagmap graph, so its tests share one
- Open the dev dump once a test process
- Send bridge requests together, up to 8 in flight
- Keep GameData's pointers, checked on every read
- Skip the pointer check when every pointer is fresh
- Fewer round trips to ask the hook and check for play
- Find a pass's places in one scan of every map

## [0.11.0] - 2026-11-23

### Added

- Sort collision meshes by the game's collision filter
- Stand Link on collision floors the navmesh leaves out
- Take checks from where Link enters a room, by hand reach
- Link edge jumps onto lower floor, where collision is read
- Dungeon Rewards, Maps and Compasses, Keys and Fortress Keys join the AP world
- Confirmed entries that name a spot, read and checked by derive
- All and None on the starting inventory, for Full Arsenal

### Fixed

- Maps and Compasses deal anywhere, so say so
- Give each group copy its own sensor Areas
- Leave the lift-only crates out of the shuffle
- An AP seed's key copies can sit in other worlds
- Show our items from another slot though this slot never deals them
- An AP notice's popup credits nothing
- Give the new-game grid the Magic Meter's IsGet

### Faster

- Each redraw encodes once a process, kept by its inputs
- One AP export a process, its seeds built at once, one off seed for the gift test

## [0.10.0] - 2026-11-23

### Added

- Cut the graph at the meshes level pieces collide with
- Measure gold skulltulas from floor Link stands on
- Derive the Deku Tree as a child, with crawls and shutter sides
- Stage 2 check kinds join the Archipelago world
- Log through the log facade, the CLI to stderr
- The app's own log, in app-<time>.log and live to the page
- An App > Logs page with the app's own log
- Quest steps, what moves each one and what waits on it
- Read or write one placement's own flag
- A built stand-in's take sets its own Bool, without the hook
- Every pickup stand-in plays its get on each take
- A twin breaks along with the holder whose drop was taken
- A stand-in's take ticks its holder without the hook
- Zootr flagmap quests, the quest catalogue
- `zootr logic explain` shows what derive sees round a spot
- Mark a dealt pot in gold until Link picks up its item
- Gold braces on the big crate, gold leaves on Hyrule Field's shrubs
- Mark every breakable kind, through one look seam
- Measure how far from a holder its button prompt shows
- Sheik stays in the crater until Link has her gift
- The weeding Kokiri offers his weeding until he pays
- Zootr logic quest-gates, the quest gate audit
- A graph's read gates only the node it feeds
- Skip the checks the maintainer keeps out of the pool
- Beating Phantom Ganon promises the forest sage quest

### Fixed

- Read the installed seed's flag for each check
- Name each gift location by its giver, not "<giver>'s Gift"
- Read the crate's folder when the build script runs
- Zelda's moat checks and the Closed door wait for her scene
- A skip seed's Door of Time opens to the Song of Time
- Name the door quest through get() in the catalogue test
- Read the AP data folder from the run-time CARGO_MANIFEST_DIR
- Paint the pot's band on its shoulder and its Triforces on its belly
- Skip the holder's new look field in the spots match

## [0.9.0] - 2026-11-22

### Added

- The child Bow fires arrows, magic arrows too
- An empty bow says the ammo its own projectile uses
- The child Bow's button guide says Shoot Arrow
- Offer Met Zelda in the AP world
- Deku Tree room B's scrub, settled by playtest
- Din's Fire also gets room B's scrub out of the ground
- A bomb also gets room B's scrub out of the ground
- An age switch lands at the arrival point nearest Link
- Offer Gerudo Fortress Freed in the AP world
- The adult Boomerang's throw and catch sounds
- Knowledge entries can name a check
- Each weapon's range, Din's Fire's radius among them
- Gold skulltulas get room checks from their height
- A live room's gold skulltula takes its room rule alone
- Child Link swings the two-handed swords, with his own yells
- Read the Havok meshes level pieces collide with
- The valley bridge and its neighbours follow the carpenters
- The running man's race needs the carpenters freed
- Boot an adult start and --spawn straight into their map
- Each Start item says where it came from
- Each Link draws and puts away the other's items with their sounds
- Watch ranges for one-frame states, and find without a region list
- The adult Slingshot, aimed with its own clips
- Songs and NPC Gifts join the Archipelago world through when rows

### Fixed

- The child aims the Bow with the Bow's clips
- The Deku Seed hash test needs the dump's names
- A check the options shut off gets filler, not a free spot
- Add the reach module the last commit named
- The child's two-handed rolls move as his own
- Lend each Link the other's Cba archive, so a two-handed tap swings
- Each Link keeps his own eyelids in the clips he borrows
- A climb down into water reaches the water's shore
- Copy another slot's Magic Meter or boss key
- Read mesh sections stored as plain floats
- An adult start holds the Master Sword only from its start inventory
- Size each carpenter's rescue schedule like his Step01 one
- Number assets over fixed-size call chunks
- The Songs description names all twelve songs
- Copy String64 sets and copies into a cut scene's caller
- An adult boot marks the Temple of Time as entered
- Leave a nested module's holders out of copy wiring
- Filler name without options, dump job runs only the export's slow test
- The client sends the checks a seed hands over at the start

## [0.8.0] - 2026-11-22

### Added

- Master Sword shuffle
- A file written twice builds on its first write
- Child Link uses the Hammer and hooks, adult Link Deku Sticks and the Boomerang
- A choice of three or more options is a select
- Every setting sits in a named section that folds
- No tutorials on by default, the running race and 100-token reward off
- A setting that needs another greys out until it's on
- A button to check for updates now
- A changelog of every release, loaded as you read
- Every section's header gives its description and count
- Logic & access leads the pages, Inventory closes them
- Each release in the changelog is a fold, only the newest open
- A new game starts with the Master Sword by default
- Zootr flagmap, a graph of the game's state (phase 1: event flows)
- All and None in every section with toggles
- A page's reset goes to the defaults or the last seed
- Zootr flagmap live, the running game's value of each state
- A search at the top of every page, docs-site style
- The search scopes to a group, and a lone group shows it all
- A setting that takes the magic meter off the magic items
- With magic apart, no meter check thinks a magic item brings the meter
- A Magic Meter item, and magic apart from the magic items by default
- The tracker and starting items get the magic line and both fairy powers
- The Archipelago world gets the Magic Meter
- Every destructive button asks for a second click
- Scene logic, phase 3: graphs, placements and actors
- Actor AI and the asks table, phase 4
- Pouch tables as states, phase 5
- Only what the dump holds, no hand tables
- The spinning pot's heart piece is a check (EIE)
- Child Link uses the Megaton Hammer
- The child's Hammer yell and slam clang
- A Win Condition section with Rainbow Bridge and Ganon's Trials
- An Open rainbow bridge that sets only the walk-in played flag
- Ganon's Trials Done sets only the barrier state
- The rainbow bridge by its setting, the tower by Ganon's Trials
- Read the old bridge and trials names as the Win Condition
- Ganon's Trials All Six asks for every trial's tools
- Rainbow Bridge is tested
- Trace, the arsenal probe and a full-gear start for measuring room logic
- Save give puts --start words onto a save
- Equip puts an item on ZR, or gear on or off
- Link's reach comes from logic/limits.toml, measured or read from his parameters
- Room files, confirmed over baseline, and flags the solver gains
- Zootr logic derive --kinds catalogs every dungeon object kind
- Dev face turns Link to a placement, then ZL, for aiming
- Zootr logic derive DUNGEON writes its room files and links
- Room checks and flags wait for their dungeon to go live
- Room files get their checks, and shutters their flags
- Zootr logic audit lists the room files' playtest queue
- Room files hold their exits and arrival spots
- A live dungeon's rooms are places of their own
- Say where each jump link is narrowest
- Face turns Link toward a spot as well as an actor
- A cheat table search for the values that follow a state
- A Door of Time choice, Closed or Open
- A Gerudo Fortress choice, Normal, Fast or Freed
- Drop the Claim Check preset
- A Met Zelda toggle, with the story checks given at start
- Mark the checks the opening gives as given at start
- Reshuffle Logic & Access and fold Dungeons into Shuffles
- Lock the starting inventory tiles a setting gives
- Freed leaves the thieves standing, so Fortress Keys goes with it
- Met Zelda takes Zelda's Lullaby out of the pool
- Setting captions link to the settings they name
- Leap runs a jump across a gap and times X by where Link is
- Leap reports run speed and air, from a 3 m run-up
- A measured child level jump settles the Deku Tree's gaps
- A placement plays the event its params name, so derive finds room clears

### Fixed

- Take the forced Master Sword from a swordless Link after a pull
- The wake-up scene hands a swordless adult no Master Sword
- A skipped first pull still runs the closed door's first-pull path
- The animation file gets the same RESTBL slack
- The Megaton Hammer waits for its own change
- Each Link borrows every one of the other's animation archives
- A lent archive hides every clip its Link already has
- A lent item clip moves as its Link's plain one
- Drop the help bubble beside the sidebar's status pills
- With no seed built, the page reset leads with the defaults
- A section without toggles counts what's "off default"
- The palette's arrows scroll the list and never lose a press
- Done says what is still missing
- Show "Loading…" while the spoiler loads
- Name the table's columns, and point the empty state to Play
- A toggle with an unmet requirement shows off
- The changelog can retry a failed fetch
- A choice with an unmet requirement shows no pick
- The Magic Meter's sigil reads green, not gold
- The magic setting sits in the Item pool section
- Name the roll button
- Give same-named buttons names of their own
- Lower an item's tier from the keyboard
- Let a keyboard reach a badge's tooltip
- Drift always measures from "the last seed"
- One name for the mod, values, spoiler, badges and tabs
- One Filter box, plain flag types, the platform copy key
- Generate only adds to History, Standard gets a sword
- Tooltips say what a button does, not its label
- Title Case for names, buttons and menu items
- The changelog and find's seed results leave the spoiler's icon
- Read links the game converts across types
- An age switch with no other-age map lands at the Market entrance
- The Kakariko gate preset moves the Fire quest past the letter
- Beating Ganondorf needs Ganon's Castle's boss key
- Save give names starting by its path, as main moved its import
- The Deku Tree's Lower Three Deku Sticks needs explosives or fire
- A cell door on a freed carpenter only opens
- The world holds the places any one option opens
- Met Zelda leaves Zelda's Lullaby to Impa's check
- Plainer wording for what Met Zelda takes out of the pool
- Drop the item import Met Zelda's lullaby edit used
- Leap steers by where Link goes, never ZL

## [0.7.0] - 2026-11-21

### Added

- Watch for foes that wake during a shot and slay them
- No-pickup-texts, so a first recovery heart or rupee doesn't stop Link
- No-pickup-texts on by default
- One Tip for every hover hint
- Help bubbles, from one catalog of topics
- Explain the app's pages with help bubbles and tips
- Tuck rare fields under Advanced, list the variables
- A developer tools switch that hidden tools obey
- Hide developer tools behind the new switch
- Warn that the Flags tab edits the save directly
- One code patch for every seed, the table as a cheat
- King Zora moved, Jabu-Jabu open and the Zora's River waterfall open
- A welcome screen, a Get started card, and stuck states that point the way
- Rebuild command and patch list are developer-only fields
- An IPS of the whole patch for a Switch running Atmosphère
- A bad game dump says what's wrong in one sentence, with the raw error behind Details
- Live, builds, Rebuild, the update and the Save Editor say what's wrong in player words
- Adult Deku Tree, the debris at its mouth gone
- Shuffle which dungeon each dungeon door leads to
- Follow shuffled dungeon doors
- List each shuffled dungeon door
- Blue warps keep Link's age while doors shuffle
- Each dungeon sets its own Bool as Link arrives
- Reveal each shuffled door as Link goes through it
- Shuffled doors clear the adult Deku Tree's debris
- Gerudo Fortress fast, one carpenter counts as four
- A starting nut or stick bag shows its slot from the start
- Controls that can't act while the game runs say why instead of failing
- Change dots mark drift from the installed seed, not changes from the defaults
- Enable all, Disable all and Reset to defaults on each settings group page
- One drift bar on every settings page, worded and reviewed like Play's pill
- Gohma counts for adult Link, and his blue warp keeps adult Link adult
- Link's Pocket, Rauru's check given in the opening with the Door of Time open
- The adult catches the Boomerang
- Starting age, child, adult or random
- Hide a live actor's model, and read each actor's placement
- `dev nearby` and `dev hide`
- `dev_nearby` and `dev_hide` commands
- Live actors section in the dev panel
- Every read hides again a listed actor found shown
- Adult Jabu-Jabu, off, always or after Morpha
- Jabu moves off the ice path, and what he'd swallow makes room
- Adult Jabu is sick while the fountain is frozen, happy once it thaws
- Dev panel redesign: fixed header, five tabs, activity line
- Starter bags, the nut, stick and Bombchu bags in the pool
- Bombchu Bags show their bomb bag in the Bombchu's blue
- Read a shape's attributes and bones, and replace a mesh part by part
- The Small Bombchu Bag holds Bombchus, not bombs
- The bags wear the Bombchu's navy and gold, not one blue
- The Small bag gets the red stripes the Medium and Large have

### Fixed

- No-pickup-texts covers the fairy too
- Name no target in what the app shows
- Describe a target as where you play
- Drop tips that only repeat what's shown
- Let the dev panel's hook follow its own switch again
- A removed patch on a build of today's code reads as current
- A target runs only when its app does, not when a command names it
- A moved door takes its dungeon's first-arrival scene
- Read the game once and try up to 100 door layouts
- Items shows only a save played since the installed seed went in
- A moved door carries what its dungeon needs inside
- Two hundred door tries, so a seed almost never runs out
- Drift words live in the seeds store, so the review file exports components only
- An actor no placement made has no hash
- Jabu opens his mouth the first time Link swims up
- The place search no longer stretches down the Warp tab
- Whole seeds with the bags shuffled write again
- The Medium and Large bags carry the Small's rewritten param
- Size the Small bag's rewritten param like the Medium's
- Give the Bombchu slot a saved cap, so a bag get fills it
- Give each Bombchu Bag a pouch count, so the next chest gives the next bag

## [0.6.0] - 2026-11-20

### Added

- Stable file names, linked from the README
- Unlink an input back to a value, and repoint a child
- Gold Skulltulas by day
- Photograph every check untouched for the ledger
- Swing the camera off Link's back, and keep him alive
- Default the camera swing to 200 ms around, 300 ms up
- A survey mode that shoots every spot and keeps the best two
- Shoot close-ups first and keep the frame Hob scores best
- Wear the Iron Boots as the adult, so underwater checks sink
- Dive the child to underwater checks, and shoot Gold Skulltulas at noon on a day seed
- Stop a check's tries at the first frame Hob scores 4 or more
- Keep every try's frame in tries/
- --go to stand at a check, --here to shoot it by hand

### Fixed

- One name per OS for the app files and the CLI
- Raise each holder before its photo, and ask Hob by name
- Beat gate-only enemies before a shot, and stand back first
- Read Hob's survey score when it comes back as a number
- The child looks down into the water instead of diving
- Drop a landing in the air to the floor, and look up at a high holder
- --go keeps Link's gear and turns infinite health on
- Clear foes a death spawns and ones that rise as Link lands

## [0.5.0] - 2026-11-19

### Added

- Zootr mem lists, searches, reads and writes the game's memory
- The in-game UI's pure parts: input, shared slots, cycle mode
- Link picks what the trade slot shows on the pause menu
- The trade slot blooms while Link cycles it
- The trade slot's border turns blue while Link cycles it
- Leave a toggle open as a per-player setting
- Name the small Deku Stick bundle, four chest items and the Dream World
- Export the world graph, pool and options for Archipelago
- The znx Archipelago world
- Cut the trade chain's countdowns on every seed
- The app installs a new release and restarts on it
- Install & restart sits beside the release page and skip
- Links in the notes, skip and install in the footer
- Release links in the popover header, version in the sidebar
- Deal the adult trade chain as ten checks
- Rules for the ten trade checks
- Copies that stand in for another player's item
- The .apznx carries the start inventory
- Open a .apznx and install its slot's mod
- Open an AP seed from the Play page
- A gift may hold what a flow-mate gives (lift narrowing 7)
- A scrub gives an upgrade's level and ammo by what Link owns
- Tick a Business Scrub once Link buys from it
- A shared queue for every game, and a hold for every command
- Play takes this machine's game in the turn queue
- Give a progressive item at the level Link needs next
- An AP seed carries the give branch and a received count
- A dealt give swaps ammo for a red rupee, as a chest does
- The client core: send checks, give received items, report the goal
- Zootr ap connect runs the Archipelago client headless
- Connect the installed Archipelago seed to its room from Play
- Tick cows and the gifts whose Bool the seed adds
- A seed Bool for each gift the game marks with nothing
- Tick each Gerudo thief by its own key or a seed Bool
- `join --both` waits for every game at once
- Tick placements by their per-placement flags
- List the per-placement flags that are set
- Toggle for the House of Skulltula's 100-token reward
- Cows and sales give ammo and a line's level by what Link owns
- The running man's race as a check, with its own setting
- Minigame prize chests hold every upgrade level
- Generate a seed for History without installing it
- Twin each shuffled pot, box, rock and hive with its vanilla self
- Tick a twinned pot, box, rock or hive as Link takes its drop
- Tick Ruto's letter's spot when Link takes what lies there
- The spot list moves to the padding after text
- Gold Skulltulas stand until their drop is picked up
- A check slot sets a Bool when it sells, and the tracker ticks it
- A BoolExp program reads other BoolExps and ORs
- A shelf shows the upgrade level or ammo a slot gives
- Redraw BC1 textures, and probe icons says each format
- Another game's item shows a tinted harp by its AP class
- Minigame prize chests hold ammo
- Another game's item shows a Poe's spirit tinted by its class
- Probe ledger and the accounting test
- Read the spot list from GameData
- Show a check's name from the rule files
- `zootr logic set` edits one check in the rule files
- A one-shot kill bit, and `zootr dev kill`
- A DeathLink option, carried in the seed
- DeathLink in the client
- `zootr dev checked HASH` reads a check's flag live
- Every breakable is a check (EIE #12)
- A holder dropping bugs brings a Recovery Heart
- Routes climb ladders and vine walls
- Dampe's repeat prize chests are the maintainer's call (EIE #8)
- The Business Scrub Seed chests join the shuffle (EIE #9)
- Routes climb down ladders and vine walls
- Seeds carry every slot's name
- Received items show in game
- Swim across water: routes, swimming ashore, dashing
- A writer that can grow a graph
- Sink to a holder under water in the Iron Boots
- Under water, try each side of a holder in turn
- Dive onto a holder under water with the Gold Scale
- Find a graph's root and its first bool selector
- A stale step drop removes itself
- Show a line's level or ammo a step at a time
- The Play page's folder tabs
- One Generate & install split button
- A seed's summary says whether its slot plays DeathLink
- The Archipelago folder's Slot, Room and Client log
- The hero for an installed Archipelago slot
- History filters by kind, and drift skips an AP slot
- The Archipelago tab says who needs what, with the apworld
- Save znx.apworld, the copy built with this app
- The Slot section's help trimmed, the apworld in its header
- Steps at holders quiet logic groups watch, each copy gets its own group
- A second code cave for code that rarely runs
- Fortress Keysanity, the thieves' keys as copies at any check
- An Enhancements group, with Bunny Hood speed in it
- Equipment for both ages, unlocking the Equipment page
- Count on Equipment for both ages, and expose it to AP
- Quiet enemies for drill and sweep seeds
- The two loose keys are checks whenever keys move
- Swords and shields for both ages, tunics and boots stay adult
- Maps and compasses as their dungeon's copies, dealt anywhere
- Count small keys room by room, starting with the well
- Ganon's Castle counts its one key room by room
- Join --on GAME waits for that game alone
- Duplicate a node and grow or swap a multi-input's sources
- A loud-watched holder's copies get nodes of their own
- Read a share code's settings without generating
- The build overview on the Standard tab
- A found ice trap freezes Link once he's free to move
- `zootr dev freeze` springs an ice trap, and `mem` reads `main+`
- An ice-traps setting swaps junk for traps disguised as needed items
- The full-body ice on a freeze, fitted to child Link
- A trap's get window shows "FOOL!" alone
- A freeze lasts about 3 s, for the same damage
- Two Kokiri kids' rupee rewards become checks (EIE #13)
- Quiet mode keeps the enemies a check needs, by rule
- Walk the live actors from the game's actor table
- Slay an enemy for real, by placement or name
- The thieves' keys show a line's level a step at a time
- Storeys by room, and each face's dungeon room
- Each dungeon room's small key count
- Each spot's storey, and locks by the rooms they join

### Fixed

- A cycle starts from the choice and survives its own refresh
- The left stick cycles the trade slot
- A child's trade items aren't greyed in the trade slot
- A launch makes the bridge socket's folder
- One exit per pair of places, and no event that never happens
- Export only what Link reaches, one spot per place, full golden settings
- Give 14 never-reachable chests rules Link can meet
- Biggoron's sword wants the Claim Check, which the chain gives
- Turn updater files off with a config file, not TAURI_CONFIG
- A version the app can't read leaves the sidebar's blank
- Name copies through key_tints' made-item prefix
- A sold scrub takes its leaf with it
- A hold covers only this machine's game
- The riddle scrub shows what it sells, at both ages
- A session with a kept game waits for that game alone
- Refuse to keep a folder that holds no slots
- An Archipelago seed isn't badged as a test, and names its slot
- Receive items despite archipelago_rs's items flags, and test a room
- A give that fails no longer holds up sending checks
- Rule the Spirit Temple's thirteen unruled checks
- Link holds up an ocarina dealt to a chest
- The ocarinas calculate in turn, so Link holds them up
- The ocarinas turn over Link's head in a get
- Grow the save layout for every added Bool and Int
- Tick only by per-placement flags that never reset
- `ap connect` renews its turn while it runs
- Read the controller through direct branches
- Face a person again after closing in, before A
- A gift's line before its grant names the level it gives
- A restore drops the stale slots at the save folder's top
- Count the running man's Purple Rupee as a chest's
- Only playing the game renews a hold, reading it doesn't
- Tick a twinned holder on every take, window or not
- A --mod-dir that is a target's mod folder needs the turn
- Programs the AppImage starts leave its mount behind
- The rebuild tests start their programs through platform::command
- Set and its test read the game's own gamedata when no target is set up
- A client pass gives every item still owed, not one
- A Gold Skulltula keeping its own token stays vanilla
- Let foreign.rs spell out the harp's files
- Refuse a --setting value the setting doesn't take
- Restore other games' items shown by class, lost in a merge
- The spirit's glow takes its class's colour from its material
- Count flying pots as pots (EIE #12)
- `dev checked` says when the seed lacks a check's Bool
- Twin a check that keeps its own item
- Notices take over the amiibo banners
- A burst's first notice shows while the rest are given
- Gives wait only on a burst's first few notices
- Browse… sized for its label, and the seed row wraps
- Folder tabs switch without bouncing, inactive ones tucked behind
- The carpet merchant needs the Hover Boots
- The Graveyard south heart piece chest needs nothing
- King Dodongo's door needs a way past the bomb room's eyes
- A key copy placed by hand is one of the copies dealt
- Tunics and boots stay adult with Equipment for both ages
- Count the thieves' keys as moved, as every shuffle should
- Only adult Link reflects light with the Mirror Shield
- Keep the two-handed swords adult-only
- Name the setting for one-handed swords
- The ladder holds its turn and renews it, from any shell
- A rupee on a shelf never warns the bag is full
- No tutorials skips the shop roof girl's targeting stop
- Name at most 64 ranges a mem_read_many, as Hookshot takes
- Keep each mem_read_many under the game's 1 MB a request
- A check slot's sign says what it sells
- Starting inventory chips in the build overview
- One freeze per trap, and child Link's freeze shows its ice
- Declare the actor a thief's key call is renamed to
- A new game no longer starts the forest sage's quest
- The first swap to adult starts the forest sage's quest
- Declare every actor a rewrite names, and refuse a flow that doesn't
- Slay refuses anything that isn't an enemy
- Slay's lines end without a blank one
- A loose key dealt a line or ammo stands until picked
- A thief's stepped key waits for her to fall, as the vanilla key does
- A thief's stepped key keeps her vanilla gate
- Give each step of a thief's key its own instance name
- Lay a moved thief key where she falls, on the floor

### Faster

- Look a gift up by its hash through an index built once
- Build our crate at opt-level 1 in dev builds too
- Find each GameData value once, read check flags in one pass
- Give one item a pass so the room is answered between gives
- A lean busy look for the AP client and settle
- Look right away when items or a DeathLink arrive
- Keep the client log to its newest 200 lines
- A snapshot in three requests, so the recorder stops hogging the bridge
- Build it as one codegen unit with fat LTO, 2.5 KB smaller
- Keep the dev panel's attached game between commands
- Parse history.json again only once it changes
- Keep the creators and chest gates per dump
- Keep the placed checks and shop slots per dump
- Skip cutscenes with the seed's flows
- Keep the catalogue, arrivals and exits per dump
- Parse the mod's maps a batch at a time on every core
- Serialize the changed maps in batches on every core
