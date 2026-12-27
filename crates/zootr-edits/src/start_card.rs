//! The cards a seed adds to the game's guides: its own guide card, lower
//! left, as an item's get shows one. Each takes a guide type the game names
//! and never uses, so no guide of the game's changes. An event opens one
//! without the game's own "has this guide shown" check, so No Tutorials
//! leaves them on.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Flowchart, Value, murmur3};
use ounce_romfs::{ModBuilder, Romfs};
use roead::sarc::{Sarc, SarcWriter};
use zootr_hook::start_card::EVENT;

use crate::flows::{self, Model};
use crate::known::{self, ActorName, EntryName, Name, actor, entry, field, flow};
use crate::rsdb;
use crate::saved::WARP_CARD_SHOWN;
use crate::settings::NewGame;
use crate::statues::locked;
use crate::steps::{BANC, arg};
use crate::text::{Copies, CopyLine, Says};

pub struct Card {
    /// The guide type it takes, by its number in the game's list.
    kind: (i32, &'static Name),
    title: &'static str,
    says: &'static str,
    /// The event that opens it, in the map change flow.
    pub event: &'static [u8],
}

/// Tells a new file about Warp (N64). The hook asks for [`EVENT`] once Link
/// is first in play and marks [`WARP_CARD_SHOWN`], so a file sees it once.
const WARP: Card = Card {
    kind: (10, field::SYSTEM_PLUS),
    title: "Warp (N64)",
    says: "Stuck? Return to your start, or to the\nentrance of the dungeon you're in.",
    event: EVENT,
};

/// Tells Link that a statue's room keeps him in ([`locked`]). Not every
/// unused type draws: 40, `SheikahWarp`, opens and shows nothing (live,
/// 2026-12-27).
pub const MISSING_SOUL: Card = Card {
    kind: (9, field::SELECT_ITEM),
    title: "Missing Soul",
    says: "An enemy here is stone, so the way out\nstays shut. Leave with Warp (N64).",
    event: b"Rando_MissingSoulCard\0",
};

/// The guides' words, and the guide whose lines each card's copy: the
/// System menu's, whose button both warps are behind.
const TEXT: &str = "LayoutMsg/ActionGuide_00";
const LIKE: &str = "Save";
const BUTTON: &str = "System Menu";

const OPEN: (&ActorName, &EntryName) = (
    actor::UI_SYSTEM_ACTOR,
    entry::EVENT_TRIGGER_REQUEST_OPEN_ACTION_GUIDE,
);

/// The cards of a `new_game` that has Warp (N64).
pub(crate) fn cards(new_game: &NewGame) -> Vec<&'static Card> {
    let missing = locked::on(new_game).then_some(&MISSING_SOUL);
    [Some(&WARP), missing].into_iter().flatten().collect()
}

/// Add each card's event to the map change flow: it only opens the card.
pub(crate) fn entries(romfs: &Romfs, flow: &mut Flowchart, cards: &[&Card]) -> Result<()> {
    let guides = flows::timeline(romfs, flow::ACTION_GUIDE)?;
    let open = Model::first(&guides, OPEN)?;
    for card in cards {
        let kind = Value::Int(vec![card.kind.0]);
        let main = open.push(flow, [(field::ACTION_GUIDE_TYPE, kind)], None)?;
        flow.add_entry(arg(card.event), main)?;
    }
    Ok(())
}

/// Each card's event row: the map change's own.
pub(crate) fn events(events: &mut rsdb::Events, cards: &[&Card]) -> Result<()> {
    (cards.iter()).try_for_each(|card| events.copy(&arg(card.event), BANC))
}

/// The mark that this file has seen Warp (N64)'s card, kept in its save.
pub fn game_data(root: &mut Byml) -> Result<()> {
    crate::gamedata::add_bools(root, &[WARP_CARD_SHOWN.name().into()])
}

/// The cards' words, in every language.
pub(crate) fn captions(cards: &[&Card]) -> Copies<'static> {
    let line = |before: &str, card: &Card, after: &str, says: &str| CopyLine {
        label: format!("{before}{}{after}", card.kind.1),
        sources: vec![format!("{before}{LIKE}{after}")],
        says: Says::Text(says.into()),
    };
    let lines = |card: &&Card| {
        [
            line("Title_", card, "", card.title),
            line("Msg_", card, "", card.says),
            line("Guide_", card, "_00", BUTTON),
        ]
    };
    Copies {
        file: TEXT,
        new: cards.iter().flat_map(lines).collect(),
    }
}

/// `table` with a row for each card: its button, and the display a row with
/// no other gets, which is the card. Also how many rows it held before.
fn with_rows(table: &[u8], cards: &[&Card]) -> Result<(Vec<u8>, usize)> {
    let mut doc = BymlDoc::parse(table)?;
    let rows = (doc.root.as_mut_map()?)
        .get_mut(field::ACTION_GUIDE_SET_ARRAY.get())
        .context("no guides in the table")?
        .as_mut_array()?;
    let before = rows.len();
    for card in cards {
        let button = Byml::Array(vec![Byml::U32(murmur3(field::PLUS))]);
        let row = [
            (field::OPERATION_BUTTON, button),
            (field::TYPE, Byml::U32(murmur3(card.kind.1))),
        ];
        rows.push(Byml::from_iter(row.map(|(k, v)| (k.get(), v))));
    }
    Ok((doc.to_binary(), before))
}

/// Write the guides' table with the rows of `new_game`'s cards, in the pack
/// the game boots from.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, new_game: &NewGame) -> Result<()> {
    let cards = cards(new_game);
    let packs = romfs.files(known::BOOTUP)?;
    ensure!(!packs.is_empty(), "no boot pack to hold the cards");
    for rel in packs {
        let sarc = Sarc::new(builder.read(&rel)?).with_context(|| format!("reading {rel}"))?;
        let (table, old) = table(&sarc).with_context(|| format!("no guide table in {rel}"))?;
        let (new, rows) = with_rows(&old, &cards)?;
        // The table's heap grows with its rows. Grown by its bytes, the Mac
        // build ran out of it loading the table and crashed at the title.
        builder.scale(&table, rows, rows + cards.len())?;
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
    fn each_card_takes_a_guide_the_game_never_shows() {
        let Some(romfs) = dev_dump() else { return };
        let path = &romfs.files(known::BOOTUP).unwrap()[0];
        let pack = romfs.read(path).unwrap();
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
        let cards = [&WARP, &MISSING_SOUL];
        let ours = cards.map(|c| Some(murmur3(c.kind.1)));
        let (old, new) = (kinds(&old), kinds(&with_rows(&old, &cards).unwrap().0));
        assert!(old.iter().any(Option::is_some), "no types read");
        for kind in ours {
            assert!(!old.contains(&kind), "the game has a guide of this type");
        }
        assert_eq!(new[..old.len()], old, "the game's guides stay");
        assert_eq!(new[old.len()..], ours);
    }

    #[test]
    fn the_tables_heap_grows_by_a_row() {
        let Some(romfs) = dev_dump() else { return };
        let path = &romfs.files(known::BOOTUP).unwrap()[0];
        let pack = Sarc::new(romfs.read(path).unwrap()).unwrap();
        let (name, old) = table(&pack).unwrap();
        let (_, rows) = with_rows(&old, &[&WARP]).unwrap();
        let dir = scratch::dir("start-card");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder, &NewGame::default()).unwrap();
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
