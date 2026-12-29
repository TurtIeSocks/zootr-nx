# Finding out what the game does

Ask the game's data, never memory of another version: this is a remake, and it
differs from the original in places that matter. The skill
`.agents/skills/ask-the-game/SKILL.md` walks through it.

`zootr` below is `cargo run -q -p zootr-cli --`. All of this needs a dump.

| Question | Ask |
|---|---|
| What's placed where, what an actor holds, what a value is, what a text says | `zootr probe` |
| What sets, reads or follows a flag, and what a quest step waits on | `zootr flagmap` |
| What an event does, step by step | `zootr flow NAME` |
| What a rule makes of a check, and why | `zootr logic why` |
| Where the running game keeps something | `zootr mem` |
| Where Link is and what's around him, in the running game | `zootr dev state`, `zootr dev around` |

- Each takes `--help`, which is the truth about it.
- When none can answer, add a subcommand in Rust (`probe` is in
  `crates/zootr-devtools/src/probe/`). Not a scratch script or a scratch test:
  the next person has the same question.
- Every `flagmap` edge cites the flow and event it came from. Cite it too.
- What a minigame asks for before it starts is in its event flow. Read it there
  rather than play to find out.

## What stays on your machine

The dump, anything decompiled or extracted, game text and long lists of the
game's names. In a commit, an issue or a pull request, say what you found in
words and name the command that shows it, so anyone with a dump can run it.

Other projects for the original game are fine to read for how it behaves. Never
copy or port their code.
