//! Our own copies of the game's actors: the prefix their names share, the
//! files a copy is written from, the lines its get reads, and what it sets
//! as it's found. Key colors, map copies, ammo, bags and the rest build on
//! these.

use anyhow::{Context, Result, ensure};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};
use zootr_hook::Credit;

use crate::actors::{
    ANIMATION, CopyFile, MODEL, POUCH, POUCH_ACTOR, Tables, actor_path, clone_pack, doc, path_of,
    pouch_actor, raw, renamed, resolved, shown_model, with_ref, write_clone,
};
use crate::known::{ItemName, Name, field, item};

/// How every item actor the seed makes begins, the dump's prefix and ours.
pub const MADE: &str = "Item_Rando_";

/// `name` with its class part `A` made `letter`, as long as `name`, as a
/// model's rename needs. None without a class part.
pub fn lettered(name: &str, letter: char) -> Option<String> {
    let mut parts: Vec<String> = name.split('_').map(str::to_owned).collect();
    let class = parts.iter().position(|p| p == "A")?;
    parts[class] = letter.to_string();
    Some(parts.join("_"))
}

/// The letter `name` holds in `host`'s class part, when `name` is `host`
/// [`lettered`]. Allocates nothing, for a check run on every actor.
pub fn letter_of(name: &str, host: &str) -> Option<char> {
    let (mut names, mut parts) = (name.split('_'), host.split('_'));
    let mut letter = None;
    loop {
        match (names.next(), parts.next()) {
            (None, None) => return letter,
            (Some(n), Some("A")) if letter.is_none() => {
                let mut chars = n.chars();
                letter = Some(chars.next().filter(|_| chars.next().is_none())?);
            }
            (Some(n), Some(p)) if n == p => {}
            _ => return None,
        }
    }
}

/// The items whose own actor has no get turn, each with the item whose
/// get turns that its get copy is built on: the sword's the Kokiri
/// Sword's, as the game's Kokiri Sword chest drops it, a quest item's the
/// Agony Stone's.
pub const UNTURNED: [(&ItemName, &ItemName); 10] = [
    (item::WEAPON_SWORD_MASTER, item::SWORD_KOKIRI),
    (item::MEDAL_FOREST, item::AGONY_STONE),
    (item::MEDAL_FIRE, item::AGONY_STONE),
    (item::MEDAL_WATER, item::AGONY_STONE),
    (item::MEDAL_SPIRIT, item::AGONY_STONE),
    (item::MEDAL_SHADOW, item::AGONY_STONE),
    (item::MEDAL_LIGHT, item::AGONY_STONE),
    (item::STONE_FOREST, item::AGONY_STONE),
    (item::STONE_FIRE, item::AGONY_STONE),
    (item::STONE_WATER, item::AGONY_STONE),
];
/// The get copy of `item`: the Master Sword's is `Item_Rando_SwordMaster`.
pub fn get_copy(item: &ItemName) -> ItemName {
    let rest = item.split_once('_').map_or(item.get(), |(_, rest)| rest);
    ItemName::of(&format!("{MADE}{}", rest.replace('_', "")))
}

/// What a chest dealt `item` drops: its get copy when its own actor has no
/// get turn, else the item.
pub fn chest_drop(item: &ItemName) -> ItemName {
    match UNTURNED.iter().any(|(u, _)| *u == item) {
        true => get_copy(item),
        false => *item,
    }
}

/// The item whose get copy `drop` is, else `drop`: [`chest_drop`] undone.
pub fn undropped(drop: &ItemName) -> &ItemName {
    let copied = |item: &&ItemName| get_copy(item) == *drop;
    match drop.starts_with(MADE) {
        true => (UNTURNED.iter().map(|(item, _)| *item).find(copied)).unwrap_or(drop),
        false => drop,
    }
}

/// `template`'s pack as an own copy named `item` showing `model`, as
/// [`copy`] writes it.
pub fn own_pack(template: &ActorPack, item: &ItemName, model: &str) -> Result<ActorPack> {
    own_pack_showing(template, item, &Shows::own(template, model))
}

/// [`own_pack`] showing `shows`.
pub fn own_pack_showing(template: &ActorPack, item: &ItemName, shows: &Shows) -> Result<ActorPack> {
    clone_pack(template, item, copied_showing(template, item, shows)?)
}

/// The model a copy shows: a model project and fmdb, and the actor whose
/// row's model facts (animations, bounds, heaps) the copy's row takes.
/// With `poses`, the copy plays that actor's pose archives too, posing
/// the model as its own actor does: the small key's would roll a silver
/// rupee 40° (#912).
pub struct Shows<'a> {
    pub like: &'a str,
    pub project: String,
    pub fmdb: String,
    pub poses: Option<&'a ActorPack>,
}

impl<'a> Shows<'a> {
    /// `model`, a model of its own named like `template`'s.
    pub fn own(template: &'a ActorPack, model: &str) -> Self {
        Self {
            like: &template.name,
            project: model.into(),
            fmdb: model.into(),
            poses: None,
        }
    }

    /// The model `actor` shows, as its own ModelInfo names it, posed as
    /// `actor` poses it.
    pub fn actor(actor: &'a ActorPack) -> Result<Self> {
        let model = shown_model(actor)?;
        let (project, fmdb) = model.with_context(|| format!("{} names no model", actor.name))?;
        Ok(Self {
            like: &actor.name,
            project,
            fmdb,
            poses: Some(actor),
        })
    }
}

/// The lines a copy's get reads, each under the copy's name.
pub const TEXT_PARTS: [&str; 3] = ["_Name", "_GetMessage", "_GetCaption"];

/// The label of `item`'s name line, the first of its [`TEXT_PARTS`].
pub fn label(item: &ItemName) -> String {
    format!("{item}{}", TEXT_PARTS[0])
}

/// The text file holding those lines.
pub const POUCH_TEXT: &str = "ActorMsg/PouchContent";

/// What a copy sets as it's found: a Bool true, an Int to a value, one
/// more on an Int, or a key ring's two.
#[derive(Clone, Debug, PartialEq)]
pub enum Sets {
    Bool(String),
    Int(String, i32),
    Add(String, i32),
    /// A key ring its dungeon's boss key is on: the small key counter to
    /// `keys`, and the boss key's Bool true.
    Ring {
        counter: String,
        keys: i32,
        boss: String,
    },
}

/// `sets` as the hook's table names it.
pub fn as_credits(sets: Vec<(ItemName, Sets)>) -> Vec<(ItemName, Credit)> {
    let hash = |name: &str| murmur3(name);
    // The counts credits set (keys, silver rupees) are small.
    let small = |n: i32| i16::try_from(n).expect("a credit's value fits in two bytes");
    let credit = |s: Sets| match s {
        Sets::Bool(name) => Credit::Bool(hash(&name)),
        Sets::Int(name, value) => Credit::Int(hash(&name), small(value)),
        Sets::Add(name, n) => Credit::Add(hash(&name), small(n)),
        // The hook knows the Bool beside each counter (`small_keys::boss`).
        Sets::Ring { counter, keys, .. } => Credit::Ring(hash(&counter), small(keys)),
    };
    (sets.into_iter())
        .map(|(item, s)| (item, credit(s)))
        .collect()
}

/// Whose name a copy answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswersTo {
    /// Its own: a ring, boss key, map or compass copy the hook credits.
    Itself,
    /// The template's, as the game's own key does.
    Template,
}

/// `template` copied as `name`, showing `model`, with its rows.
pub fn copy(
    builder: &mut ModBuilder,
    tables: &mut Tables,
    template: &ActorPack,
    name: &ItemName,
    model: &str,
    answers: AnswersTo,
) -> Result<()> {
    copy_showing(
        builder,
        tables,
        template,
        name,
        &Shows::own(template, model),
        answers,
    )
}

/// [`copy`] showing `shows`.
pub fn copy_showing(
    builder: &mut ModBuilder,
    tables: &mut Tables,
    template: &ActorPack,
    name: &ItemName,
    shows: &Shows,
    answers: AnswersTo,
) -> Result<()> {
    let files = match answers {
        AnswersTo::Itself => copied_showing(template, name, shows)?,
        AnswersTo::Template => pointed_showing(template, name, shows)?,
    };
    write_clone(builder, template, name, files)?;
    tables.copy_item(name, &ItemName::of(&template.name))?;
    if answers == AnswersTo::Itself {
        tables.name_itself(name)?;
    }
    tables.show_at(name, shows.like, &shows.project, &shows.fmdb)
}

/// `name`'s ActorParam and ModelInfo as `template`'s, the ModelInfo a file
/// of its own naming `model`, since packs sharing a file share whichever
/// loaded first.
pub fn pointed(template: &ActorPack, name: &str, model: &str) -> Result<[CopyFile; 2]> {
    pointed_at(template, name, model, model)
}

/// [`pointed`], naming `fmdb` in model project `project`.
pub fn pointed_at(
    template: &ActorPack,
    name: &str,
    project: &str,
    fmdb: &str,
) -> Result<[CopyFile; 2]> {
    let actor_like = actor_path(&template.name);
    let info = model_info(template, name, project, fmdb)?;
    let actor_doc = BymlDoc::parse(&raw(template, &actor_like)?)?;
    let actor = with_ref(actor_doc.root.as_map()?, MODEL, &info.path)?;
    let actor = CopyFile {
        path: actor_path(name),
        doc: doc(actor, &actor_doc),
        like: actor_like,
    };
    Ok([actor, info])
}

/// Names `fmdb` in model project `project` in the ModelInfo `info`.
pub fn name_model(info: &mut BymlMap, project: &str, fmdb: &str) {
    info.insert(field::FMDB_NAME.get().into(), Byml::String(fmdb.into()));
    info.insert(
        field::MODEL_PROJECT_NAME.get().into(),
        Byml::String(project.into()),
    );
}

/// `name`'s own ModelInfo: `template`'s, naming `fmdb` in model project
/// `project`.
pub fn model_info(template: &ActorPack, name: &str, project: &str, fmdb: &str) -> Result<CopyFile> {
    let info_like = path_of(template, MODEL)?;
    let info_doc = BymlDoc::parse(&raw(template, &info_like)?)?;
    let mut info = info_doc.root.as_map()?.clone();
    name_model(&mut info, project, fmdb);
    Ok(CopyFile {
        path: renamed(&info_like, name),
        doc: doc(info, &info_doc),
        like: info_like,
    })
}

/// [`pointed_at`] showing `shows`, and with its `poses`, an AnimationParam
/// of the copy's own: `template`'s, playing their archives. The actor
/// comes first.
fn pointed_showing(template: &ActorPack, name: &str, shows: &Shows) -> Result<Vec<CopyFile>> {
    let [mut actor, info] = pointed_at(template, name, &shows.project, &shows.fmdb)?;
    let Some(poses) = shows.poses else {
        return Ok(vec![actor, info]);
    };
    let anim_like = path_of(template, ANIMATION)?;
    let anim_at = renamed(&anim_like, name);
    let anim_doc = BymlDoc::parse(&raw(template, &anim_like)?)?;
    let mut anim = resolved(template, &anim_like)?;
    let theirs = resolved(poses, &path_of(poses, ANIMATION)?)?;
    let archives = (theirs.get(field::ANIMATION_RESOURCES.get()))
        .with_context(|| format!("{} plays no archives", poses.name))?;
    anim.insert(field::ANIMATION_RESOURCES.get().into(), archives.clone());
    let posed = with_ref(actor.doc.root.as_map()?, ANIMATION, &anim_at)?;
    actor.doc = doc(posed, &actor.doc);
    let anim = CopyFile {
        path: anim_at,
        doc: doc(anim, &anim_doc),
        like: anim_like,
    };
    Ok(vec![actor, info, anim])
}

/// A copy's files: `template`'s actor showing `model`, as [`pointed`], and
/// its own pouch content naming the copy. Left naming the template, the
/// pouch would hand over the game's key from any holder that resolves it.
pub fn copied(template: &ActorPack, name: &str, model: &str) -> Result<Vec<CopyFile>> {
    copied_showing(template, name, &Shows::own(template, model))
}

/// [`copied`] showing `shows`.
pub fn copied_showing(template: &ActorPack, name: &str, shows: &Shows) -> Result<Vec<CopyFile>> {
    let mut files = pointed_showing(template, name, shows)?;
    let pouch_like = path_of(template, POUCH)?;
    let pouch_at = renamed(&pouch_like, name);
    let pouch_doc = BymlDoc::parse(&raw(template, &pouch_like)?)?;
    let mut pouch = resolved(template, &pouch_like)?;
    pouch.insert(POUCH_ACTOR.get().into(), pouch_actor(name));
    let actor = &mut files[0].doc;
    *actor = doc(with_ref(actor.root.as_map()?, POUCH, &pouch_at)?, actor);
    files.push(CopyFile {
        path: pouch_at,
        doc: doc(pouch, &pouch_doc),
        like: pouch_like,
    });
    Ok(files)
}

/// The name of the actor a row of the pause menu's table is for.
pub fn row_name(actor: &BymlMap) -> Option<&str> {
    actor.text(field::ACTOR_SHORT)
}

/// Each slot's actor rows in `root`, the pause menu's table, on every page.
pub fn slot_rows(root: &mut Byml) -> Result<Vec<&mut Vec<Byml>>> {
    let pages = (root.as_mut_map()?.values_mut()).filter_map(|slots| match slots {
        Byml::Array(slots) => Some(slots),
        _ => None,
    });
    Ok(pages
        .flatten()
        .filter_map(
            |slot| match slot.as_mut_map().ok()?.get_mut(field::ACTOR.get()) {
                Some(Byml::Array(actors)) => Some(actors),
                _ => None,
            },
        )
        .collect())
}

/// The pause menu's table at `bytes` with a row for `name` beside
/// `beside`'s, after it or before, and like it: a slot shows only the
/// actors it lists. With `preview`, the row's menu model is that actor
/// (see [`write_preview`]) instead of `beside`'s.
pub fn with_menu_row(
    bytes: &[u8],
    beside: &str,
    name: &str,
    after: bool,
    preview: Option<&str>,
) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(bytes)?;
    let is_beside = |a: &Byml| a.as_map().ok().and_then(row_name) == Some(beside);
    let mut added = 0;
    for actors in slot_rows(&mut doc.root)? {
        let Some(at) = actors.iter().position(is_beside) else {
            continue;
        };
        let mut row = actors[at].as_map()?.clone();
        row.insert(field::ACTOR_SHORT.get().into(), Byml::String(name.into()));
        if let Some(preview) = preview {
            row.insert(
                field::POUCH_ACTOR_SHORT.get().into(),
                Byml::String(preview.into()),
            );
        }
        actors.insert(at + usize::from(after), Byml::Map(row));
        added += 1;
    }
    ensure!(added == 1, "{added} pause menu slots list {beside}");
    Ok(doc.to_binary())
}

/// The pause menu's model of a copy, `like`'s (a `Pouch_` actor) showing
/// `model`, written as actor `name` with its own actor rows, which name
/// the model too (without them the menu shows nothing). A row the copy borrows keeps naming the
/// original's model, so [`with_menu_row`] points it here.
pub fn write_preview(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    like: &Name,
    name: &str,
    model: &str,
) -> Result<()> {
    let template = ActorPack::load(romfs, like)?;
    let files = pointed_at(&template, name, model, model)?;
    crate::actors::write_clone(builder, &template, name, files)?;
    tables.copy(name, like.get())?;
    tables.name_itself(name)?;
    tables.show(name, like.get(), model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letter_of_reads_back_what_lettered_wrote() {
        let host = "FakeA_A_01_A";
        let copy = lettered(host, 'G').unwrap();
        assert_eq!(copy, "FakeA_G_01_A", "only the first class part");
        assert_eq!(letter_of(&copy, host), Some('G'));
        assert_eq!(letter_of(host, host), Some('A'));
        for other in [
            "FakeA_GG_01_A",
            "FakeA_G_02_A",
            "FakeA_G_01_G",
            "FakeA_G_01",
            "FakeA_G_01_A_X",
            "FakeA__01_A",
        ] {
            assert_eq!(letter_of(other, host), None, "{other}");
        }
        assert_eq!(letter_of("Fake_B_01", "Fake_C_01"), None, "no class part");
    }
}
