//! NPC souls (NPC souls spec): with them shuffled, a person waits for
//! their soul, an item of our own in the pool. Who has one is a table
//! ([`crate::npcs`]). Each is made as a boss's soul is ([`crate::souls`]),
//! and shows its person's face ([`face`]) as a Poe's ghost ([`ghost`]). The
//! ghost and its icon are in the color of the pick that first shuffles it.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Texture};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::foreign::{Copied, STAND_IN};
use crate::gamedata;
use crate::keys::{KeyModes, SMALL};
use crate::known::ItemName;
use crate::made::Made;
use crate::npcs::{self, ACTORS, Npc};
use crate::paint::Color;
use crate::settings::{NewGame, NpcSouls};
use crate::souls;
use crate::text::{Copies, CopyLine, Says};

mod face;
mod ghost;

/// The color of the souls `since` is the first pick to shuffle.
fn color(since: NpcSouls) -> Color {
    match since {
        NpcSouls::Off | NpcSouls::Story => [177, 61, 205],
        NpcSouls::Quests => [43, 194, 202],
        NpcSouls::Games => [255, 168, 52],
        NpcSouls::Merchants => [43, 194, 97],
        NpcSouls::All => [225, 232, 245],
    }
}

/// The souls `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    npcs::waiting(new_game).map(|n| n.actor)
}

/// The souls `new_game` doesn't shuffle: each person is there without one.
pub fn unshuffled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let pick = new_game.npc_souls;
    let off = npcs::NPCS.iter().filter(move |n| !n.shuffled(pick));
    off.map(|n| n.actor)
}

/// The souls a seed writes: those it shuffles, and any among `items`, what
/// its checks give or show.
fn made(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName> {
    let pick = new_game.npc_souls;
    (npcs::NPCS.iter())
        .filter(|n| n.shuffled(pick) || items.contains(n.actor))
        .map(|n| *n.actor)
        .collect()
}

/// `npc`'s soul's model, made from the dump.
fn model(romfs: &Romfs, npc: &Npc) -> Result<ghost::Ghost> {
    let face = face::face(romfs, npc)?;
    ghost::ghost(romfs, face::number(npc), &face, color(npc.since))
}

/// `npc`'s soul's copy, showing `model`.
fn copied<'a>(npc: &'a Npc, model: &'a str) -> Copied<'a> {
    Copied {
        name: npc.actor,
        shows: STAND_IN,
        model: Some(model),
    }
}

/// `item`'s pack, if it's a person's soul, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName, modes: &KeyModes) -> Result<Option<ActorPack>> {
    let npc = npcs::woken_by(item);
    npc.map(|n| copied(n, &ghost::name(face::number(n))).pack(romfs, modes))
        .transpose()
}

/// Writes the model, icon, pack and rows of each of `items`.
fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    items: &[ItemName],
) -> Result<()> {
    let key = ActorPack::load(romfs, SMALL)?;
    if items.iter().any(|i| npcs::woken_by(i).is_some()) {
        ghost::write_shared(romfs, builder)?;
    }
    for npc in items.iter().filter_map(npcs::woken_by) {
        let model = model(romfs, npc)?.write(builder)?;
        copied(npc, &model).write(romfs, builder, tables, &key, &KeyModes::default())?;
        // Heaps as big as the person's for the model.
        tables.take(npc.actor, npc.shown, &[] as &[&str])?;
        souls::write_icon(romfs, builder, npc.actor, color(npc.since))?;
    }
    tables.plain_deal(items)
}

/// Every soul's model, as the seed writes it: its name and bytes.
fn own_models(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    (npcs::NPCS.iter())
        .map(|n| {
            let ghost = model(romfs, n)?;
            let (_, model, _) = ghost.files.into_iter().next().context("no model")?;
            Ok((ghost.name, model))
        })
        .collect()
}

/// Each of `items`, saved as a small key's copy is: its `IsGet`.
fn game_data(root: &mut Byml, items: &[ItemName]) -> Result<()> {
    gamedata::join_structs(root, SMALL, items)
}

/// The text each of `items` shows, in the small key's lines' places.
fn captions(items: &[ItemName]) -> Copies<'static> {
    let new = items.iter().filter_map(npcs::woken_by).flat_map(|n| {
        let lines = [
            n.english.to_owned(),
            format!("You got {}!", n.english),
            format!("It wakes {}.", n.wakes),
        ];
        CopyLine::get_text(n.actor, SMALL, lines.map(Says::Text))
    });
    Copies::of_items(new)
}

/// The soul `item`'s icon, decoded.
fn icon(romfs: &Romfs, item: &ItemName) -> Result<Texture> {
    let npc = npcs::woken_by(item).with_context(|| format!("{item} is no soul"))?;
    souls::spirit_icon(romfs, color(npc.since))
}

/// The people's souls.
pub static OURS: Made = Made {
    items: || ACTORS.map(|soul| *soul).to_vec(),
    in_seed: made,
    pack: copy_pack,
    write,
    game_data: Some(game_data),
    captions: Some(|_, items| captions(items)),
    icon: Some(icon),
    models: Some(own_models),
    looks: &[],
};

#[cfg(test)]
mod tests {
    use ounce_formats::Fields;

    use super::*;
    use crate::actors::MODEL;
    use crate::copies::MADE;
    use crate::game::dev_dump;
    use crate::known::{field, is_ours};
    use crate::made::made_pack;
    use crate::settings::{Setting, Settings};
    use crate::vocab::Item;

    fn game(pick: NpcSouls) -> NewGame {
        let settings = Settings::from([(Setting::NpcSouls, pick.into())]);
        NewGame::from_settings(&settings).unwrap()
    }

    /// A seed writes what it shuffles, and a soul a plando placed or
    /// another player's item shows.
    #[test]
    fn a_seed_writes_only_the_souls_it_has() {
        needs_names!();
        let off = game(NpcSouls::Off);
        assert!((OURS.in_seed)(&off, &[]).is_empty());
        let saria = *npcs::NPCS[0].actor;
        let placed = (OURS.in_seed)(&off, &[saria, ItemName::of("Item_Fake")]);
        assert_eq!(placed, [saria]);
        for (pick, souls) in [
            (NpcSouls::Story, 13),
            (NpcSouls::Quests, 32),
            (NpcSouls::Games, 39),
            (NpcSouls::Merchants, 51),
            (NpcSouls::All, 64),
        ] {
            let new_game = game(pick);
            assert_eq!((OURS.in_seed)(&new_game, &[saria]).len(), souls);
            assert_eq!(pooled(&new_game).count(), souls);
            assert_eq!(unshuffled(&new_game).count(), npcs::COUNT - souls);
        }
    }

    #[test]
    fn a_new_game_starts_with_a_soul_only_while_its_shuffled() {
        let Some(romfs) = dev_dump() else { return };
        let base = crate::pouch::Pouch::load(&romfs).unwrap();
        for (pick, held) in [(NpcSouls::Off, false), (NpcSouls::Story, true)] {
            let mut pouch = base.clone();
            crate::starter_bags::seed(&mut pouch, &game(pick));
            let mut start = crate::starting::Start::of(&[Item::SariaSoul]);
            start.settle(&pouch);
            assert_eq!(start.holds(Item::SariaSoul), held, "{pick:?}");
        }
    }

    #[test]
    fn every_soul_is_ours() {
        needs_names!();
        for soul in ACTORS {
            assert!(is_ours(soul) && soul.starts_with(MADE));
        }
    }

    /// A soul writes a pack the seed's own stand-ins read back, showing its
    /// person's face, and an icon. Every soul's is asked of a whole seed (the
    /// suite's `looks`).
    #[test]
    fn a_soul_writes_its_pack_model_and_icon() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-npc-souls");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let npc = &npcs::NPCS[0];
        write(&romfs, &mut builder, &mut tables, &[*npc.actor]).unwrap();
        builder.finish().unwrap();
        let pack = made_pack(&romfs, npc.actor, &KeyModes::default()).unwrap();
        let pack = pack.unwrap_or_else(|| panic!("no pack for {}", npc.actor));
        let path = crate::actors::path_of(&pack, MODEL).unwrap();
        let info = crate::actors::resolved(&pack, &path).unwrap();
        let shown = info.text(field::FMDB_NAME).unwrap();
        assert_eq!(*shown, ghost::name(face::number(npc)));
        for file in [
            crate::paths::model_path(shown),
            crate::paths::icon_path(npc.actor),
        ] {
            assert!(!crate::game::read_built(&romfs, &dir, &file).is_empty());
        }
    }
}
