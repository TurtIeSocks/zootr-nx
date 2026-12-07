//! The black screen rescue's GameData, which every seed adds for the hook
//! (`zootr_hook::rescue`): what it keeps of each map change, and a record
//! of the last rescue. Kept in the save, so a Continue keeps them too.

use anyhow::Result;
use ounce_formats::{Byml, EntryPoint, EventKind, Flowchart, Value};
use zootr_hook::rescue::{EVENT, TOLD};

use crate::flows::set;
use crate::gamedata;
use crate::known::{Name, field, map, scene};
use crate::return_start::{Models, TEXT};
use crate::rsdb;
use crate::steps::{BANC, arg};
use crate::text::{CopyLine, Says};

pub mod record;

/// The message once Link is back: its label and words.
const LINE: &str = "Rando_Rescued";
/// Link can't move after a rescue until the game restarts (the stuck
/// state outlives a return to the title), so the message asks for one.
const SAYS: &str = "Something went wrong there. Link was brought back.\nPlease restart the game before playing on,\nand report it: the app has the details.";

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
/// Where a rescue sends Link when the last good arrival won't do: an
/// exit's arrival in his age's start map, by the plain map change (a warp
/// song's landing hangs from a stuck arrival). Child, then adult, each the
/// map, the spot and the boot event, in the hook's order.
const STARTS: [(&str, [&Name; 3]); 2] = [
    (
        "Child",
        [
            map::KOKIRI_FOREST_CHILD,
            field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD,
            scene::SY_BANC_CHANGE_ARRIVE,
        ],
    ),
    (
        "Adult",
        [
            map::MARKET_ADULT,
            field::MARKET_ENTRANCE,
            scene::SY_BANC_CHANGE_ARRIVE,
        ],
    ),
];
/// Each start's String64s, after its age.
const START: [&str; 3] = ["StartBanc", "StartPos", "StartBootEvent"];
const COUNT: &str = "Count";
const CHILD: &str = "Child";

/// The spot of the last arrival that started, kept in the save: where
/// Try Again brings Link back (`retry`).
pub(crate) fn last_start_pos() -> String {
    named(STRINGS[4])
}

fn named(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// Add every entry the hook reads.
pub fn game_data(root: &mut Byml) -> Result<()> {
    gamedata::add_string64s(root, &STRINGS.map(named))?;
    let starts: Vec<_> = (STARTS.iter())
        .flat_map(|(age, names)| {
            (START.iter().zip(names))
                .map(move |(what, n)| (named(&format!("{age}{what}")), n.get()))
        })
        .collect();
    gamedata::add_valued_string64s(root, &starts)?;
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
        let starts: Vec<Vec<u32>> = (STARTS.iter())
            .map(|(age, _)| START.iter().map(|w| hash(&format!("{age}{w}"))).collect())
            .collect();
        assert_eq!(starts, hook::STARTS.map(Vec::from));
        assert_eq!(hash(COUNT), hook::COUNT);
        assert_eq!(hash(CHILD), hook::CHILD);
    }
}
