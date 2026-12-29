# Contributing

Read the rules first. A pull request that breaks one can't be merged.

Working with an agent is welcome. It reads [AGENTS.md](AGENTS.md), which holds
the rules in short and says which file in [contributing/](contributing) to read
before which work. The files there are for people too:

| Topic | What it covers |
|---|---|
| [names](contributing/names.md) | Naming the game's things and ours in code |
| [crates](contributing/crates.md) | Which crate code goes in |
| [tests](contributing/tests.md) | What to run, with and without a dump, and what CI checks |
| [logic](contributing/logic.md) | Writing a rule |
| [derive](contributing/derive.md) | Logic worked out from the game's rooms |
| [app](contributing/app.md) | The desktop app's layers, stores and components |
| [game-design](contributing/game-design.md) | What a shuffle, a setting or a hook must hold to |
| [research](contributing/research.md) | Asking the game's data |
| [playtests](contributing/playtests.md) | Seeds for a test, played by a person or an agent |

## Rules

- No game data in commits. That means no game files, dumps, extracted romfs,
  decompiled or disassembled code, text, art, audio, or screenshots of
  assets pulled from them. zootr reads the player's own dump at runtime.
  Tests that need the game read it the same way.
- `dump/` and `re/` are ignored by git and stay local. Don't force-add them.
- No target names. Don't name any app that runs the game, in code,
  comments, docs, tests, commit messages or pull requests. Where the code
  needs one, say "the target", or "a target with a bridge". A target is
  configured by the user and nothing in the repo knows which one it is.
  Write as if the game runs on its own console.
- Game names go through typed consts, never as text, and a check or a
  placement never goes by its hash. That covers code, comments and tests, and
  the app, where a cell draws a glyph the Rust side picks. A test that needs a
  made-up name uses one like `Item_A`. [names](contributing/names.md) says
  where each kind of name comes from and which lock to commit after using a new
  one.
- No help obtaining the game or dumps, in issues or anywhere else.
- Tests skip without a dump. A test that needs the game gets it from
  `zootr_game::game::dev_dump()` and returns early when that's `None`:

  ```rust
  let Some(romfs) = zootr_game::game::dev_dump() else {
      return;
  };
  ```

  CI has no dump, so a test that panics without one fails the build. Put
  your own dump at `dump/oot.nup` to run these tests too.

## Building from source

Tools:

| Tool | Version | Why |
|---|---|---|
| Rust via rustup | Pinned in `rust-toolchain.toml`, installed on first use | Everything |
| `aarch64-unknown-none` target | Listed in `rust-toolchain.toml` | The code patch that runs inside the game, built by `crates/zootr-patch/build.rs` |
| Node.js | A current LTS | The app's UI |
| pnpm | Pinned in `app/package.json` (`packageManager`) | The app's UI |
| Tauri's system libraries | See Tauri's prerequisites guide | The app. Linux needs webkit2gtk 4.1 and friends |

Build:

```sh
git clone <repo-url> zootr-nx
cd zootr-nx
cargo build                     # the CLI and the app's Rust side
cd app
pnpm install
pnpm tauri dev                  # run the app
```

On macOS, live reads need a binary signed with the debugger entitlement.
`pnpm tauri dev` signs the app for you. For the CLI, `make zootr` builds
and signs it, and `make live` runs `zootr live`.

A release's CLI and the app take only the commands a player uses, the ones
in the [guide](GUIDE.md#the-cli). The rest (`probe`, `logic`, `dev`, `play`
and so on, all in `zootr --help`) are the `developer` feature of `zootr-cli`,
on unless a build says `--no-default-features`. With it the CLI plays and
installs on the targets `zootr target harness` makes, never the ones the app
shows. A new command goes in `crates/zootr-cli/src/cli/developer/` unless
players need it, and `make clippy-release` checks the CLI without them.

## Repository layout

| Path | What it is |
|---|---|
| `crates/zootr-raw` | Reads the game's maps and fields as they are, with nothing decided |
| `crates/zootr-game` | What the vanilla game has, read from its dump: names, flags, flows, actors, saves |
| `crates/zootr-ids` | Our own words and plain types: settings, items, places, events |
| `crates/zootr-logic` | The logic: its data and rules, the world built from them, and the engine that plays it |
| `crates/zootr-content` | What the randomizer invents: its items, events and notices, and the menu they show in |
| `crates/zootr-cosmetics` | How the game sounds and looks beyond what a seed deals: music, colors, models |
| `crates/zootr-patch` | Builds that code and writes it as the files a mod is made of |
| `crates/zootr-edits` | The shuffles and the time savers: what a setting changes in the game |
| `crates/zootr-seed` | Making a seed and its mod, and what reads one: hints, spoiler, tracker, maps |
| `crates/zootr-ap` | Archipelago: the world's data, the room and its client |
| `crates/zootr-services` | What outlives a seed: config, history, runs, installs, the turn on a game |
| `crates/zootr-derive` | Works out what each check needs from the game's rooms, and draws the maps |
| `crates/zootr-live` | Reads and drives a running game |
| `crates/zootr-devtools` | The developer commands: `probe`, the audits, the self test, `zootr app` |
| `crates/zootr-cli` | The `zootr` command line |
| `crates/zootr-mcp` | The server an agent plays the game through |
| `crates/zootr-hook` | Code that runs inside the game, for progressive items |
| `crates/ounce-formats` | Readers and writers for the game engine's file formats |
| `crates/ounce-romfs` | Opens the game's extracted files and builds a mod over them |
| `crates/nup-format` | Reader for `.nup` game dumps |
| `crates/oot-api` | The library for other projects: the game's names and data from `zootr-game`, with its quest steps, checks and placements as types |
| `crates/oot-dump` | Makes them as `oot-api` builds, from the dump or `oot-api.lock`, the `checks.toml` files, `checks.lock` and `placements.toml`. Makes the names in `zootr_game::known` too |
| `app` | The desktop app: Tauri 2, React and TypeScript |
| `examples/outside` | A project outside the workspace that uses `oot-api` |

## Before you push

Run the format check, clippy and the tests that cover your change, then push and
open the pull request. CI runs the rest. [tests](contributing/tests.md) says
which tests go with what.

```sh
make fmt-check clippy
cargo test -p CRATE --lib -- module::
```

If you have a dump, run the tests that need it for what you touched: CI runs
those only after the merge. `make ci` runs every check that needs no dump, if
you'd rather have it all. `make help` lists every build, test, generator and CI
step the repo has.

- Use `--lib --bins --tests`. It runs the unit tests and the integration
  tests in `crates/*/tests`. A bare `cargo test --workspace` also runs the
  doctests, which are very slow.
- `app/src/bindings.ts` is generated from the Tauri commands. When it's
  stale, `bindings_are_current` fails and rewrites it. Commit the new file.
- `make example` builds `examples/outside` and every example in `oot-api`'s
  docs, with no dump. After using a new name in `examples/outside`, run
  `zootr api lock --project examples/outside` and commit its lock.
- `crates/oot-api/README.md` is the library's guide, on GitHub and in
  `cargo doc`. When what it shows changes, change it in the same PR.
- `make doc-check` builds the library's docs and fails on a link to nothing, or
  to something private.

## What CI runs

| Job | Runner | Commands |
|---|---|---|
| Rust | Linux, macOS, Windows | fmt, clippy, tests, and on Linux `make example` and `make doc-check` |
| App | Linux | `pnpm install --frozen-lockfile`, typecheck, lint, tests |

macOS builds the live memory code for real. Linux and Windows build its
stub, which reports that live reads need macOS.

## Testing the Archipelago world

Both commands need an Archipelago checkout with its `.venv`, named by
`--archipelago` or `ZOOTR_ARCHIPELAGO`. They run on macOS and Linux.

- `zootr ap room up --preset defaults` generates a two-slot multiworld
  (Link and Zelda) from `ap/bench/presets.toml`, hosts it on
  `localhost:38281`, and opens Link's slot. `ap room send ITEM` sends an
  item from the server's cheat console, `ap room status` shows its log,
  and `ap room down` stops it.
- `zootr ap bench` times the export, the generation, the seed open and
  the client's pass for each preset. Run it from a release build: each
  run adds its rows to the private bench file, and a metric more than 20%
  slower than its last three runs is flagged.
- A new AP option joins the `all-on` preset in the same PR. A test fails
  until it does.

## Commits

- Conventional commits: `feat(scope): ...`, `fix(scope): ...`,
  `docs: ...`, `ci: ...`, `test(scope): ...`.
- The body says what changed and why.
- One change per commit.

## Pull requests

The template asks who wrote it, what you ran, who played it and what they saw.
A person's playtest and an agent's are worth the same, and "nobody yet" is fine:
it's played before it merges. If an agent wrote the change, read the whole diff
before you open it.

## Design

Bigger features start as a short design, agreed in an issue before the
code. Ask the game's data with `cargo run -p zootr-cli -- probe` before
writing a scratch test.

## Licence

A contribution comes in under the licence of the folder it lands in:
GPL-3.0 or later, except `ap/znx/` (MIT) and `crates/zbic/` (MIT, as
ruzstd's).
