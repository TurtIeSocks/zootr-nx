---
name: ask-the-game
description: Find out a fact about the game from its own data. Use before stating or coding what an actor holds, what sets or reads a flag, what an event or quest step does, what a text says, what a check needs, or where the running game keeps something, and whenever you're about to answer one of those from memory.
---

# Ask the game

This is a remake. What you remember of the original is a guess here, so the
answer comes from a command.

Read `contributing/research.md` first: its table says which command answers
which question. `zootr` below is `cargo run -q -p zootr-cli --`, and the first
run builds it. With no dump none of this works: write down the question and the
command that would answer it, for the pull request, and don't fill in the
answer.

## 1. Find the name

You rarely start with the game's spelling.

| You have | Get the name with |
|---|---|
| A word from the screen | `zootr probe text WORD` |
| Part of an actor's name | `zootr probe actors --gyaml PART --dedupe` |
| Part of a flag's, event's or quest's | `zootr flagmap search PART` |
| A check's name | `zootr logic why "NAME"` |
| A place in a map | `zootr probe actors --file MAP --near X,Y,Z` |

Done when one command prints the exact name you'll ask about.

## 2. Ask

Start narrow, and follow what it prints.

- What makes this happen: `zootr flagmap writers NAME`, then
  `up NAME --depth 3`.
- What this leads to: `zootr flagmap readers NAME`, then `down`.
- How two things connect: `zootr flagmap trace FROM TO`.
- A quest's steps in order: `zootr flagmap quests NAME`.
- What an event does: `zootr flow NAME`, a line per step.
- What a value starts as and when it resets: `zootr probe data NAME`.
- What a placed thing carries: `zootr probe actors --hash HASH --fields`.

`zootr flagmap stats` says what the map doesn't cover. An empty answer from
`flagmap` or `probe grep` means "not found there", never "the game doesn't".

Done when the output itself says the answer. If you had to fill a gap by
reasoning, ask again for the gap.

## 3. When nothing answers

Some things are decided in the game's code, with only their names in the data:
when a sound plays, an animation starts or the screen changes. Say that, and
what would settle it: watching the value change on a target zootr can read, or
the code itself, which `zootr probe main` writes out for a disassembler. An
answer that stops there is a good one.

When the data does hold it and no command shows it, add a subcommand in Rust,
not a script: `crates/zootr-devtools/src/probe/`, its arguments in `args.rs`,
its line in `mod.rs`. A question about what drives what is `flagmap`'s, in
`crates/zootr-logic`. Read `contributing/names.md` and `contributing/crates.md`
before you write it, and send it in the pull request that needed it.

## 4. Report it

Give the answer in words, then the command that shows it. An edge of `flagmap`
is cited by its `#id`. The output stays on your machine: it holds the game's
names and text.
