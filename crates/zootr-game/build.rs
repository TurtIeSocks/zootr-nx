//! Writes the game's names as consts, for `src/known`: see `oot_dump::known`.

fn main() -> anyhow::Result<()> {
    oot_dump::known::build()
}
