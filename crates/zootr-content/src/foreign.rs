//! Copies that count as nothing: items for another player's world, in an
//! Archipelago seed, and ice traps. Each is a copy of the item it shows,
//! the way a key ring is a copy of the small key: its own name, the small
//! key's pouch content and row, and a plain deal, so the game stores it as
//! nothing Link can use and counts nothing.
//!
//! Link gets the check's flag and the get. Another player's names the item
//! and its player, and the app's client sends the item on. Another game's
//! item shows a model by its Archipelago class, one no item of ours uses,
//! tinted the way keys take their dungeon's color. A trap's get says
//! "FOOL!", and the hook freezes Link (`crate::ice_traps`).

use std::collections::BTreeSet;

use anyhow::Result;
use ounce_formats::{BymlDoc, set_param};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};

use crate::actors::{
    CopyFile, POUCH, POUCH_ACTOR, Tables, actor_path, doc, path_of, pouch_actor, raw, renamed,
    resolved, row, with_ref,
};
use crate::copies::{MADE, TEXT_PARTS, pointed};
use crate::ice_traps;
use crate::keys::{KeyModes, SMALL};
use crate::known::{ItemName, field, item};
use crate::made::{made_pack, write_copies};
use crate::paint::{Color, Host, Look};
use crate::text::{Copies, CopyLine, Says};

/// One copy, at any number of checks.
#[derive(Clone, Debug, PartialEq)]
pub struct Foreign {
    /// The copy's actor, from [`actor`] or `ice_traps`.
    pub actor: ItemName,
    /// The item it's a copy of: the item itself when it's ours.
    pub shows: ItemName,
    /// The model it shows instead of `shows`' own: its class's, when the
    /// item is another game's.
    pub model: Option<String>,
    pub owner: Owner,
}

/// Whom a copy is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Owner {
    /// Another player: the item as its game names it, the player, and
    /// whether Archipelago classes it progression.
    Player {
        item: String,
        player: String,
        progression: bool,
    },
    /// No one: an ice trap, named on a shelf by its disguise's name line,
    /// `label`, as `trick` says it.
    Trap {
        label: String,
        trick: ice_traps::Trick,
    },
}

/// The item another game's item is a copy of, showing its class's model:
/// one Link gets once, so it reads as a get of its own.
pub const STAND_IN: &ItemName = item::TOKEN_GERUDO;

/// The model another game's item shows: a Poe's spirit, a flame Link
/// never gets loose, its body tinted and its glow colored by the item's
/// class.
pub(crate) const CLASS_LOOK: Look = spirit("Obj_RandoAp_");

/// A Poe's spirit to tint, its copies named after `copy`.
pub(crate) const fn spirit(copy: &'static str) -> Look {
    Look {
        host: item::OBJ_SPIRIT_POE,
        material: Some(field::MT_BODY),
        kinds: &["Alb", "AO", "Emm", "Gn0", "Nrm", "Rgh"],
        others: &["{}_Body_Gn0"],
        copy,
        matte: false,
        glows: false,
        flat: false,
        shine: None,
    }
}
/// The spirit's glow colors, by their names' hashes: the flame's own, and
/// the lighter one round it. The flame's is purple until a Poe's color
/// animation sets it; a copy's is its class's.
const GLOW: u64 = ounce_formats::BASE_COLOR;
const GLOW_LIGHT: u64 = ounce_formats::MATERIAL_COLORS[1];

/// What Archipelago says another game's item is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Progression,
    Useful,
    Filler,
}

/// Reads Archipelago's word for a class. A trap reads as filler, as does a
/// class this version doesn't know.
impl From<&str> for Class {
    fn from(class: &str) -> Self {
        match class {
            "progression" => Self::Progression,
            "useful" => Self::Useful,
            _ => Self::Filler,
        }
    }
}

/// Each class's color, in the order of [`Class`], as Archipelago's text
/// client shows it: plum, slate blue and cyan.
const COLORS: [Color; 3] = [[221, 160, 221], [106, 90, 205], [0, 255, 255]];

/// The model another game's item of `class` shows.
pub fn class_model(class: Class) -> String {
    CLASS_LOOK.name(class as usize + 1)
}

/// The spirit's model glowing `color`: the flame in it, and the light
/// round it halfway to white, as a Poe's own colors are.
pub(crate) fn glowing(model: &[u8], color: Color) -> Result<Vec<u8>> {
    let linear = color.map(|c| (c as f32 / 255.0).powf(2.2));
    let light = linear.map(|c| (c + 1.0) / 2.0);
    let model = set_param(model, GLOW, [linear[0], linear[1], linear[2], 1.0])?;
    set_param(&model, GLOW_LIGHT, [light[0], light[1], light[2], 1.0])
}

/// Writes the spirit `name` in `color`, body and glow.
pub(crate) fn write_spirit(
    builder: &mut ModBuilder,
    host: &Host,
    name: &str,
    color: Color,
) -> Result<()> {
    host.write_as(builder, name, &glowing(&host.model, color)?, color, None)
}

/// What follows [`MADE`] in a copy's name.
const AP: &str = "Ap";

/// The `n`th copy's actor.
pub fn actor(n: usize) -> ItemName {
    ItemName::of(&format!("{MADE}{AP}{n:04}"))
}

/// Whether `item` is a copy for another player.
pub fn is_foreign(item: &ItemName) -> bool {
    item.strip_prefix(MADE)
        .is_some_and(|rest| rest.starts_with(AP))
}

/// Whether `item` is a copy this module writes: for another player, or an
/// ice trap.
pub fn is_copy(item: &ItemName) -> bool {
    is_foreign(item) || crate::ice_traps::is_trap(item)
}

/// The longest a player's or item's name reads in a get, past which it's
/// cut, so the window holds it.
const LONGEST: usize = 32;

/// `name` without control characters, cut to [`LONGEST`].
pub(crate) fn clean(name: &str) -> String {
    brief(name, LONGEST)
}

/// `text` without control characters, cut to `longest` characters.
pub fn brief(text: &str, longest: usize) -> String {
    let kept = printable(text);
    match kept.chars().count() > longest {
        true => format!("{}…", kept.chars().take(longest - 1).collect::<String>()),
        false => kept,
    }
}

/// `name` without control characters, which the game's text reads as
/// tags, or the spaces around it.
pub fn printable(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control()).collect();
    kept.trim().to_owned()
}

impl Foreign {
    /// What the item list and spoiler call it, `shown` naming the item it
    /// shows.
    pub fn name(&self, shown: impl FnOnce(&ItemName) -> String) -> String {
        match &self.owner {
            Owner::Player { item, player, .. } => format!("{} for {}", clean(item), clean(player)),
            Owner::Trap { .. } => format!("{} (as {})", ice_traps::NAME, shown(&self.shows)),
        }
    }

    /// Each of [`TEXT_PARTS`]' line. Another player's say the same in every
    /// language: AP's item and player names have no translations. A trap's
    /// name is its disguise's, as its trick says it, its get "FOOL!" and its caption a space: an
    /// empty one held the get open for good (live, 2026-11-18). The copy the
    /// room's traps give has nothing to hide, so its name, which the
    /// received notice shows, is the trap's own.
    fn lines(&self) -> [Says; 3] {
        match &self.owner {
            Owner::Player { item, player, .. } => {
                let (item, player) = (clean(item), clean(player));
                [
                    format!("{item} for {player}"),
                    format!("You found {item} for {player}!"),
                    format!("Archipelago sends it to {player}."),
                ]
                .map(Says::Text)
            }
            Owner::Trap { trick, .. } => [
                match self.actor == ice_traps::POOLED {
                    true => Says::Text(ice_traps::NAME.into()),
                    false => Says::Trick(*trick),
                },
                Says::Text(ice_traps::FOOL.into()),
                Says::Text(" ".into()),
            ],
        }
    }

    /// Where each of [`TEXT_PARTS`]' line is copied from: the small key's,
    /// and for a trap's name its disguise's first.
    fn sources(&self, part: &str) -> Vec<String> {
        let key = format!("{}{part}", SMALL.get());
        match &self.owner {
            Owner::Trap { label, .. } if part == TEXT_PARTS[0] => vec![label.clone(), key],
            _ => vec![key],
        }
    }
}

/// The name label of the item `item` passes for, when it's a trap in
/// disguise: what a shelf captions it as.
pub fn disguise<'a>(foreign: &'a [Foreign], item: &ItemName) -> Option<&'a str> {
    let trap = foreign
        .iter()
        .find(|f| f.actor == *item && f.actor != ice_traps::POOLED);
    match &trap?.owner {
        Owner::Trap { label, .. } => Some(label),
        Owner::Player { .. } => None,
    }
}

/// Every copy's get text, under its own name.
pub fn captions(foreign: &[Foreign]) -> Copies<'static> {
    let new = foreign.iter().flat_map(|f| {
        TEXT_PARTS
            .iter()
            .zip(f.lines())
            .map(|(part, says)| CopyLine {
                label: format!("{}{part}", f.actor),
                sources: f.sources(part),
                says,
            })
    });
    Copies::of_items(new)
}

/// The copy's pack, built from the dump, if `item` is one of `foreign`.
/// `modes` is the seed's, which a key copy it shows is built with.
pub fn pack(
    romfs: &Romfs,
    item: &ItemName,
    foreign: &[Foreign],
    modes: &KeyModes,
) -> Result<Option<ActorPack>> {
    let Some(f) = foreign.iter().find(|f| f.actor == *item) else {
        return Ok(None);
    };
    f.copied().pack(romfs, modes).map(Some)
}

/// What a copy is made of: its own name, the item it shows, and the model
/// it shows instead of that item's.
#[derive(Clone, Copy)]
pub(crate) struct Copied<'a> {
    pub(crate) name: &'a ItemName,
    pub(crate) shows: &'a ItemName,
    pub(crate) model: Option<&'a str>,
}

impl Copied<'_> {
    /// Its pack, built from the dump as [`Self::write`] writes it, save for
    /// what the seed had already changed in the item it shows.
    pub(crate) fn pack(&self, romfs: &Romfs, modes: &KeyModes) -> Result<ActorPack> {
        let key = ActorPack::load(romfs, SMALL)?;
        let shown = shown_pack(romfs, self.shows, modes, None)?;
        ActorPack::from_bytes(self.name, Built::new(*self, &key, shown)?.pack())
    }

    /// Writes its pack and [`Self::rows`]. `key` is the small key's pack.
    pub(crate) fn write(
        &self,
        romfs: &Romfs,
        builder: &mut ModBuilder,
        tables: &mut Tables,
        key: &ActorPack,
        modes: &KeyModes,
    ) -> Result<()> {
        let shown = shown_pack(romfs, self.shows, modes, Some(builder))?;
        Built::new(*self, key, shown)?.write(builder)?;
        self.rows(tables)
    }

    /// Its rows: the shown item's actor rows and the small key's pouch row,
    /// answering to its own name.
    fn rows(&self, tables: &mut Tables) -> Result<()> {
        tables.copy(self.name, self.shows)?;
        tables.copy_pouch(self.name, SMALL)?;
        tables.name_itself(self.name)?;
        if let Some(model) = self.model {
            // The shown item's animations, the spirit's bounds, and heaps
            // for the bigger of the two.
            let bounds = [field::MODEL_AABB_MAX, field::MODEL_AABB_MIN];
            tables.take(self.name, CLASS_LOOK.host, &bounds)?;
            tables.point(self.name, model)?;
        }
        Ok(())
    }
}

impl Foreign {
    fn copied(&self) -> Copied<'_> {
        Copied {
            name: &self.actor,
            shows: &self.shows,
            model: self.model.as_deref(),
        }
    }
}

/// Which pack a copy's new file is sized like in the RESTBL.
#[derive(Clone, Copy)]
enum Source {
    Key,
    Shown,
}

/// A copy's new file: its path, contents, and the file it's sized like.
struct NewFile {
    path: String,
    data: Vec<u8>,
    like: String,
    source: Source,
}

impl NewFile {
    fn new(path: String, doc: &BymlDoc, like: String, source: Source) -> Self {
        Self {
            path,
            data: doc.to_binary(),
            like,
            source,
        }
    }
}

/// One copy: the shown item's pack under the copy's name, giving the small
/// key's pouch content, which names the copy.
struct Built<'a> {
    copied: Copied<'a>,
    shown: ActorPack,
    key: &'a ActorPack,
    files: Vec<NewFile>,
}

/// The pack of the item a copy shows: the seed's own for one it makes, else
/// as `mod_pack` has it so far, or the game's. A seed rewrites some items'
/// own actors before it writes the copies ([`crate::starter_bags`] gives each
/// Small bag the get its Medium one has), and a copy built from the game's
/// pack of one loses what the seed gave it: it's held up with nothing turning.
fn shown_pack(
    romfs: &Romfs,
    item: &ItemName,
    modes: &KeyModes,
    mod_pack: Option<&ModBuilder>,
) -> Result<ActorPack> {
    if let Some(made) = made_pack(romfs, item, modes)? {
        return Ok(made);
    }
    match mod_pack {
        Some(built) => built.pack(item.get()),
        None => ActorPack::load(romfs, item),
    }
}

impl<'a> Built<'a> {
    /// `key` is the small key's pack, loaded once for every copy. `shown` is
    /// the item it shows, as [`shown_pack`] reads it.
    fn new(copied: Copied<'a>, key: &'a ActorPack, shown: ActorPack) -> Result<Self> {
        let name = copied.name;
        let pouch_like = path_of(key, POUCH)?;
        let pouch_at = renamed(&pouch_like, name);
        let pouch_doc = BymlDoc::parse(&raw(key, &pouch_like)?)?;
        let mut pouch = resolved(key, &pouch_like)?;
        pouch.insert(POUCH_ACTOR.get().into(), pouch_actor(name));
        let actor_like = actor_path(&shown.name);
        let (actor_doc, info) = match copied.model {
            Some(model) => {
                let [actor, info] = pointed(&shown, name, model)?;
                (actor.doc, Some(info))
            }
            None => (BymlDoc::parse(&raw(&shown, &actor_like)?)?, None),
        };
        let actor = with_ref(actor_doc.root.as_map()?, POUCH, &pouch_at)?;
        let mut files = vec![
            NewFile::new(
                actor_path(name),
                &doc(actor, &actor_doc),
                actor_like,
                Source::Shown,
            ),
            NewFile::new(pouch_at, &doc(pouch, &pouch_doc), pouch_like, Source::Key),
        ];
        let shown_file = |f: CopyFile| NewFile::new(f.path, &f.doc, f.like, Source::Shown);
        files.extend(info.map(shown_file));
        Ok(Self {
            copied,
            shown,
            key,
            files,
        })
    }

    /// The pack a new file's `like` comes from.
    fn like_pack(&self, source: Source) -> &ActorPack {
        match source {
            Source::Key => self.key,
            Source::Shown => &self.shown,
        }
    }

    /// The shown item's files but its actor, which the copy's own takes the
    /// place of, then the copy's. The game keeps the copy of a file that
    /// loads first, and a seed changes some items' actors (an ocarina's).
    fn pack(&self) -> Vec<u8> {
        let mut writer = self.shown.writer();
        writer.remove_file(actor_path(&self.shown.name).as_str());
        for f in &self.files {
            writer.add_file(f.path.clone(), f.data.clone());
        }
        writer.to_binary()
    }

    fn write(&self, builder: &mut ModBuilder) -> Result<()> {
        for f in &self.files {
            let like_size = raw(self.like_pack(f.source), &f.like)?.len();
            builder.add_entry(&f.path, &f.like, like_size, f.data.len())?;
        }
        builder.add(
            &pack_file(self.copied.name),
            &self.pack(),
            &pack_file(&self.shown.name),
        )
    }
}

/// The rows of each copy whose shown item has one.
pub(crate) fn rows(tables: &mut Tables, foreign: &[Foreign]) -> Result<()> {
    for f in foreign {
        if row(&tables.actor, &f.shows).is_ok() {
            f.copied().rows(tables)?;
        }
    }
    Ok(())
}

/// Writes each copy and its rows: the shown item's actor rows, the small
/// key's pouch row with a plain deal, answering to its own name. With
/// another game's items, each class's model too.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    foreign: &[Foreign],
    modes: &KeyModes,
) -> Result<()> {
    // A seed without copies needs nothing, not even the small key's pack.
    if foreign.is_empty() {
        return Ok(());
    }
    if foreign.iter().any(|f| f.model.is_some()) {
        let host = Host::read(romfs, &CLASS_LOOK)?;
        for (n, color) in COLORS.iter().enumerate() {
            write_spirit(builder, &host, &CLASS_LOOK.name(n + 1), *color)?;
        }
    }
    // Another slot's settings deal copies this seed's may not.
    let shown: BTreeSet<ItemName> = foreign.iter().map(|f| f.shows).collect();
    let unmade: Vec<_> = (shown.into_iter())
        .filter(|item| row(&tables.actor, item).is_err())
        .collect();
    write_copies(romfs, builder, tables, &unmade, modes)?;
    let key = ActorPack::load(romfs, SMALL)?;
    for f in foreign {
        f.copied().write(romfs, builder, tables, &key, modes)?;
    }
    let names: Vec<_> = foreign.iter().map(|f| ItemName::of(&f.actor)).collect();
    tables.plain_deal(&names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::PLAIN_DEAL;
    use crate::copies::POUCH_TEXT;
    use crate::dungeon::Dungeon;
    use crate::game::dev_dump;
    use crate::held;
    use crate::held::fixture::{held_up, turns};
    use crate::key_tints;
    use crate::known::{field, item};
    use crate::names::name_label;
    use crate::paths::model_path;
    use crate::settings::{NewGame, Setting, Words};
    use crate::starter_bags;
    use ounce_formats::{Msbt, Part};
    use roead::sarc::Sarc;
    use zootr_ids::grid::BOTH_OCARINAS;

    fn hookshot_for(player: &str) -> Foreign {
        Foreign {
            actor: actor(1),
            shows: *item::HOOKSHOT,
            model: None,
            owner: Owner::Player {
                item: "Hookshot".into(),
                player: player.into(),
                progression: true,
            },
        }
    }

    #[test]
    fn a_class_look_s_copies_fit_the_host() {
        if crate::game::no_names() {
            return;
        }
        assert_eq!(CLASS_LOOK.name(1).len(), CLASS_LOOK.host.get().len());
    }

    #[test]
    fn each_class_shows_its_own_copy_and_a_trap_or_new_class_filler_s() {
        let model = |class: &str| class_model(class.into());
        let [progression, useful, filler] = [1, 2, 3].map(|n| CLASS_LOOK.name(n));
        assert_eq!(model("progression"), progression);
        assert_eq!(model("useful"), useful);
        assert_eq!(model("filler"), filler);
        assert_eq!(model("trap"), filler);
        assert_eq!(model("a class from a later Archipelago"), filler);
    }

    #[test]
    fn a_class_copy_shows_its_tinted_model_and_every_class_s_is_written() {
        let Some(romfs) = dev_dump() else { return };
        let mut copy = hookshot_for("Player2");
        copy.model = Some(class_model(Class::Useful));
        let foreign = [copy];
        let dir = scratch::dir("zootr-foreign-class");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(
            &romfs,
            &mut builder,
            &mut tables,
            &foreign,
            &KeyModes::default(),
        )
        .unwrap();
        builder.finish().unwrap();
        let painted: Vec<bool> = (1..=COLORS.len())
            .map(|n| {
                dir.join("romfs")
                    .join(model_path(&CLASS_LOOK.name(n)))
                    .exists()
            })
            .collect();
        assert_eq!(painted, [true; 3]);

        let built = pack(
            &romfs,
            &ItemName::of(&foreign[0].actor),
            &foreign,
            &KeyModes::default(),
        )
        .unwrap()
        .unwrap();
        let info = path_of(&built, crate::actors::MODEL).unwrap();
        let info = resolved(&built, &info).unwrap();
        let shows = info.get(field::FMDB_NAME.get()).unwrap();
        assert_eq!(shows.as_string().unwrap(), &CLASS_LOOK.name(2));
        let row = row(&tables.actor, &foreign[0].actor).unwrap();
        let shows = row.get(field::FMDB_NAME.get()).unwrap();
        assert_eq!(shows.as_string().unwrap(), &CLASS_LOOK.name(2));
    }

    #[test]
    fn a_name_loses_control_characters_and_is_cut_to_fit() {
        assert_eq!(
            hookshot_for("Player\n2").name(ItemName::to_string),
            "Hookshot for Player2"
        );
        let long = "x".repeat(40);
        let cut = format!("{}…", "x".repeat(LONGEST - 1));
        assert_eq!(
            hookshot_for(&long).name(ItemName::to_string),
            format!("Hookshot for {cut}")
        );
    }

    #[test]
    fn a_copy_is_told_by_its_name() {
        assert!(is_foreign(&actor(12)) && !is_foreign(item::HOOKSHOT));
    }

    #[test]
    fn a_copy_shows_its_item_gives_nothing_and_answers_to_itself() {
        let Some(romfs) = dev_dump() else { return };
        let foreign = [hookshot_for("Player2")];
        let dir = scratch::dir("zootr-foreign");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        write(
            &romfs,
            &mut builder,
            &mut tables,
            &foreign,
            &KeyModes::default(),
        )
        .unwrap();
        builder.finish().unwrap();
        let copy = &ItemName::of(&foreign[0].actor);

        let rel = pack_file(copy);
        let bytes = crate::game::read_built(&romfs, &dir, &rel);
        let written = ActorPack::from_bytes(copy, bytes.to_vec()).unwrap();
        let built = pack(&romfs, copy, &foreign, &KeyModes::default())
            .unwrap()
            .unwrap();
        assert_eq!(built.files(), written.files());
        // The shown item's model, the small key's pouch content naming the copy.
        let shown = ActorPack::load(&romfs, item::HOOKSHOT).unwrap();
        let model = |p: &ActorPack| path_of(p, crate::actors::MODEL).unwrap();
        assert_eq!(model(&built), model(&shown));
        let pouch = resolved(&built, &path_of(&built, POUCH).unwrap()).unwrap();
        assert_eq!(pouch.get(POUCH_ACTOR.get()), Some(&pouch_actor(copy)));

        let deal = row(&tables.pouch, copy).unwrap();
        let deal = deal.get(field::POUCH_SPECIAL_DEAL.get()).unwrap();
        assert_eq!(deal.as_string().unwrap(), PLAIN_DEAL);
        let actor = row(&tables.actor, copy).unwrap();
        let called = actor.get(field::ACTOR_NAME.get()).unwrap();
        assert_eq!(called.as_string().unwrap(), copy.get());
    }

    /// The seed gives each Small bag the get its Medium one has
    /// ([`crate::starter_bags`]). A copy built from the game's pack of the
    /// Small one had none of it, so a chest dealt a trap disguised as the nut
    /// bag held the bag up, still.
    #[test]
    fn a_copy_takes_the_get_the_seed_gave_the_item_it_shows() {
        let Some(romfs) = dev_dump() else { return };
        let new_game = NewGame {
            on: Words::of([Setting::ShuffleNutBag]),
            ..Default::default()
        };
        let trap = Foreign {
            actor: ItemName::of(&ice_traps::DISGUISED[0]),
            shows: *item::NUT_BAG_SMALL,
            model: None,
            owner: Owner::Trap {
                label: name_label(&romfs, item::NUT_BAG_SMALL).unwrap().unwrap(),
                trick: ice_traps::Trick::PLAIN,
            },
        };
        let dir = scratch::dir("zootr-foreign-bag-get");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        starter_bags::write(&romfs, &new_game, &mut builder, &mut tables).unwrap();
        write(
            &romfs,
            &mut builder,
            &mut tables,
            &[trap],
            &KeyModes::default(),
        )
        .unwrap();
        let read = |rel: &str| builder.read(rel).ok();
        let small = ActorPack::load(&romfs, item::NUT_BAG_SMALL).unwrap();
        assert!(
            !turns(&read, &small),
            "{} has no get of its own",
            *item::NUT_BAG_SMALL
        );
        let copy = builder.pack(&ice_traps::DISGUISED[0]).unwrap();
        assert!(turns(&read, &copy), "the copy lost the get the seed wrote");
        // The animation the seed wrote for the bag, in the copy's own pack.
        let anim = path_of(&copy, field::ANIMATION_REF).unwrap();
        let names = format!("{:?}", resolved(&copy, &anim).unwrap());
        assert!(
            copy.raw(&anim).is_some()
                && names.contains(&format!("{}_Animation", *item::NUT_BAG_SMALL)),
            "{anim}: {names}"
        );
    }

    /// The game leaves the ocarinas out of Link's hands, and the seed binds
    /// them ([`crate::held::bind`]): a trap disguised as one is held up and
    /// turns as the real one does.
    #[test]
    fn a_copy_of_an_ocarina_is_held_up_and_turns() {
        let Some(romfs) = dev_dump() else { return };
        for (ocarina, actor) in BOTH_OCARINAS.into_iter().zip(ice_traps::DISGUISED.iter()) {
            let trap = Foreign {
                actor: ItemName::of(actor),
                shows: *ocarina,
                model: None,
                owner: Owner::Trap {
                    label: name_label(&romfs, ocarina).unwrap().unwrap(),
                    trick: ice_traps::Trick::PLAIN,
                },
            };
            let dir = scratch::dir("zootr-foreign-ocarina-get");
            let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
            let mut tables = Tables::load(&romfs).unwrap();
            held::bind(&romfs, &mut builder, &mut tables).unwrap();
            let modes = KeyModes::default();
            write(&romfs, &mut builder, &mut tables, &[trap], &modes).unwrap();
            let read = |rel: &str| builder.read(rel).ok();
            let copy = builder.pack(actor).unwrap();
            assert!(held_up(&read, &tables.actor, &copy), "{ocarina} isn't held");
            assert!(turns(&read, &copy), "{ocarina} doesn't turn");
        }
    }

    #[test]
    fn a_copy_of_an_item_the_seed_builds_shows_its_model() {
        let Some(romfs) = dev_dump() else { return };
        let keys = KeyModes::default();
        let boss = crate::keys::boss_copy(Dungeon::ForestTemple);
        let made = [*crate::magic::meter::METER, boss];
        let foreign: Vec<Foreign> = (made.into_iter().enumerate())
            .map(|(n, shows)| Foreign {
                shows,
                actor: actor(n + 1),
                ..hookshot_for("Player2")
            })
            .collect();
        let dir = scratch::dir("zootr-foreign-made");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        crate::magic::meter::write(&romfs, &mut builder, &mut tables).unwrap();
        key_tints::write(&romfs, &mut builder, &mut tables, true.into(), &keys, false).unwrap();
        write(&romfs, &mut builder, &mut tables, &foreign, &keys).unwrap();
        builder.finish().unwrap();
        let shows = |p: &ActorPack| {
            let info = resolved(p, &path_of(p, crate::actors::MODEL).unwrap()).unwrap();
            info.get(field::FMDB_NAME.get()).unwrap().clone()
        };
        for f in &foreign {
            let built = pack(&romfs, &f.actor, &foreign, &keys).unwrap().unwrap();
            let made = made_pack(&romfs, &f.shows, &keys).unwrap().unwrap();
            assert_eq!(shows(&built), shows(&made), "{}", f.shows);
        }
    }

    #[test]
    fn an_item_only_the_other_seed_makes_shows_its_model() {
        let Some(romfs) = dev_dump() else { return };
        let keys = KeyModes::default();
        let shown = [
            crate::keys::ring(Dungeon::ForestTemple),
            crate::keys::fortress(),
            crate::map_copies::copies().next().unwrap(),
            crate::holders::silver::rupee(1),
            crate::holders::silver::pouch(1),
        ];
        let foreign: Vec<Foreign> = (shown.into_iter().enumerate())
            .map(|(n, shows)| Foreign {
                shows,
                actor: actor(n + 1),
                ..hookshot_for("Player2")
            })
            .collect();
        let dir = scratch::dir("zootr-foreign-theirs");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        // What this seed makes on its own, its keys left where they are.
        key_tints::write(&romfs, &mut builder, &mut tables, true.into(), &keys, false).unwrap();
        write(&romfs, &mut builder, &mut tables, &foreign, &keys).unwrap();
        builder.finish().unwrap();
        for f in &foreign {
            let written = dir.join("romfs").join(pack_file(&f.actor));
            assert!(written.is_file(), "{}", f.shows);
            assert!(row(&tables.actor, &f.actor).is_ok(), "{}", f.shows);
        }
        let pouch = crate::silver_items::LOOK.name(1);
        assert!(dir.join("romfs").join(model_path(&pouch)).is_file());
    }

    #[test]
    fn a_copy_s_get_names_the_item_and_its_player_in_every_language() {
        let Some(romfs) = dev_dump() else { return };
        let foreign = [hookshot_for("Player2")];
        let copies = captions(&foreign);
        for rel in crate::text::archives(&romfs).unwrap() {
            let data = crate::text::copied(&romfs.read(&rel).unwrap(), &rel, &copies).unwrap();
            let sarc = Sarc::new(&data).unwrap();
            let msbt = Msbt::parse(sarc.get_data(&format!("{POUCH_TEXT}.msbt")).unwrap()).unwrap();
            let line = |part: &str| msbt.get(&format!("{}{part}", actor(1))).unwrap();
            assert_eq!(
                line(TEXT_PARTS[1]),
                Some(vec![Part::Text("You found Hookshot for Player2!".into())]),
                "{rel}"
            );
        }
    }
}
