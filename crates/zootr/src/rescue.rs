//! The black screen rescue's GameData, which every seed adds for the hook
//! (`zootr_hook::rescue`): what it keeps of each map change, and a record
//! of the last rescue. Kept in the save, so a Continue keeps them too.

use anyhow::Result;
use ounce_formats::Byml;

use crate::gamedata;

const PREFIX: &str = "Rando_Rescue_";
/// The String64s, in the hook's order: pending, last good, failed.
const STRINGS: [&str; 8] = [
    "PendingBanc",
    "PendingStartPos",
    "PendingBootEvent",
    "LastBanc",
    "LastStartPos",
    "LastBootEvent",
    "FailedBanc",
    "FailedStartPos",
];
const COUNT: &str = "Count";
const CHILD: &str = "Child";

fn named(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// Add every entry the hook reads.
pub fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::add_string64s(root, &STRINGS.map(named))?;
    gamedata::add_ints(root, &[named(COUNT)])?;
    gamedata::add_bools(root, &[named(CHILD)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::murmur3;
    use zootr_hook::rescue as hook;

    #[test]
    fn each_name_hashes_to_what_the_hook_reads() {
        let hash = |n: &str| murmur3(named(n).as_bytes());
        let strings: Vec<u32> = STRINGS.iter().map(|n| hash(n)).collect();
        let want: Vec<u32> = [&hook::PENDING[..], &hook::LAST, &hook::FAILED].concat();
        assert_eq!(strings, want);
        assert_eq!(hash(COUNT), hook::COUNT);
        assert_eq!(hash(CHILD), hook::CHILD);
    }
}
