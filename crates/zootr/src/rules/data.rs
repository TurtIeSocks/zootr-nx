//! The logic data tree, read by the parser in `zootr-logic`: every
//! `*.toml` under its `data/`, built into the binary or read from disk the
//! same way, each entry keeping its [`Origin`]. Re-exported here so the
//! rule loaders take it by one path. The one test that checks every file
//! has a loader stays here, since it names the loaders.

pub use zootr_logic::data::{
    BUILT_IN, LOGIC_DIR, Lines, Origin, Placed, built_in, pairs, read, unparsed,
};
pub use zootr_logic::{debug_but_origin, placed};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The walk can't miss a file, so the one thing left to keep in step
    /// is that some loader reads each.
    #[test]
    fn every_file_is_read_by_a_loader() {
        let claimed = |p: &str| {
            super::super::files::HAND.contains(&p)
                || super::super::rooms::claims(p)
                // The crate above reads `nav`'s limits and ranges.
                || p == "player/limits.toml"
                || p == "player/arsenal.toml"
                // The damage model reads Link's attacks.
                || p == crate::damage::attacks::FILE
                || p == crate::damage::breaks::FILE
        };
        let stray: BTreeSet<&str> = (BUILT_IN.iter())
            .map(|(p, _)| *p)
            .filter(|p| !claimed(p))
            .collect();
        assert!(stray.is_empty(), "no loader reads {stray:?}");
    }
}
