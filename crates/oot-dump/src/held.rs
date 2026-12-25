//! What each check holds in the vanilla game, and the maps it's on. Only code
//! that needs `oot-api` can work it out, so `oot-api` builds from a table we
//! commit ([`CHECKS_LOCK`]), with a dump and without.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use anyhow::{Context, Error, Result, bail};

use crate::lock::{WRITTEN, lines, wrong};

/// The committed table, from the workspace's root.
pub const CHECKS_LOCK: &str = "crates/oot-api/checks.lock";

/// What one check holds, each name as [`hash`](crate::hash) makes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// `None` where the game has nothing Link can own.
    pub item: Option<u64>,
    pub maps: Vec<u64>,
}

/// What every check holds, by the check's hash. As text ([`fmt::Display`])
/// it's a line for each: that hash, its item's or `-`, then its maps'.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChecksLock(pub BTreeMap<u64, Held>);

impl ChecksLock {
    /// The one written as `text`. `wrong` gets each line that isn't one's.
    fn read(text: &str, wrong: impl FnMut(Error) -> Result<()>) -> Result<Self> {
        let mut lock = Self::default();
        let line = |line: &str| {
            let [check, item, ref maps @ ..] = line.split(' ').collect::<Vec<_>>()[..] else {
                bail!("not a check, its item and its maps");
            };
            let name = |hash| u64::from_str_radix(hash, 16);
            let held = Held {
                item: (item != "-").then(|| name(item)).transpose()?,
                maps: maps.iter().map(|map| name(map)).collect::<Result<_, _>>()?,
            };
            lock.0.insert(check.parse()?, held);
            Ok(())
        };
        lines(text, line, wrong)?;
        Ok(lock)
    }

    /// The one committed in the workspace at `root`. A build with a dump skips a
    /// line that can't be read ([`wrong`]).
    pub fn committed(root: &Path, dumped: bool) -> Result<Self> {
        let text = std::fs::read_to_string(root.join(CHECKS_LOCK)).context(CHECKS_LOCK)?;
        Self::read(&text, wrong(dumped)).context(CHECKS_LOCK)
    }
}

impl fmt::Display for ChecksLock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{WRITTEN}")?;
        for (check, Held { item, maps }) in &self.0 {
            match item {
                Some(item) => write!(f, "{check} {item:016x}")?,
                None => write!(f, "{check} -")?,
            }
            maps.iter().try_for_each(|map| write!(f, " {map:016x}"))?;
            writeln!(f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write_all;

    const LOCKED: &str = "\
# Written by `zootr api lock`. Never edit by hand.
7 - 00000000000000cd
12345678901234567890 00000000000000ab 00000000000000cd 00000000000000ef
";

    #[test]
    fn it_reads_back_as_it_was() {
        let ws = scratch::dir("held-lock");
        write_all(&ws, &[(CHECKS_LOCK, LOCKED)]);
        let lock = ChecksLock::committed(&ws, false).unwrap();
        assert_eq!(lock.to_string(), LOCKED);
        assert_eq!(lock.0[&7].item, None);
        assert_eq!(lock.0[&12345678901234567890].maps, [0xcd, 0xef]);
    }

    #[test]
    fn a_line_that_is_no_check_stops_only_a_build_with_no_dump() {
        for bad in ["<<<<<<< HEAD", "=======", "7", "7 fake", "fake - ab"] {
            let ws = scratch::dir("held-merge");
            write_all(&ws, &[(CHECKS_LOCK, &format!("{LOCKED}{bad}\n"))]);
            let err = ChecksLock::committed(&ws, false).unwrap_err();
            assert!(format!("{err:#}").contains(bad), "{err:#}");
            assert_eq!(
                ChecksLock::committed(&ws, true).unwrap().to_string(),
                LOCKED
            );
        }
    }
}
