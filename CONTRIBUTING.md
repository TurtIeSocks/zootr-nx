# Contributing

Read the rules first. A pull request that breaks one can't be merged.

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
- Game names go through `known::*` consts or the logic vocabulary words,
  never as text. That covers actor, item, flag, map and scene names, in
  code, comments and tests, and in the app, where a cell draws a glyph the
  Rust side picks. A test that needs a made-up name uses one like `Item_A`.
  The guard test in `known/guard.rs` enforces this.
- The names of the actors, items, maps, areas, flags, flows, entry points,
  cutscenes and logic modules are made from your dump as the code compiles:
  `item::BOMB`, with the game's own name on hover. After using a new one, run
  `zootr api lock` and commit `crates/zootr-game/names.lock`: a machine with
  no dump has only the names in it. If two branches changed the lock, take
  either side and run it again. With no dump, keep the lines of both sides:
  the command then only drops the names no longer used. A name the game has
  in no file we read is a line in `crates/zootr-game/names.toml`.
- Any other name (a field, a texture, a menu's) is a const by hand in
  `crates/zootr-game/src/known/`. `zootr probe hash NAME` prints the
  `n!(0x…)` to paste.
- A check goes by its name from `oot-api` (`Check::KFLinksHouseCow` is `KF
  Links House Cow`), never by its hash. The names come from the
  `checks.toml` files: rename a check there and the code that uses it has to
  follow before it compiles.
- Any other placement goes by its name too (`Placement::GohmaBox`), from
  `crates/oot-api/placements.toml`. A new one is a line there: its name,
  then its hash. A test fails on a hash typed as a number where it has a
  name.
- A quest step (`DoorOfTime::Step02`) comes from `oot-api` too, checked
  against the dump as the code compiles. After using a new one, run `zootr
  api lock` too, and commit `crates/oot-api/oot-api.lock`.
- What a check holds and the maps it's on (`Check::item`, `Check::maps`) are in
  `crates/oot-api/checks.lock`. After adding a check, or changing the item or
  the place of one, run `zootr api lock` and commit it.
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

## The gate

Run all of it before every commit. CI runs the same commands, and
`make ci` runs them all. `make help` lists every build, test, generator
and CI step the repo has.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings -D clippy::self_named_module_files
make clippy-release
cargo test --workspace --lib --bins --tests
make example
make doc-check
```

For changes under `app/`, also:

```sh
cd app
pnpm install
pnpm typecheck && pnpm lint && pnpm test
```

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

## Design

Bigger features start as a short design, agreed in an issue before the
code. Ask the game's data with `cargo run -p zootr-cli -- probe` before
writing a scratch test.

## Licence

A contribution comes in under the licence of the folder it lands in:
GPL-3.0 or later, except `ap/znx/` (MIT) and `crates/zbic/` (MIT, as
ruzstd's).
