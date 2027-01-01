# Crates: where code goes

[CONTRIBUTING.md](../CONTRIBUTING.md#repository-layout) says what each crate is
for. This is how they stack.

## The layers

Lowest first: `zootr-game`, `zootr-ids`, `zootr-logic`, `zootr-content`,
`zootr-cosmetics`, `zootr-patch`, `zootr-edits`, `zootr-seed`, `zootr-ap`,
`zootr-services`, then `zootr-derive`, `zootr-live`, `zootr-devtools` and the
clients (`zootr-cli`, the app, `zootr-mcp`).

- A crate uses the ones below it, never a later one: cargo refuses the circle.
  When code needs something above it, move what it needs down, or the code up.
  Never pass it round with a callback or a copy.
- A new module goes in the lowest crate that has what it needs.
- Names of our own things go low, lists of features go high. A low module that
  lists every feature is what ties crates in a circle.
- The clients are glue: read what was asked, call a crate, show the answer. What
  the app and the CLI both do is written once, in `zootr-services` or lower.

## Easy to get wrong

| Looking for | It's in |
|---|---|
| The `zootr` binary | `zootr-cli`. There is no `zootr` package, so `-p zootr` is an error |
| `probe` | `zootr-devtools` |
| `flagmap`, the rules, what holds each check, keys, goals | `zootr-logic` |
| `nav` | The half that works from the dump in `zootr-derive`, the half that drives Link in `zootr-live` |
| `ap` | The world, the room and the client in `zootr-ap`, the live half in `zootr-live` |
| Our own items, notices, texts and the menu | `zootr-content` |
| What a setting changes in the game | `zootr-edits` |
| Config, history, installs, turns, the save editor | `zootr-services` |

- `zootr-logic`'s `engine` knows nothing of this game.
- `zootr-seed` takes no config, history or turn.
- `ounce-formats` works on bytes and never opens a file. Opening a romfs, an
  actor pack or a mod folder is `ounce-romfs`.
- A test command names the package its module is in (`-p zootr-derive --lib --
  derive::`). With another package the filter matches nothing and passes with no
  test run.

## Files

- A code file over 1000 lines is split along a seam in its code, and each test
  moves with the code it tests. Never move a `mod tests` to its own file just to
  get under the limit. `make file-size` checks it.
- A module with files of its own is `name/mod.rs`, never `name.rs` beside
  `name/`. Clippy denies the other style.
- An import is one level deep: bring in the module, call through it.
  `use crate::holder_steps;` with `holder_steps::copy_in(..)`. Writing the whole
  path at the call, or importing the item so the call is a bare `copy_in(..)`,
  hides which module owns it. Imports already written move only in a PR whose
  change is the imports.
