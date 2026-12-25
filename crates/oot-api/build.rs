//! Writes the types this crate gives. How is `oot-dump`'s, which has tests.

fn main() -> anyhow::Result<()> {
    oot_dump::api::build()
}
