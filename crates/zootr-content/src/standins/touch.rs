//! How an item lying in the world is taken in a randomizer: by a touch, with
//! no press of A, and brought back by a hook or the Boomerang. Rupees, small
//! keys and tokens are in the game already. A stand-in borrows what its
//! template lacks ([`lend_to`]), and the few pickups of the game's own that
//! wait for A are edited where they are ([`write`]).

use std::collections::HashSet;

use anyhow::Result;
use ounce_formats::paths::stem;
use ounce_formats::{Byml, BymlDoc, BymlMap, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};
use roead::sarc::SarcWriter;

use crate::actors::{
    COMPONENTS, PHYSICS, POUCH, actor_path, bytes, component, component_path, components, doc,
    lend, path_of, raw, reference, resolved,
};
use crate::gamedata::GameData;
use crate::get_window;
use crate::known::{ItemName, Name, field, item};
use crate::saved;

/// A pickup taken by a touch, with its get window after.
pub const TOUCHED: &ItemName = item::OBJ_SHIELD_DEKU;
/// A placed pickup a hook brings back. Link walks through it.
const FETCHED: &ItemName = item::OBJ_ARROW_FIRE;
/// The components a placed pickup runs on.
const MIND: [&Name; 3] = [field::AI_INFO_REF, field::AS_REF, field::BLACKBOARD_REF];
/// The folders each borrowed part's files are in.
const SENDER_FILES: &[&str] = &["Component/AttentionSenderParam/", "Attention/ClientParam/"];
const LIFT_FILES: &[&str] = &["Component/LiftableParam/"];
pub const BODY_FILES: &[&str] = &["Component/Physics/", "Phive/"];
const MIND_FILES: &[&str] = &["AI/", "Component/Blackboard/"];
/// What a client that takes an item has in its name, and how the name starts
/// when Link needs no press for it.
const CATCH: &Name = field::ITEM_CATCH;
const UNASKED: &str = "Auto_";

/// One of the game's pickups that waits for A, and whose parts it takes.
pub struct Waits {
    pub item: &'static ItemName,
    /// The pickup whose take it gets.
    sender: &'static ItemName,
    /// Whether it gets [`FETCHED`]'s body: its own stood in Link's way, or
    /// felt no touch.
    body: bool,
    /// Whether it runs what the Heart Container does. With its own AI the
    /// Heart Piece was gone from its spot (played 2026-12-28).
    mind: bool,
}

const fn waits(
    item: &'static ItemName,
    sender: &'static ItemName,
    body: bool,
    mind: bool,
) -> Waits {
    Waits {
        item,
        sender,
        body,
        mind,
    }
}

/// Every pickup lying in the game's world that waits for A.
pub const WAIT: [Waits; 6] = [
    waits(item::OBJ_HEART_PIECE, TOUCHED, true, true),
    waits(item::OBJ_GERUDO_VALLEY_HEART_PIECE, TOUCHED, true, true),
    waits(item::OBJ_HEART_CONTAINER, TOUCHED, true, false),
    waits(item::OBJ_ARROW_FIRE, TOUCHED, false, false),
    waits(item::OBJ_BOTTLE_LETTER, TOUCHED, false, false),
    waits(item::OBJ_HEART_IN_WATER, item::OBJ_HEART, false, false),
];

/// The ammo a single piece of can lie loose. A chest's keeps its window, so
/// [`get_window::silent`] leaves them out.
const LOOSE: [&ItemName; 4] = [item::DEKU_NUT, item::DEKU_STICK, item::BOMB, item::BOMBCHU];

/// The default edits that have a new file count the get of every loose drop
/// as played: the first of each in a file holds Link still. It asks by its
/// own name or its pouch item's, so all junk is marked. Link still has none
/// of it.
pub fn played(romfs: &Romfs, gd: &GameData) -> Result<Vec<String>> {
    let junk = get_window::silent(romfs)?;
    let names: HashSet<u32> = (junk.iter().chain(LOOSE)).map(murmur3).collect();
    let gets = gd.members(saved::PLAYED_GETS.id())?;
    Ok((gets.into_iter())
        .filter(|(name, _)| names.contains(name))
        .map(|(_, played)| format!("#{played:08x}=true"))
        .collect())
}

/// The Heart Pieces two minigames hand over themselves, which never lie
/// around for Link to take: they stay as they are.
pub const HANDED: [&ItemName; 2] = [
    item::OBJ_HEART_PIECE_DIGGING_HOLE,
    item::OBJ_HEART_PIECE_MINI_GAME,
];

/// The actor two others are built on, whose param their packs hold too.
/// Whichever pack loads first serves its copy to all, so all get the edit.
const PARENT: &ItemName = item::OBJ_HEART_PIECE;
pub const BUILT_ON_IT: [&ItemName; 2] = [
    item::OBJ_GERUDO_VALLEY_HEART_PIECE,
    item::OBJ_HEART_PIECE_DIGGING_HOLE,
];

/// Whether Link takes `pack`'s pickup by a touch, `None` when nothing in it
/// lets him take it.
pub fn unasked(pack: &ActorPack) -> Result<Option<bool>> {
    let param = pack.param()?;
    let sender = component(&param, field::ATTENTION_SENDER_REF);
    let Some(sender) = sender.map(|r| pack.resolve(&r)).transpose()?.flatten() else {
        return Ok(None);
    };
    let Some(clients) = sender.get(field::CLIENT_LIST.get()) else {
        return Ok(None);
    };
    let mut takes = None;
    for client in clients.as_array()? {
        let name = stem(client.as_string()?);
        if name.contains(CATCH.get()) {
            takes = Some(takes == Some(true) || name.starts_with(UNASKED));
        }
    }
    Ok(takes)
}

/// Whether a hook or the Boomerang brings `pack`'s pickup back.
pub fn fetched(pack: &ActorPack) -> Result<bool> {
    Ok(has(&pack.param()?, field::LIFTABLE_REF))
}

/// Whether `param` names a component `key`: some name an empty one.
fn has(param: &BymlMap, key: &Name) -> bool {
    component(param, key).is_some_and(|r| !r.is_empty())
}

/// Lend `lender`'s component `key`, and its files under `folders`.
pub fn borrow(
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
    lender: &ActorPack,
    key: &Name,
    folders: &[&str],
) -> Result<()> {
    lend(writer, refs, key, lender)?;
    for file in lender.files() {
        let wanted = folders.iter().any(|f| file.starts_with(f));
        if wanted && writer.get_file(file.as_str()).is_none() {
            let data = raw(lender, &file)?;
            writer.add_file(file, data);
        }
    }
    Ok(())
}

/// Lend `refs`, a new actor's built on `template`, what it lacks to be taken
/// by a touch and fetched. Built on a pickup that waits for A, it gets all
/// that one does.
pub(super) fn lend_to(
    romfs: &Romfs,
    template: &ActorPack,
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
) -> Result<()> {
    match WAIT.iter().find(|w| *w.item == *template.name) {
        Some(waits) => waits.lend(romfs, template, writer, refs),
        None => lend_take(romfs, TOUCHED, template, writer, refs),
    }
}

impl Waits {
    /// Lend `refs` all that `pack`, this pickup's, lacks.
    fn lend(
        &self,
        romfs: &Romfs,
        pack: &ActorPack,
        writer: &mut SarcWriter,
        refs: &mut BymlMap,
    ) -> Result<()> {
        lend_take(romfs, self.sender, pack, writer, refs)?;
        if self.body {
            let body = ActorPack::load(romfs, FETCHED)?;
            borrow(writer, refs, &body, PHYSICS, BODY_FILES)?;
        }
        if self.mind {
            let mind = ActorPack::load(romfs, item::OBJ_HEART_CONTAINER)?;
            for key in MIND {
                borrow(writer, refs, &mind, key, MIND_FILES)?;
            }
        }
        Ok(())
    }
}

/// Lend `refs` a take by touch, from `sender`, and a hook's hold, where
/// `pack` lacks them.
pub fn lend_take(
    romfs: &Romfs,
    sender: &ItemName,
    pack: &ActorPack,
    writer: &mut SarcWriter,
    refs: &mut BymlMap,
) -> Result<()> {
    if unasked(pack)? == Some(false) {
        let sender = ActorPack::load(romfs, sender)?;
        let key = field::ATTENTION_SENDER_REF;
        borrow(writer, refs, &sender, key, SENDER_FILES)?;
    }
    if !fetched(pack)? {
        let lender = ActorPack::load(romfs, FETCHED)?;
        borrow(writer, refs, &lender, field::LIFTABLE_REF, LIFT_FILES)?;
    }
    Ok(())
}

/// What a pouch says for a touch to take its item, and to play its get when
/// Link can hold no more of it. Without the second, one he already has goes
/// with no window, and the Goron pot never learns it was taken (played
/// 2026-12-28).
pub const UNASKED_TAKE: [&Name; 2] = [field::DEFAULT_AUTO_GET, field::IS_PLAY_GET_EVENT_POUCH_MAX];

/// Have Link take `pouch`'s item without asking.
pub(super) fn take(pouch: &mut BymlMap) {
    for key in UNASKED_TAKE {
        pouch.insert(key.get().into(), Byml::Bool(true));
    }
}

/// Edit the game's own pickups that wait for A.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    for waits in &WAIT {
        edit(romfs, builder, waits)?;
    }
    let parent = actor_path(PARENT);
    let edited = raw(&builder.pack(PARENT)?, &parent)?;
    let vanilla = ActorPack::load(romfs, PARENT)?;
    let changed = changes(&vanilla, &edited)?;
    for child in BUILT_ON_IT {
        let pack = builder.pack(child)?;
        let mut writer = pack.writer();
        // What it had from the parent, it now names itself.
        let own = pack.param()?;
        param(builder, &pack, &mut writer, |refs| {
            for key in &changed {
                if !refs.contains_key(key.as_str()) {
                    let had = component(&own, key).unwrap_or_default();
                    refs.insert(key.as_str().into(), Byml::String(had.into()));
                }
            }
            Ok(())
        })?;
        writer.add_file(parent.clone(), edited.clone());
        builder.write(&pack_file(child), &writer.to_binary())?;
    }
    Ok(())
}

/// The components `edited`, `pack`'s ActorParam, names other than `pack` does.
fn changes(pack: &ActorPack, edited: &[u8]) -> Result<Vec<String>> {
    let old = components(&pack.param()?)?;
    let new = components(BymlDoc::parse(edited)?.root.as_map()?)?;
    let changed = new.iter().filter(|(key, r)| old.get(*key) != Some(r));
    Ok(changed.map(|(key, _)| key.to_string()).collect())
}

fn edit(romfs: &Romfs, builder: &mut ModBuilder, waits: &Waits) -> Result<()> {
    let name = waits.item;
    let pack = builder.pack(name)?;
    let mut writer = pack.writer();
    let mut lent = BymlMap::default();
    waits.lend(romfs, &pack, &mut writer, &mut lent)?;
    // A pouch content of its own: other packs hold the game's too.
    let theirs = path_of(&pack, POUCH)?;
    let mut pouch = resolved(&pack, &theirs)?;
    take(&mut pouch);
    let old = bytes(&pack, &theirs)?;
    let new = doc(pouch, &BymlDoc::parse(old)?).to_binary();
    let path = component_path(field::POUCH_CONTENT_PARAM, &format!("{name}_Touch"));
    builder.add_entry(&path, &theirs, old.len(), new.len())?;
    lent.insert(POUCH.get().into(), reference(&path));
    writer.add_file(path, new);

    param(builder, &pack, &mut writer, |refs| {
        refs.extend(lent);
        Ok(())
    })?;
    builder.write(&pack_file(name), &writer.to_binary())
}

/// Edit the components `pack`'s own ActorParam names.
pub fn param(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    writer: &mut SarcWriter,
    edit: impl FnOnce(&mut BymlMap) -> Result<()>,
) -> Result<()> {
    let at = actor_path(&pack.name);
    let old = bytes(pack, &at)?;
    let like = BymlDoc::parse(old)?;
    let mut actor = like.root.as_map()?.clone();
    let mut refs = components(&actor)?;
    edit(&mut refs)?;
    actor.insert(COMPONENTS.into(), Byml::Map(refs));
    let new = doc(actor, &like).to_binary();
    builder.resize(&at, old.len(), new.len())?;
    writer.add_file(at, new);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::game::dev_dump;
    use crate::gamedata::got_key;

    #[test]
    fn every_loose_drop_counts_as_played_and_nothing_as_had() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let edits = played(&romfs, &gd).unwrap();
        let gets: HashMap<_, _> = (gd.members(saved::PLAYED_GETS.id()).unwrap())
            .into_iter()
            .collect();
        let marked = |name: &ItemName| {
            let played = gets[&murmur3(name)];
            assert_eq!(gd.kind(played), Some("Bool"), "{name}");
            assert_ne!(played, got_key(name), "{name}");
            edits.contains(&format!("#{played:08x}=true"))
        };
        let junk = [
            item::OBJ_HEART,
            item::OBJ_RUPEE_BLUE,
            item::OBJ_MAGIC_JAR_SMALL,
            item::OBJ_ARROW_BUNDLE_SMALL,
            item::OBJ_DEKU_SEED,
            item::DEKU_SEED,
        ];
        for name in junk.into_iter().chain(LOOSE) {
            assert!(marked(name), "{name}");
        }
        for name in [item::OBJ_HEART_PIECE, item::HOOKSHOT] {
            assert!(!marked(name), "{name}");
        }
    }

    #[test]
    fn the_games_own_pickups_are_taken_by_a_touch_and_fetched() {
        let Some(romfs) = dev_dump() else { return };
        let load = |name: &ItemName| ActorPack::load(&romfs, name).unwrap();
        for waits in &WAIT {
            assert_eq!(unasked(&load(waits.item)).unwrap(), Some(false));
        }
        for lender in [TOUCHED, item::OBJ_HEART, item::OBJ_TOKEN_GOLD] {
            assert_eq!(unasked(&load(lender)).unwrap(), Some(true), "{lender}");
        }

        let dir = scratch::dir("zootr-touch");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        let body = component(&load(FETCHED).param().unwrap(), PHYSICS);
        for waits in &WAIT {
            let name = waits.item;
            let pack = builder.pack(name).unwrap();
            assert_eq!(unasked(&pack).unwrap(), Some(true), "{name}");
            assert!(fetched(&pack).unwrap(), "{name}");
            let pouch = resolved(&pack, &path_of(&pack, POUCH).unwrap()).unwrap();
            for key in UNASKED_TAKE {
                assert_eq!(pouch.get(key.get()), Some(&Byml::Bool(true)), "{name}");
            }
            if waits.body {
                let param = pack.param().unwrap();
                assert_eq!(component(&param, PHYSICS), body, "{name}");
            }
        }
        // The two handed over read as they did, whichever pack loads first.
        for name in HANDED {
            let now = components(&builder.pack(name).unwrap().param().unwrap()).unwrap();
            let mut was = components(&load(name).param().unwrap()).unwrap();
            for key in now.keys() {
                (was.entry(key.clone())).or_insert_with(|| Byml::String("".into()));
            }
            assert_eq!(now, was, "{name}");
        }
        let parent = actor_path(PARENT);
        let edited = raw(&builder.pack(PARENT).unwrap(), &parent).unwrap();
        for child in BUILT_ON_IT {
            assert_eq!(raw(&builder.pack(child).unwrap(), &parent).unwrap(), edited);
        }
    }
}
