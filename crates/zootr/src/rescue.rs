//! The black screen rescue's GameData, which every seed adds for the hook
//! (`zootr_hook::rescue`): what it keeps of each map change, and a record
//! of the last rescue. Kept in the save, so a Continue keeps them too.

use anyhow::Result;
use ounce_formats::{Byml, EntryPoint, EventKind, Flowchart, Value};
use zootr_hook::rescue::{EVENT, TOLD};

use crate::flows::set;
use crate::gamedata;
use crate::known::field;
use crate::return_start::{Models, TEXT};
use crate::rsdb;
use crate::steps::{BANC, arg};
use crate::text::{CopyLine, Says};

/// The message once Link is back: its label and words.
const LINE: &str = "Rando_Rescued";
const SAYS: &str = "Something went wrong there. Link was brought back.\nPlease report it: the app has the details.";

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

/// Add the rescue's two entries to the map change flow: [`EVENT`] starts
/// at Return to Start's switch past its prompt (`go`), [`TOLD`] shows the
/// message.
pub(crate) fn entries(flow: &mut Flowchart, go: u16, models: &Models) -> Result<()> {
    let mut params = models.plain.params.clone();
    let id = format!("{}:{LINE}", *TEXT);
    set(&mut params, field::MESSAGE_ID, Value::String(vec![id]))?;
    set(&mut params, field::IS_CLOSE_DIALOG, Value::Bool(vec![true]))?;
    let (actor, action) = flow.action(&models.plain.actor, models.plain.name);
    let talk = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    for (name, main) in [(EVENT, go), (TOLD, talk)] {
        flow.entry_points.push(EntryPoint {
            name: arg(name),
            main: Some(main),
            vars: vec![],
        });
    }
    Ok(())
}

/// Each entry's event row: the map change's own.
pub(crate) fn events(events: &mut rsdb::Events) -> Result<()> {
    for name in [EVENT, TOLD] {
        events.copy(&arg(name), BANC)?;
    }
    Ok(())
}

/// The message, in the ocarina's message file beside Return to Start's.
pub(crate) fn caption() -> CopyLine {
    CopyLine {
        label: LINE.into(),
        sources: vec!["Talk_07".into()],
        says: Says::Text(SAYS.into()),
    }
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
