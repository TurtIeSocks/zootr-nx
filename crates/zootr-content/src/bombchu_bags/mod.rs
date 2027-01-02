//! Bombchu Bags: with the `bombchus` setting at `bag`, three bags of our
//! own cap Bombchus at 20, 30 and 40, and Link holds none before the first.

mod look;
pub(crate) use look::LOOKS;
use look::own_model;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, Texture};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_path};

use crate::actors::{
    CopyFile, TABLE, Tables, clone_pack, component, doc, path_of, pouch_actor, raw, renamed,
    resolved, with_ref, write_clone,
};
use crate::copies;
use crate::gamedata;
use crate::known::{ItemName, field, item, ours};
use crate::made::{Made, own_rows};
pub use crate::progressive::BOMBCHU_BAGS as BAGS;
use crate::rsdb;
use crate::settings::{Bombchus, NewGame};

pub const SMALL: &ItemName = ours::name::BOMBCHU_BAG_SMALL;
pub const MEDIUM: &ItemName = ours::name::BOMBCHU_BAG_MEDIUM;
pub const LARGE: &ItemName = ours::name::BOMBCHU_BAG_LARGE;

/// The bomb bag each bag copies, by size.
const BOMB_BAGS: [&ItemName; 3] = [
    item::BOMB_BAG_SMALL,
    item::BOMB_BAG_MEDIUM,
    item::BOMB_BAG_LARGE,
];

/// Each bag with the bomb bag it copies, smallest first.
pub fn copies() -> [(ItemName, &'static ItemName); 3] {
    [0, 1, 2].map(|i| (*BAGS[i], BOMB_BAGS[i]))
}

/// The pouch slot a Bombchu Bag sets and Bombchus are capped by, as the
/// nut bags set `DekuNut`. The game names the save entry holding the bag
/// from it (`CurrentExpansionActor_` and the slot), as it does the six
/// slots it ships with.
pub const SLOT: &str = "Bombchu";

/// The saved entry naming the Bombchu Bag Link holds.
pub fn slot_entry() -> String {
    crate::pouch::Pouch::expansion_entry(SLOT)
}

/// A bag's expansion: the GameParameterTable component naming it, and
/// its fields.
const EXPANSION: &str = "ExpansionMaxNumActor";
const EXPANDS: &str = "Actor";
const SLOT_FIELD: &str = "GameData";

/// A pouch row's or param's list of actors, as each holds it: a list, or
/// one string of them joined by commas.
fn actors(value: &Byml) -> Result<Vec<String>> {
    match value {
        Byml::Array(a) => (a.iter()).map(|v| Ok(v.as_string()?.to_string())).collect(),
        Byml::String(s) => Ok(s.split(',').map(str::to_owned).collect()),
        _ => bail!("not a list of actors"),
    }
}

/// `actors` written back in the form `like` holds them.
fn actors_like(like: &Byml, actors: Vec<String>) -> Byml {
    match like {
        Byml::String(_) => Byml::String(actors.join(",").into()),
        _ => Byml::Array(actors.into_iter().map(|a| Byml::String(a.into())).collect()),
    }
}

/// `map` expands only `keep`'s actors in `key`, and stops filling
/// Bombchus with the bag: Bombchus leave the bomb bags, and a Bombchu Bag
/// holds nothing else.
fn expand_only(map: &mut BymlMap, key: &str, keep: impl Fn(&str) -> bool) -> Result<()> {
    let value = map.get(key).with_context(|| format!("no {key}"))?;
    let kept = actors(value).with_context(|| key.to_owned())?;
    let kept = kept.into_iter().filter(|a| keep(a)).collect();
    let value = actors_like(value, kept);
    map.insert(key.into(), value);
    map.remove(&**field::ACTOR_FULL_ONLY_IF_IS_GET_WHEN_GET_BAG);
    Ok(())
}

fn is_chu(actor: &str) -> bool {
    pouch_actor(item::BOMBCHU)
        .as_string()
        .is_ok_and(|chu| actor == chu.as_str())
}

/// A Bombchu Bag's pouch row or expansion: Bombchus alone, in their slot.
fn own(map: &mut BymlMap, list: &str, slot: &str) -> Result<()> {
    expand_only(map, list, is_chu)?;
    map.insert(slot.into(), Byml::String(SLOT.into()));
    Ok(())
}

/// `name`'s GameParameterTable and expansion, copied from `template`'s
/// and holding Bombchus alone.
fn expansion(template: &ActorPack, bag: &ItemName) -> Result<[CopyFile; 2]> {
    let table_like = path_of(template, TABLE)?;
    let table_doc = BymlDoc::parse(&raw(template, &table_like)?)?;
    let table = table_doc.root.as_map()?;
    let expansion_like = pack_path(&component(table, EXPANSION).context("no expansion")?);
    let expansion_at = renamed(&expansion_like, bag);
    let expansion_doc = BymlDoc::parse(&raw(template, &expansion_like)?)?;
    let mut expansion = resolved(template, &expansion_like)?;
    own(&mut expansion, EXPANDS, SLOT_FIELD)?;
    let table = with_ref(table, EXPANSION, &expansion_at)?;
    let table = CopyFile {
        path: renamed(&table_like, bag),
        doc: doc(table, &table_doc),
        like: table_like,
    };
    let expansion = CopyFile {
        path: expansion_at,
        doc: doc(expansion, &expansion_doc),
        like: expansion_like,
    };
    Ok([table, expansion])
}

/// `name`'s files over `template`'s pack: its own actor, model info
/// (showing `model`) and pouch content as a key ring's, and its own
/// expansion.
fn files(template: &ActorPack, bag: &ItemName, model: &str) -> Result<Vec<CopyFile>> {
    let mut files = copies::copied(template, bag, model)?;
    let [table, expansion] = expansion(template, bag)?;
    let actor = &mut files.first_mut().context("no actor")?.doc;
    *actor = doc(with_ref(actor.root.as_map()?, TABLE, &table.path)?, actor);
    files.extend([table, expansion]);
    Ok(files)
}

/// `item`'s pack if it's a Bombchu Bag, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName) -> Result<Option<ActorPack>> {
    let Some(at) = BAGS.iter().position(|b| *b == item) else {
        return Ok(None);
    };
    let template = ActorPack::load(romfs, BOMB_BAGS[at])?;
    clone_pack(&template, item, files(&template, item, &look::model(at))?).map(Some)
}

/// Writes each bag's painted icon to `out` as PNG, beside its bomb bag's.
pub fn preview(romfs: &Romfs, out: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    for (bag, like) in BAGS.iter().zip(BOMB_BAGS) {
        let plain = crate::paths::icon_path(like);
        let plain = ounce_formats::top_level(&romfs.read(&plain)?)?;
        let png = |name: &str, t| -> Result<()> {
            Ok(std::fs::write(
                out.join(format!("{name}.png")),
                crate::pictures::png(t)?,
            )?)
        };
        png(like.get(), &plain)?;
        png(bag.get(), &icon(romfs, bag)?)?;
    }
    Ok(())
}

/// Each bag's GameData: its `IsGet` and the rest of the bomb bag's entries,
/// its pouch count, and the saved slot naming the bag Link holds.
fn game_data(root: &mut Byml) -> Result<()> {
    for (bag, like) in BAGS.iter().zip(BOMB_BAGS) {
        gamedata::copy_item(root, like, bag)?;
    }
    gamedata::add_string64s(root, &[slot_entry()])?;
    let cap = format!("{}.{SLOT}", field::MAX_NUM_GAME_DATA);
    gamedata::copy_member(
        root,
        crate::saved::POUCH_CAPS.id(),
        field::DEKU_NUT.get(),
        SLOT,
        &cap,
    )
}

/// Each Bombchu Bag ([`write_bags`]), its icon, and its model: its bomb
/// bag's in the Bombchu's blue.
fn write(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    for at in 0..BAGS.len() {
        look::paint(romfs, builder, at)?;
        look::write_icon(romfs, builder, at)?;
    }
    write_bags(romfs, builder, tables)
}

/// Each Bombchu Bag's actor, its pouch row and the bomb bags it takes
/// Bombchus from, for `tables` to write.
fn write_bags(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    for (at, (bag, like)) in BAGS.iter().zip(BOMB_BAGS).enumerate() {
        let model = look::model(at);
        let template = ActorPack::load(romfs, like)?;
        write_clone(builder, &template, bag, files(&template, bag, &model)?)?;
        own_rows(tables, bag, like, &model)?;
    }
    let mut failed = None;
    let rows = tables.edit_pouch(|row| {
        let id = row.text(rsdb::ROW_ID).map(|s| s.to_string());
        let id = id.as_deref().unwrap_or_default();
        let list = &**field::EXPANSION_MAX_NUM_ACTOR;
        let done = if BAGS.iter().any(|b| b.get() == id) {
            own(row, list, field::MAX_NUM_GAME_DATA)
        } else if BOMB_BAGS.iter().any(|b| b.get() == id) {
            expand_only(row, list, |a| !is_chu(a))
        } else {
            return false;
        };
        if let Err(e) = done {
            failed.get_or_insert(e);
        }
        true
    })?;
    if let Some(e) = failed {
        return Err(e);
    }
    ensure!(rows == BAGS.len() + BOMB_BAGS.len(), "{rows} bag rows");
    for like in BOMB_BAGS {
        let template = ActorPack::load(romfs, like)?;
        let table = resolved(&template, &path_of(&template, TABLE)?)?;
        let at = pack_path(&component(&table, EXPANSION).context("no expansion")?);
        builder.edit_param(&[like.get()], &at, |param| {
            let mut doc = BymlDoc::parse(param)?;
            expand_only(doc.root.as_mut_map()?, EXPANDS, |a| !is_chu(a))?;
            Ok(doc.to_binary())
        })?;
    }
    Ok(())
}

/// The bag `item`'s icon, decoded.
fn icon(romfs: &Romfs, item: &ItemName) -> Result<Texture> {
    let at = BAGS.iter().position(|b| *b == item);
    look::painted_icon(
        romfs,
        at.with_context(|| format!("{item} is no Bombchu Bag"))?,
    )
}

/// The bags `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = ItemName> + use<> {
    let on = new_game.bombchus == Bombchus::Bag;
    BAGS.into_iter().copied().filter(move |_| on)
}

/// The three bags, where Bombchus come in one.
pub static OURS: Made = Made {
    items: || BAGS.map(|b| *b).to_vec(),
    in_seed: |new_game, _| match new_game.bombchus {
        Bombchus::Bag => BAGS.map(|b| *b).to_vec(),
        _ => Vec::new(),
    },
    pack: |romfs, item, _| copy_pack(romfs, item),
    write: |romfs, builder, tables, _| write(romfs, builder, tables),
    game_data: Some(|root, _| game_data(root)),
    captions: None,
    icon: Some(icon),
    models: Some(|romfs| Ok(vec![own_model(romfs)?])),
    looks: &[(&LOOKS[1], Some(2)), (&LOOKS[2], Some(3))],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copies::MADE;

    use crate::actors::POUCH_ACTOR_INFO;
    use ounce_romfs::pack_file;

    fn row<'a>(doc: &'a BymlDoc, id: &str) -> &'a BymlMap {
        let rows = doc.root.as_array().unwrap();
        let found = rows.iter().find(|r| crate::actors::row_id(r) == id);
        found.unwrap().as_map().unwrap()
    }

    fn listed(map: &BymlMap) -> Vec<String> {
        actors(&map[&**field::EXPANSION_MAX_NUM_ACTOR]).unwrap()
    }

    #[test]
    fn the_bags_hold_bombchus_alone_and_the_bomb_bags_let_them_go() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-chubags");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write_bags(&romfs, &mut builder, &mut tables).unwrap();
        tables.write(&mut builder).unwrap();
        builder.finish().unwrap();
        let read = |rel: &str| crate::game::read_built(&romfs, &dir, rel);
        let pouch = BymlDoc::parse(&read(POUCH_ACTOR_INFO)).unwrap();
        let chu = pouch_actor(item::BOMBCHU).as_string().unwrap().to_string();
        for (bag, like) in BAGS.iter().zip(BOMB_BAGS) {
            let own = row(&pouch, bag);
            assert_eq!(listed(own), std::slice::from_ref(&chu), "{bag}");
            let slot = own[&**field::MAX_NUM_GAME_DATA].as_string().unwrap();
            assert_eq!(slot.as_str(), SLOT);
            assert!(!own.contains_key(&**field::ACTOR_FULL_ONLY_IF_IS_GET_WHEN_GET_BAG));
            let bombs = listed(row(&pouch, like.get()));
            assert!(!bombs.is_empty() && !bombs.contains(&chu), "{like}");
            let pack = ActorPack::from_bytes(bag, read(&pack_file(bag))).unwrap();
            let table = resolved(&pack, &path_of(&pack, TABLE).unwrap()).unwrap();
            let at = pack_path(&component(&table, EXPANSION).unwrap());
            assert!(at.contains(bag.get()), "{at}");
            let expansion = resolved(&pack, &at).unwrap();
            assert_eq!(
                actors(&expansion[EXPANDS]).unwrap(),
                std::slice::from_ref(&chu)
            );
            let slot = expansion[SLOT_FIELD].as_string().unwrap();
            assert_eq!(slot.as_str(), SLOT);
            let pack = ActorPack::from_bytes(like, read(&pack_file(like))).unwrap();
            let table = resolved(&pack, &path_of(&pack, TABLE).unwrap()).unwrap();
            let at = pack_path(&component(&table, EXPANSION).unwrap());
            let expansion = resolved(&pack, &at).unwrap();
            let bombs = actors(&expansion[EXPANDS]).unwrap();
            assert!(!bombs.is_empty() && !bombs.contains(&chu), "{like}");
        }
    }

    #[test]
    fn a_stand_in_reads_the_bag_it_shows() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pack = copy_pack(&romfs, &ItemName::of(BAGS[1])).unwrap().unwrap();
        assert_eq!(pack.name, BAGS[1]);
        assert!(copy_pack(&romfs, item::BOMB_BAG_SMALL).unwrap().is_none());
    }

    #[test]
    fn the_save_keeps_which_bag_link_holds() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = gamedata::GameData::edited(&romfs, game_data).unwrap();
        assert_eq!(slot_entry(), crate::saved::BOMBCHU_BAG.name());
        let slot = crate::saved::BOMBCHU_BAG.id();
        assert_eq!(gd.kind(slot), Some("String64"));
        // The pouch count the hook asks whether Link holds a bag.
        let counts: std::collections::HashMap<u32, u32> = gd
            .members(crate::saved::POUCH_COUNTS.id())
            .unwrap()
            .into_iter()
            .collect();
        let mut seen = std::collections::HashSet::new();
        for bag in BAGS {
            let count = counts[&ounce_formats::murmur3(bag)];
            let inner = gd.members(count).unwrap();
            assert!(inner.iter().all(|&(_, v)| seen.insert(v)), "{bag}");
        }
    }

    #[test]
    fn each_bag_icon_is_its_bomb_bag_in_bombchu_colors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (at, like) in BOMB_BAGS.iter().enumerate() {
            let painted = icon(&romfs, BAGS[at]).unwrap();
            let path = crate::paths::icon_path(like);
            let plain = ounce_formats::top_level(&romfs.read(&path).unwrap()).unwrap();
            assert_eq!((painted.width, painted.height), (plain.width, plain.height));
            assert_ne!(painted.rgba, plain.rgba, "{like}");
        }
    }

    /// An entry that isn't a name was dropped, and the rest written back.
    #[test]
    fn a_list_of_something_other_than_actors_is_refused() {
        needs_names!();
        let listed = |value| {
            let mut map = BymlMap::from_iter([("FakeList".into(), value)]);
            expand_only(&mut map, "FakeList", |_| true)
        };
        let name = Byml::String("FakeBomb".into());
        assert!(listed(Byml::Array(vec![name.clone()])).is_ok());
        assert!(listed(Byml::Array(vec![name, Byml::I32(1)])).is_err());
        assert!(listed(Byml::I32(1)).is_err());
    }

    #[test]
    fn every_bag_is_ours_and_names_itself() {
        for (bag, name) in BAGS.iter().zip([SMALL, MEDIUM, LARGE]) {
            assert!(bag.starts_with(MADE), "{bag}");
            assert_eq!(name.get(), *bag);
        }
    }
}
