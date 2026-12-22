//! The card that tells a new file about Warp (N64): the game's own guide
//! card, lower left, as an item's get shows one. It takes a guide type
//! the game names and never uses, so no guide of the game's changes. The
//! hook asks for [`EVENT`] once Link is first in play and marks [`SHOWN`],
//! so a file sees the card once. The event skips the game's own "has
//! this guide shown" check, so No Tutorials leaves it on.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, EntryPoint, EventKind, Flowchart, Value, murmur3};
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};
use zootr_hook::start_card::{EVENT, SHOWN};

use crate::flows::{self, running, set};
use crate::known::{self, Name, field, flow};
use crate::rsdb;
use crate::steps::{BANC, arg};
use crate::text::{Copies, CopyLine, Says};

/// The guide type the card takes, by its number in the game's list.
const TYPE: (i32, &Name) = (10, field::SYSTEM_PLUS);
/// The guides' words, and the guide whose lines the card's copy: the
/// System menu's, on the same button.
const TEXT: &str = "LayoutMsg/ActionGuide_00";
const LIKE: &str = "Save";
const TITLE: &str = "Warp (N64)";
const SAYS: &str = "Stuck? Return to your start, or to the\nentrance of the dungeon you're in.";
const BUTTON: &str = "System Menu";

const OPEN: (&Name, &Name) = (
    field::UI_SYSTEM_ACTOR,
    flow::EVENT_TRIGGER_REQUEST_OPEN_ACTION_GUIDE,
);

/// Add [`EVENT`] to the map change flow: it only opens the card.
pub(crate) fn entry(romfs: &Romfs, flow: &mut Flowchart) -> Result<()> {
    let guides = flows::timeline(romfs, flow::ACTION_GUIDE)?;
    let at = *(running(&guides, OPEN).first()).context("the guides' flow opens no card")?;
    let open = flows::model(&guides, OPEN, at)?;
    let mut params = open.params.clone();
    set(
        &mut params,
        field::ACTION_GUIDE_TYPE,
        Value::Int(vec![TYPE.0]),
    )?;
    let (actor, action) = flow.action(&open.actor, open.name);
    let main = flow.push(EventKind::Action {
        next: None,
        actor,
        action,
        params,
    });
    flow.entry_points.push(EntryPoint {
        name: arg(EVENT),
        main: Some(main),
        vars: vec![],
    });
    Ok(())
}

/// [`EVENT`]'s event row: the map change's own.
pub(crate) fn event(events: &mut rsdb::Events) -> Result<()> {
    events.copy(&arg(EVENT), BANC)
}

/// The mark that this file has seen the card, kept in its save.
pub(crate) fn game_data(root: &mut Byml) -> Result<()> {
    crate::gamedata::add_bools(root, &[SHOWN.0.into()])
}

/// The card's words, in every language.
pub(crate) fn captions() -> Copies<'static> {
    let line = |before: &str, after: &str, says: &str| CopyLine {
        label: format!("{before}{}{after}", TYPE.1),
        sources: vec![format!("{before}{LIKE}{after}")],
        says: Says::Text(says.into()),
    };
    Copies {
        file: TEXT,
        new: vec![
            line("Title_", "", TITLE),
            line("Msg_", "", SAYS),
            line("Guide_", "_00", BUTTON),
        ],
    }
}

/// `table` with the card's row: its button, and the display a row with no
/// other gets, which is the card. Also how many rows it held before.
fn with_row(table: &[u8]) -> Result<(Vec<u8>, usize)> {
    let mut doc = BymlDoc::parse(table)?;
    let rows = (doc.root.as_mut_map()?)
        .get_mut(field::ACTION_GUIDE_SET_ARRAY.get())
        .context("no guides in the table")?
        .as_mut_array()?;
    let before = rows.len();
    let button = Byml::Array(vec![Byml::U32(murmur3(field::PLUS.get().as_bytes()))]);
    let row = [
        (field::OPERATION_BUTTON, button),
        (field::TYPE, Byml::U32(murmur3(TYPE.1.get().as_bytes()))),
    ];
    rows.push(Byml::Map(
        row.map(|(k, v)| (k.get().into(), v)).into_iter().collect(),
    ));
    Ok((doc.to_binary(), before))
}

/// Write the guides' table with the card's row, in the pack the game boots
/// from.
pub(crate) fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    for path in known::starting(romfs, known::BOOTUP)? {
        let rel = romfs.rel(&path)?;
        let sarc = Sarc::new(builder.read(&rel)?).with_context(|| format!("reading {rel}"))?;
        let (table, old) = table(&sarc).with_context(|| format!("no guide table in {rel}"))?;
        let (new, rows) = with_row(&old)?;
        // The table's heap grows with its rows. Grown by its bytes, the Mac
        // build ran out of it loading the table and crashed at the title.
        builder.scale(&table, rows, rows + 1)?;
        let mut packed = SarcWriter::from_sarc(&sarc).with_file(table, new);
        builder.write(&rel, &packed.to_binary())?;
    }
    Ok(())
}

/// The guides' table in the boot pack, by the key only it has.
fn table(pack: &Sarc) -> Option<(String, Vec<u8>)> {
    let key = field::ACTION_GUIDE_SET_ARRAY.get().as_bytes();
    (pack.files())
        .find(|f| memchr::memmem::find(f.data(), key).is_some())
        .and_then(|f| Some((f.name()?.to_owned(), f.data().to_vec())))
}

#[cfg(test)]
mod tests {
    use ounce_formats::Restbl;

    use super::*;
    use crate::game::dev_dump;

    #[test]
    fn the_card_takes_a_guide_the_game_never_shows() {
        let Some(romfs) = dev_dump() else { return };
        let path = &known::starting(&romfs, known::BOOTUP).unwrap()[0];
        let pack = romfs.read(&romfs.rel(path).unwrap()).unwrap();
        let pack = Sarc::new(pack).unwrap();
        let (_, old) = table(&pack).unwrap();
        let kinds = |data: &[u8]| -> Vec<Option<u32>> {
            let doc = BymlDoc::parse(data).unwrap();
            let rows = doc.root.as_map().unwrap()[field::ACTION_GUIDE_SET_ARRAY.get()].clone();
            let kind = |r: &Byml| match r.as_map().unwrap().get(field::TYPE.get()) {
                Some(Byml::U32(n)) => Some(*n),
                _ => None,
            };
            rows.as_array().unwrap().iter().map(kind).collect()
        };
        let ours = Some(murmur3(TYPE.1.get().as_bytes()));
        let (old, new) = (kinds(&old), kinds(&with_row(&old).unwrap().0));
        assert!(old.iter().any(Option::is_some), "no types read");
        assert!(!old.contains(&ours), "the game has a guide of this type");
        assert_eq!(new[..old.len()], old, "the game's guides stay");
        assert_eq!(new[old.len()..], [ours]);
    }

    #[test]
    fn the_tables_heap_grows_by_a_row() {
        let Some(romfs) = dev_dump() else { return };
        let path = &known::starting(&romfs, known::BOOTUP).unwrap()[0];
        let pack = Sarc::new(romfs.read(&romfs.rel(path).unwrap()).unwrap()).unwrap();
        let (name, old) = table(&pack).unwrap();
        let (_, rows) = with_row(&old).unwrap();
        let dir = scratch::dir("start-card");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        builder.finish().unwrap();
        let rel = romfs.restbl_rel().unwrap();
        let entry = |file: Vec<u8>| {
            let entry = Restbl::parse(&file).unwrap().get(&name);
            entry.unwrap() as usize
        };
        let was = entry(romfs.read(&rel).unwrap());
        let now = entry(crate::game::read_built(&romfs, &dir, &rel));
        assert!(now - was >= was / rows, "{was} -> {now} for {rows} rows");
    }
}
