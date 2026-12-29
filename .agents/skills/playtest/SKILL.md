---
name: playtest
description: See a change in the running game, played by a person or by an agent through zootr-mcp. Use when a change alters what the game does or shows, when a pull request still says "nobody yet" beside "Played by", or when asked to play, test or try something in the game.
---

# Playtest

Read `contributing/playtests.md` first: it says how to build the seed. `zootr`
below is `cargo run -q -p zootr-cli --`.

## 1. Write the questions

One line for each thing the change should do, worded so that one look at the
game answers it: "Does the third pot give a rupee?", not "Do pots work?". Add
one for what it could have broken, and with a setting, one with it off.

Done when a yes to every question would convince you.

## 2. Pick who plays

Both count the same. Ask the person you work for if they haven't said.

- **A person plays**: nothing to set up beyond the game itself. Best for how
  something looks, sounds or feels.
- **An agent plays**: through `zootr-mcp`, on a computer that runs the game.
  Follow `agent-plays.md` beside this file.

With no game on this machine, neither can happen here: write the questions in
the pull request, for whoever plays it.

## 3. A person plays

1. Build the seed with everything under test beside the spawn, and a `--name`
   that says what it tests.
2. Get it to them. `zootr shuffle --hand` installs it on the game picked in
   their app, opens it, and returns once they quit, so run it in the background
   and only once they say they're ready: it replaces the seed they had. On
   another computer, `--mod-dir FOLDER` writes the mod to a folder to copy over.
3. Give them your questions as a short list: where to stand, what to do, what
   should happen.
4. Ask what they saw, question by question. "It works" answers none of them.

## 4. Settle it

Each question ends as yes, no or couldn't test, with what was seen. A no goes
back to the code, and is played again once it's fixed. A couldn't test stays in
the pull request as something nobody has played.

Fill in the pull request's `Played by` and `What was seen in the game`, in
words. Frames are pictures of the game: they stay on your machine.
