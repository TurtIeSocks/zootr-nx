//! The black screen rescue's GameData, which every seed adds for the hook
//! (`zootr_hook::rescue`): what it keeps of each map change, and a record
//! of the last rescue. Kept in the save, so a Continue keeps them too.

use anyhow::Result;
use ounce_formats::{Byml, Flowchart, Value};
use zootr_hook::rescue::{self as hook, EVENT, TOLD};

use crate::gamedata;
use crate::known::{Name, field, map, scene};
use crate::ocarina::{Models, TEXT};
use crate::rsdb;
use crate::saved;
use crate::steps::{BANC, arg};
use crate::text::{CopyLine, Says};

pub mod record;

/// The message once Link is back: its label and words.
const LINE: &str = "Rando_Rescued";
/// Link can't move after a rescue until the game restarts (the stuck
/// state outlives a return to the title), so the message asks for one.
const SAYS: &str = "Something went wrong there. Link was brought back.\nPlease restart the game before playing on,\nand report it: the app has the details.";

/// Where a rescue sends Link when the last good arrival won't do: an
/// exit's arrival in his age's start map, by the plain map change (a warp
/// song's landing hangs from a stuck arrival). Child, then adult, each the
/// map, the spot and the boot event, as the hook's [`hook::STARTS`].
const STARTS: [[&Name; 3]; 2] = [
    [
        map::KOKIRI_FOREST_CHILD.name(),
        field::KOKIRI_FOREST_FRONT_OF_LOST_WOOD,
        scene::SY_BANC_CHANGE_ARRIVE.name(),
    ],
    [
        map::MARKET_ADULT.name(),
        field::MARKET_ENTRANCE,
        scene::SY_BANC_CHANGE_ARRIVE.name(),
    ],
];

/// Add every entry the hook reads.
pub fn game_data(root: &mut Byml) -> Result<()> {
    let kept = [&hook::PENDING[..], &hook::LAST, &hook::FAILED].concat();
    let kept: Vec<_> = kept.iter().map(|id| id.name().to_owned()).collect();
    gamedata::add_string64s(root, &kept)?;
    let starts: Vec<_> = (hook::STARTS.iter().flatten())
        .zip(STARTS.iter().flatten())
        .map(|(id, starts_as)| (id.name().to_owned(), starts_as.get()))
        .collect();
    gamedata::add_valued_string64s(root, &starts)?;
    gamedata::add_ints(root, &[saved::RESCUES.name().into()])?;
    gamedata::add_bools(root, &[saved::RESCUED_CHILD.name().into()])
}

/// Add the rescue's two entries to the map change flow: [`EVENT`] starts
/// at Return to Start's switch past its prompt (`go`), [`TOLD`] shows the
/// message.
pub(crate) fn entries(flow: &mut Flowchart, go: u16, models: &Models) -> Result<()> {
    let id = format!("{}:{LINE}", *TEXT);
    let talk = models.plain.push(
        flow,
        [
            (field::MESSAGE_ID, Value::String(vec![id])),
            (field::IS_CLOSE_DIALOG, Value::Bool(vec![true])),
        ],
        None,
    )?;
    for (name, main) in [(EVENT, go), (TOLD, talk)] {
        flow.add_entry(arg(name), main)?;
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
