# An agent plays, through `zootr-mcp`

`zootr-mcp` is a server an agent plays the game through. One process plays one
run: it builds the seed, boots the game, hands the player its questions, and
writes a report. `zootr` below is `cargo run -q -p zootr-cli --`.

## Set up, once

1. The game has to start from the app's Play button first, with a target picked.
2. That target needs two more things, under Advanced on its card, once the app's
   Developer Tools setting is on. Harness Environment holds the line your app
   takes its save folder from, with `{save}` for the folder. A Control Socket or
   a Control File lets the server press buttons. An app with neither can't be
   played by an agent: have a person play.
3. `zootr target harness` makes a target for agents beside it: the same game on
   folders of its own, so nobody's saves or mods are touched. `zootr target
   check` says whether it's ready.
4. `make play-server` builds `target/release/zootr-mcp`, and on macOS signs it
   to read the game's memory. Build it again whenever the code changes: the
   server's own build is what makes the seed.
5. Register it with your agent as a stdio server, with absolute paths:

   ```sh
   claude mcp add zootr -- REPO/target/release/zootr-mcp serve \
     --starts REPO/.playtests --session playtest
   ```

   Another agent takes the same command and arguments in its own settings. If it
   limits how long a tool may run, allow 20 minutes: `start` builds a seed and
   boots the game before it answers.

Make the folder `.playtests/`. Git ignores it, since starts name the game's
maps.

## Write a start

`.playtests/NAME.toml`:

```toml
note = "What the run is for"  # the player never sees this
box = 20                      # the run's minutes

[seed]                        # `zootr shuffle`'s options by their long names
setting = ["pots=true"]
place = ["HASH=ITEM"]         # `zootr census` has hashes, `zootr items` names

[setup]
age = "child"
spawn = "MAP/SPOT"            # `zootr spawns` lists them
give = ["bow", "arrows"]      # short words, or names as in `place`

[[question]]
ask = "One question a look at the game can settle"
minutes = 5
```

- The player gets the questions and nothing else, so each says where the thing
  is, what to do and what counts as a yes.
- To try several things on one pot, rock or crate, turn on `breakables-respawn`
  and open each question with leaving the map and coming back. Without it they
  stay broken for about a quarter hour. For anything else that's used up, write
  a start for each try.
- With nothing under `[seed]` it's the Randomizer favorite with cutscenes
  skipped, the forest and the Kakariko gate open, and a child's kit. What you
  write there is laid over that. `defaults = false` drops it.
- `[setup]` also takes `defaults` (`NAME=VALUE` game values), `progress`
  (`QUEST=STEP`), `near` (a placement to stand beside), `hour` and `switches`.
  Health is held full unless `switches = []`.
- `yes = ["NAME=VALUE"]` on a question names the game value that settles it.
- Leave `on` out: it names a game in a turn queue, and you have none.

Then check it, which needs no game: `target/release/zootr-mcp check NAME
--starts .playtests`. A wrong name is refused with the nearest real ones, or the
command that lists them.

Done when the check prints your questions and says the seed builds.

## Play

Hand the start to a separate agent if yours can start one, so the one who wrote
the change isn't the one judging it. It gets `player.md` beside this file and
the start's name, nothing else.

The run takes this machine's turn, so one run plays at a time. A refusal says
who holds it and how it's given back. If a run was killed and nothing is
playing, `zootr turn free --force` clears its turn. A turn a person holds is
theirs to give back.

One server process is one run. For the next, reconnect the server (`/mcp` in
Claude Code) or start a new session.

## Read the report

`finish` answers with the path of `report.md`: each question's verdict, its
frames, what gave up and why. Look at the frame behind a verdict before you
repeat it, above all one that surprises you.
