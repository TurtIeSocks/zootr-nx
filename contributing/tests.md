# Tests and CI

## What to run

Run format, clippy and the quick tests that cover your change, then push and
open the pull request. CI runs the rest. Say in the pull request what you ran
and what you didn't.

```sh
make fmt-check clippy
cargo test -p CRATE --lib -- module::
```

| You changed | Also run |
|---|---|
| Logic data or rules | `make test-logic`, then `cargo test -p zootr-cli --test suite -- worlds::` |
| `derive/`, `nav/` or a derived file | `make test-derive test-after-merge` (several minutes: only the nightly run does the first) |
| A command only developers have | `make clippy-release` |
| `examples/` or `oot-api`'s docs | `make example doc-check` |
| Anything under `app/` | `make app` |
| A name of the game's | `make guard`, which needs a dump |
| The Archipelago world's Python or its export | `make ap-export ap-test` |

- `make help` lists every target. `make ci` runs every check a pull request
  gets that needs no dump.
- Name the package a module is in. With another one the filter matches nothing
  and passes with no test run.
- Use `--lib --bins --tests`, never a bare `cargo test --workspace`: that runs
  the doctests too, which are very slow.

## With and without a dump

- With no dump, a test that needs the game returns early and passes. A green run
  then says nothing about what those tests check, so don't report it as if it
  did.
- CI's pull request jobs have no dump either. The tests that need one run on
  `main` after the merge. If you have a dump, run the ones for what you touched
  and say so. If you don't, say that.
- A worktree has an empty `dump/`. Link your dump into it, each file by itself
  and not the folder, or those tests skip there.

## Writing one

- A library crate's test sits in the file it tests and asks what that code
  returns, on a small input of its own or one file of the dump, in under a
  second. Never a seed, a mod, a logic world, an export or a loop over seeds.
- What only the whole can answer is a test in `crates/zootr-cli/tests/suite/`,
  over the seeds and worlds it already makes once.
- A test that needs the game skips without a dump. The nightly run fails on a
  library's test that takes over 1.2 seconds alone.

## What CI checks

- On a pull request Linux runs the tests, and macOS and Windows stop at clippy.
- A pull request that changes the hook patch carries the `patch` label. CI's
  Patch check fails without it, and fails with it when the patch didn't change.
  Only someone with write access can set it, so if you can't, say in the pull
  request that the patch changed.
- A logic change doesn't export the Archipelago world: that happens by itself
  after the merge. A change to the export or to the world's Python does.
