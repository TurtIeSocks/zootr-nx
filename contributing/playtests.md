# Playtests

A change to the game counts as played once someone has seen it there. A person's
playtest and an agent's are worth the same. A pull request says which it was, or
that nobody has played it yet. That's a fine answer: it's played before it
merges. The skill `.agents/skills/playtest/SKILL.md` walks through both.

`zootr` below is `cargo run -q -p zootr-cli --`.

## The seed

- Start from the Randomizer favorite (`--favorite randomizer`). A test that
  needs nothing shuffled starts from Vanilla+ (`--favorite vanilla-plus`), one about
  the vanilla game from none.
- `--place` each check under test and every item it needs, or its item lands
  somewhere else.
- Take away what's in the way, unless the test is about it: skip the cutscenes
  (`--setting skip-cutscenes=true`), open the forest for both ages (`--setting
  open-forest=open --preset open-forest-adult`) and the Kakariko gate (`--preset
  kakariko-gate`).
- Breaking the same pot, rock or crate more than once takes `--setting
  breakables-respawn=true`: it's back each time Link enters the area.
- Be generous with what Link starts with (`--start kokiri-sword --start
  deku-shield`, and so on).
- `--spawn MAP/SPOT` starts him beside what's tested. `zootr spawns` lists them.
- `--name` says what it tests, `--note` what to do.

## For a person

Put every check under test where they can see it from the start. Write down what
to do and what should happen, one line each, and ask for what they saw rather
than whether it works.

## For an agent

- An agent plays on a harness target, which runs the same game on folders of its
  own. The CLI's developer build installs and boots only there, so your own mod
  and saves are never touched. `zootr target harness` makes one from the target
  picked in the app.
- One agent on a game at a time. `zootr turn` says whose turn it is.
- A tool that gave up says nothing about the game. Look at a frame before
  drawing a conclusion.
- A timed hazard is never settled by racing it: an agent moves slower than a
  player. Measure the drain and the route, and compute it.

## What to keep out of the repo

Frames are screenshots of the game, and starts and saves hold its names. None go
in a commit, an issue or a pull request. Say what was seen in words.
