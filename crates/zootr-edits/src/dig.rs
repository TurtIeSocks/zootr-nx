//! The prize in Dampe's dig. His flow only names the piece (#224 spawns
//! `item::OBJ_HEART_PIECE`), and his AI graph wakes the `HeartPiece` holder slot,
//! `item::OBJ_HEART_PIECE_DIGGING_HOLE`. That actor plays its dig animation, the rise out
//! of the soil and the fall back, on its model's `Root` bones. A moved
//! prize keeps the actor and lends it the prize's model, so the item rises
//! the way the piece does.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, Fields};
use ounce_romfs::{ModBuilder, Romfs, actor_path, pack_file};
use roead::sarc::{Sarc, SarcWriter};

use crate::actors::{COMPONENTS, MODEL, PARENT};
use crate::checks::{self, Drop};
use crate::gifts::GIFTS;
use crate::known::{ActorName, ItemName, actor, item};
use crate::made::Items;
use crate::progressive::Lines;
use crate::shows;

/// Dampe's flow, and the actor his dig shows.
const DAMPE: &ActorName = actor::NPC_HYLIA_DAMPE_001;
const PIECE: &ItemName = item::OBJ_HEART_PIECE_DIGGING_HOLE;

/// A model to lend: the reference an actor param names it by, and its
/// files, `$parent` chain included, as the item's pack stores them.
struct Model {
    reference: String,
    files: Vec<(String, Vec<u8>)>,
}

/// The model `item`'s own actor is drawn with.
fn model(romfs: &Romfs, item: &ItemName, items: &Items) -> Result<Model> {
    let pack = items.pack(romfs, item)?;
    let param = pack.param()?;
    let reference = param
        .get(COMPONENTS)
        .and_then(|c| c.text(MODEL))
        .with_context(|| format!("{item} has no model"))?
        .to_string();
    let files = pack.chain(&reference)?;
    let last = files.last().map(|(_, data)| Byml::from_binary(data));
    let ends = last.transpose()?;
    ensure!(
        ends.is_some_and(|doc| doc.as_map().is_ok_and(|m| !m.contains_key(PARENT))),
        "{item}'s pack lacks part of its model {reference}"
    );
    let files = (files.into_iter())
        .map(|(path, data)| (path, data.to_vec()))
        .collect();
    Ok(Model { reference, files })
}

/// The piece's own actor param, drawing `reference`.
fn lend(param: &[u8], reference: &str) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(param)?;
    let components = doc
        .root
        .as_mut_map()?
        .get_mut(COMPONENTS)
        .with_context(|| format!("{PIECE} has no {COMPONENTS}"))?;
    components
        .as_mut_map()?
        .insert(MODEL.get().into(), Byml::String(reference.into()));
    Ok(doc.to_binary())
}

/// Make the dig show what the prize this seed puts there gives Link, unless
/// it's the heart piece.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    drops: &HashMap<u64, Drop>,
    items: &Items,
) -> Result<()> {
    let gift = GIFTS
        .iter()
        .find(|g| g.flow == DAMPE.flow())
        .context("no gift for Dampe's dig")?;
    let dealt = checks::item_at(drops, gift.hash(), gift.item);
    if dealt == gift.item {
        return Ok(());
    }
    let model = model(romfs, shows::shown(dealt, Lines::of(items)), items)?;
    let rel = pack_file(PIECE);
    let raw = builder.read(&rel)?;
    let sarc = Sarc::new(&raw).with_context(|| format!("reading {rel}"))?;
    let path = actor_path(PIECE);
    let old = sarc
        .get_data(&path)
        .with_context(|| format!("{rel} has no {path}"))?;
    let new = lend(old, &model.reference)?;
    builder.resize(&path, old.len(), new.len())?;
    let mut packed = SarcWriter::from_sarc(&sarc);
    packed.add_file(&path, new);
    for (file, data) in model.files {
        // The game ships these, so each already has its RESTBL entry.
        builder.resize(&file, data.len(), data.len())?;
        packed.add_file(&file, data);
    }
    builder.write(&rel, &packed.to_binary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::item;
    use crate::settings::{NewGame, Setting, Words};

    const PRIZE: &ItemName = item::ARMOR_ADULT_GORON;

    /// The piece's pack as `write` leaves it for `prize`, and the files it
    /// wrote.
    fn written(romfs: &Romfs, prize: &ItemName, items: &Items) -> (Vec<u8>, Vec<String>) {
        let gift = GIFTS.iter().find(|g| g.flow == DAMPE.flow()).unwrap();
        let dir = scratch::dir(&format!("zootr-dig-{prize}"));
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(prize))]);
        write(romfs, &mut builder, &drops, items).unwrap();
        let files = builder.finish().unwrap();
        let data = crate::game::read_built(romfs, &dir, &pack_file(PIECE));
        (data, files)
    }

    fn components(sarc: &Sarc) -> Byml {
        let doc = BymlDoc::parse(sarc.get_data(&actor_path(PIECE)).unwrap()).unwrap();
        doc.root.as_map().unwrap()[COMPONENTS].clone()
    }

    #[test]
    fn the_piece_draws_the_prize_and_keeps_its_rise() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame::rings();
        let items = Items::new(&new_game, &[]);
        let (data, files) = written(&romfs, PRIZE, &items);
        assert_eq!(files, [pack_file(PIECE), romfs.restbl_rel().unwrap()]);
        let sarc = Sarc::new(&data).unwrap();
        let prize = model(&romfs, PRIZE, &items).unwrap();
        let raw = romfs.read(&pack_file(PIECE)).unwrap();
        let (mut now, mut vanilla) = (components(&sarc), components(&Sarc::new(&raw).unwrap()));
        let lent = now.as_mut_map().unwrap().remove(MODEL.get()).unwrap();
        assert_eq!(lent.as_string().unwrap(), prize.reference.as_str());
        // Only the model moved: the animation player and the rest stay.
        vanilla.as_mut_map().unwrap().remove(MODEL.get());
        assert_eq!(now, vanilla);
        for (file, bytes) in &prize.files {
            assert_eq!(sarc.get_data(file), Some(bytes.as_slice()), "{file}");
        }
    }

    /// A Longshot dealt here gives the Hookshot first.
    #[test]
    fn the_piece_draws_the_first_step_of_a_line() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::rings()
        };
        let items = Items::new(&new_game, &[]);
        let (data, _) = written(&romfs, item::LONGSHOT, &items);
        let drawn = components(&Sarc::new(&data).unwrap());
        let drawn = drawn.as_map().unwrap()[MODEL.get()].as_string().unwrap();
        let of = |item| model(&romfs, item, &items).unwrap().reference;
        assert_ne!(of(item::HOOKSHOT), of(item::LONGSHOT));
        assert_eq!(*drawn, of(item::HOOKSHOT));
    }

    #[test]
    fn every_item_in_the_pool_has_a_model_to_lend() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for check in crate::holders::roster::all(&romfs).unwrap() {
            model(&romfs, &check.item, &Items::new(&NewGame::rings(), &[])).unwrap();
        }
    }

    #[test]
    fn an_earlier_edit_of_the_pieces_pack_is_kept() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame::rings();
        let items = Items::new(&new_game, &[]);
        let gift = GIFTS.iter().find(|g| g.flow == DAMPE.flow()).unwrap();
        let dir = scratch::dir("zootr-dig-edited");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let rel = pack_file(PIECE);
        let raw = builder.read(&rel).unwrap();
        let mut edited = SarcWriter::from_sarc(&Sarc::new(&raw).unwrap());
        edited.add_file("FakeFolder/FakeFile", b"Fake".to_vec());
        builder.write(&rel, &edited.to_binary()).unwrap();
        let drops = HashMap::from([(gift.hash(), Drop::from(PRIZE))]);
        write(&romfs, &mut builder, &drops, &items).unwrap();
        builder.finish().unwrap();
        let data = crate::game::read_built(&romfs, &dir, &rel);
        let sarc = Sarc::new(&data).unwrap();
        assert!(
            sarc.get_data("FakeFolder/FakeFile").is_some(),
            "the earlier edit is gone"
        );
    }

    #[test]
    fn the_heart_piece_leaves_the_pack_alone() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-dig-vanilla");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(
            &romfs,
            &mut builder,
            &HashMap::new(),
            &Items::new(&NewGame::rings(), &[]),
        )
        .unwrap();
        assert_eq!(builder.finish().unwrap().len(), 1);
    }
}
