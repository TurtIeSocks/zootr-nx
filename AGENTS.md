# zootr-nx

A randomizer for The Legend of Zelda: Ocarina of Time on Nintendo Switch 2: a
Rust workspace, a Tauri app in `app/`, and code that runs inside the game. These
are the rules every session needs. The detail is in topic files.

## Hard limits

- No game data in the repo, an issue or a pull request: no game files, dumps,
  decompiled code, text, art, audio or screenshots of the game.
- No help getting the game or a dump of it.
- Never name an app that runs the game. It's "the target".

## What you can do

| With | You can |
|---|---|
| Nothing extra | Build, change and test everything. Tests that need the game skip, and the names come from the lock files |
| A dump, at `dump/oot.nup` | Ask the game's data with `zootr probe` and `flagmap`, use a new name of the game's, run the tests that need it |
| A target too | Build a test seed for a person to play |
| A target zootr can read the running game from | Watch and drive the game with `zootr live`, `dev` and `mem` |

Something missing is no reason to stop. Do what you can, and say in the pull
request what you couldn't check.

`zootr` here and in the topics is `cargo run -q -p zootr-cli --`.

## Before you start

Read the topic in full before the work in the left column. They're rules, as
binding as this page. If you hand work to another agent, name the ones it needs.

| Before you | Read |
|---|---|
| Build, commit or open a pull request | `CONTRIBUTING.md` |
| Name an actor, item, flag, map, check, setting or any game thing in code | `contributing/names.md` |
| Add a module, move code between crates, split a file, or pick a test's `-p` | `contributing/crates.md` |
| Write or run tests, or read a CI failure | `contributing/tests.md` |
| Write a logic rule, an ability word or a `checks.toml` entry | `contributing/logic.md` |
| Touch `derive/`, `nav/` or a derived file | `contributing/derive.md` |
| Edit or run anything in `app/` | `contributing/app.md` |
| Add or change a shuffle, setting, skip, hook, holder or what the game shows | `contributing/game-design.md` |
| Look something up in the game's data or memory | `contributing/research.md` |
| Build a test seed or plan a playtest | `contributing/playtests.md` |

## Skills

Each walks through one kind of work, start to finish. If yours doesn't load
them by itself, read the file.

| To | Follow |
|---|---|
| Find out a fact about the game | `.agents/skills/ask-the-game/SKILL.md` |
| Add a check, or change what one needs | `.agents/skills/add-check/SKILL.md` |
| Add, rename or remove a setting, preset or skip | `.agents/skills/add-setting/SKILL.md` |
| See a change in the game, or have it played | `.agents/skills/playtest/SKILL.md` |

## Always true

- Game names go through typed consts (`known::*`, `Check::`, `Item::`,
  `Setting::`), never as text or a bare hash.
- A crate uses only the ones below it: move code down or up, never round it.
- Code files stay under 1000 lines, split along a seam. A module with files of
  its own is `name/mod.rs`.
- Every item can land at every check, and what the game shows matches what Link
  gets. Never narrow either to get past a problem.
- Any item Link collects a number of, our own included, shows an accurate count
  as he gets it, out of its limit when it has one (`22/50`), from every kind of
  check. It isn't done until someone has seen the counter in the game.
- A setting that's off leaves its part of the game as vanilla plays it.
- The hook patch is the same for every seed. Settings change data, never the
  patch.
- Logic rules ask for items, not ages.
- Ask the game with `zootr probe`, `flagmap` and `mem`, and extend them in Rust
  when they can't answer, never a scratch script.

## Working

- Branch from the latest `origin/main`, one change to a pull request.
- A bigger feature starts as a short design agreed in an issue. When the build
  would differ from it, ask there first.
- Run the quick tests that cover the change, then push. CI runs the rest.

## Your pull request

Fill in the template, and keep it true:

- Whether an agent wrote it. A person reads the whole diff before it's opened.
- The tests you ran. A test that skipped for want of a dump wasn't run.
- Who played it: the person, their agent, or nobody yet. An agent never says a
  person played something unless they told it so.
- What was seen in the game, in words, or what still needs playing.
