# Deriving logic from the game

`zootr-derive` works out what each check needs from the game's own rooms:
collision, room masks, doors and switches. It writes the `*.derived.toml` files
in `crates/zootr-logic/data/`. Never edit one by hand. A hand file of the same
kind overrides it.

`zootr` below is `cargo run -q -p zootr-cli --`.

## Which source wins

- What the current process reads from the game wins over a rule or a hand entry
  written before it. When they disagree, trust the new process or raise the
  conflict in the pull request. Never bend the process to fit the old entry.
- Play and a guide's cited line are facts, and neither side overrides them.
  Where new output disagrees with one, play settles it.
- Old derived files and hand needs are a gauge to score against, never an input
  to a new step. Constants inside a tool are measured again, never inherited.

## Changing it

- A change that moves derived output is a pull request of its own that says what
  moved. `zootr logic benchmark` scores hand entries against derive.
- `make derive AREAS="deku-tree"` writes a place's files again.
- `make test-derive test-after-merge` runs the slow freshness tests. No pull
  request runs them in CI, so run them yourself.
- Commit derived files made on Linux. A few widths round 0.1 m apart on macOS,
  and Linux's numbers are the ones kept.
