//! The souls of people, enemies and dogs (NPC, enemy and dogs specs): with
//! them shuffled, whoever one wakes waits for it, an item of our own in the
//! pool. Who has one is a table ([`crate::living`]). Each is made as a boss's
//! soul is ([`crate::souls`]), and shows a face ([`face`]) as a Poe's ghost
//! ([`ghost`]). The ghost and its icon are in its setting's color.

use anyhow::{Context, Result};
use ounce_formats::{Byml, Texture};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::Tables;
use crate::foreign::{Copied, STAND_IN};
use crate::gamedata;
use crate::keys::{KeyModes, SMALL};
use crate::known::ItemName;
use crate::living::{self, ACTORS, SOULS, Soul};
use crate::made::Made;
use crate::paint::Color;
use crate::paths::model_path;
use crate::settings::{NewGame, Setting};
use crate::souls;
use crate::text::{Copies, CopyLine, Says};

mod drawn;
mod face;
mod ghost;

pub use drawn::drawn;
pub(crate) use drawn::portrait;

/// The color of the souls `setting` shuffles.
fn color(setting: Setting) -> Color {
    let of = |(id, _): &&(Setting, Color)| *id == setting;
    COLORS.iter().find(of).expect("a color for each setting").1
}

const COLORS: [(Setting, Color); 9] = [
    (Setting::NpcSoulsStory, [177, 61, 205]),
    (Setting::NpcSoulsQuests, [43, 194, 202]),
    (Setting::NpcSoulsGames, [255, 168, 52]),
    (Setting::NpcSoulsMerchants, [43, 194, 97]),
    (Setting::NpcSoulsOthers, [225, 232, 245]),
    (Setting::EnemySoulsSmall, [150, 214, 40]),
    (Setting::EnemySoulsTough, [58, 92, 224]),
    (Setting::EnemySoulsMiniBosses, [214, 40, 40]),
    (Setting::DogSouls, [255, 128, 178]),
];

/// What the ghosts of the souls `setting` shuffles glow in: their color, but
/// a dimmer white, since a bright one hides a pale face's mouth.
fn glow(setting: Setting) -> Color {
    match setting {
        Setting::NpcSoulsOthers => [106, 109, 115],
        _ => color(setting),
    }
}

/// The souls `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<'_> {
    living::waiting(new_game).map(|s| s.actor)
}

/// The souls `new_game` doesn't shuffle: whoever it wakes is there without it.
pub fn unshuffled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<'_> {
    let off = SOULS.iter().filter(|s| !s.shuffled(new_game));
    off.map(|s| s.actor)
}

/// The souls a seed writes: those it shuffles, and any among `items`, what
/// its checks give or show.
fn made(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName> {
    (SOULS.iter())
        .filter(|s| s.shuffled(new_game) || items.contains(s.actor))
        .map(|s| *s.actor)
        .collect()
}

/// `soul`'s model, made from the dump.
fn model(romfs: &Romfs, soul: &Soul) -> Result<ghost::Ghost> {
    let face = face::face(romfs, soul)?;
    ghost::ghost(romfs, face::number(soul), &face, glow(soul.setting))
}

/// Draws `soul`'s ghost again, if the seed has it, with its owner's face
/// colored by `pictures`, which reads a texture by its path.
pub fn repaint(
    builder: &mut ModBuilder,
    soul: &Soul,
    pictures: &dyn Fn(&ModBuilder, &str) -> Result<Vec<u8>>,
) -> Result<()> {
    let n = face::number(soul);
    if !builder.has(&model_path(&ghost::name(n))) {
        return Ok(());
    }
    let romfs = builder.romfs();
    let face = face::face(romfs, soul)?;
    let maps = ghost::repainted(romfs, n, &face, &|path| pictures(builder, path))?;
    for (path, data, _) in maps {
        builder.write(&path, &data)?;
    }
    Ok(())
}

/// The maps `soul`'s ghost draws with, as `builder` has them.
#[cfg(any(test, feature = "fixture"))]
pub fn maps(builder: &ModBuilder, soul: &Soul) -> Result<Vec<Vec<u8>>> {
    let paths = ghost::own_maps(face::number(soul));
    paths.map(|path| builder.read(&path)).collect()
}

/// `soul`'s copy, showing `model`.
fn copied<'a>(soul: &'a Soul, model: &'a str) -> Copied<'a> {
    Copied {
        name: soul.actor,
        shows: STAND_IN,
        model: Some(model),
    }
}

/// `item`'s pack, if it's one of these souls, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName, modes: &KeyModes) -> Result<Option<ActorPack>> {
    let soul = living::soul_of(item);
    soul.map(|s| copied(s, &ghost::name(face::number(s))).pack(romfs, modes))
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
    if items.iter().any(living::is_soul) {
        ghost::write_shared(romfs, builder)?;
    }
    for soul in items.iter().filter_map(living::soul_of) {
        let model = model(romfs, soul)?.write(builder)?;
        copied(soul, &model).write(romfs, builder, tables, &key, &KeyModes::default())?;
        // Heaps as big as its owner's for the model.
        tables.take(soul.actor, soul.shown, &[] as &[&str])?;
        souls::write_icon(romfs, builder, soul.actor, color(soul.setting))?;
        // The hook knows no kind to count it by, so its counter would read 0.
        if soul.setting == Setting::DogSouls {
            tables.uncounted(soul.actor)?;
        }
    }
    tables.plain_deal(items)
}

/// Every soul's model, as the seed writes it: its name and bytes.
fn own_models(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    (SOULS.iter())
        .map(|s| {
            let ghost = model(romfs, s)?;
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
    let new = items.iter().filter_map(living::soul_of).flat_map(|s| {
        let lines = [
            s.english.to_owned(),
            format!("You got {}!", s.english),
            format!("It wakes {}.", s.wakes),
        ];
        CopyLine::get_text(s.actor, SMALL, lines.map(Says::Text))
    });
    Copies::of_items(new)
}

/// The soul `item`'s icon, decoded.
fn icon(romfs: &Romfs, item: &ItemName) -> Result<Texture> {
    let soul = living::soul_of(item).with_context(|| format!("{item} is no soul"))?;
    souls::spirit_icon(romfs, color(soul.setting))
}

/// Every one of these souls.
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
    use crate::known::ours::name;
    use crate::known::{field, is_ours};
    use crate::made::made_pack;
    use crate::settings::Settings;
    use crate::vocab::Item;
    use zootr_ids::dogs::Dog;
    use zootr_ids::npcs;

    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = on.iter().map(|id| (*id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    /// A seed writes what it shuffles, and a soul a plando placed or
    /// another player's item shows.
    #[test]
    fn a_seed_writes_only_the_souls_it_has() {
        needs_names!();
        let off = game(&[]);
        assert!((OURS.in_seed)(&off, &[]).is_empty());
        let saria = *SOULS[0].actor;
        let placed = (OURS.in_seed)(&off, &[saria, ItemName::of("Item_Fake")]);
        assert_eq!(placed, [saria]);
        for (on, souls) in [
            (&[Setting::NpcSoulsStory][..], 13),
            (&[Setting::NpcSoulsStory, Setting::NpcSoulsMerchants], 25),
            (&npcs::SETTINGS, npcs::NPCS.len()),
        ] {
            let new_game = game(on);
            assert_eq!((OURS.in_seed)(&new_game, &[saria]).len(), souls);
            assert_eq!(pooled(&new_game).count(), souls);
            assert_eq!(unshuffled(&new_game).count(), living::COUNT - souls);
        }
    }

    #[test]
    fn a_new_game_starts_with_a_soul_only_while_its_shuffled() {
        let Some(romfs) = dev_dump() else { return };
        let base = crate::pouch::Pouch::load(&romfs).unwrap();
        for (on, held) in [
            (Setting::NpcSoulsMerchants, false),
            (Setting::NpcSoulsStory, true),
        ] {
            let mut pouch = base.clone();
            crate::starter_bags::seed(&mut pouch, &game(&[on]));
            let mut start = crate::starting::Start::of(&[Item::SariaSoul]);
            start.settle(&pouch);
            assert_eq!(start.holds(Item::SariaSoul), held, "{on}");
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
    /// owner's face, and an icon. Every soul's is asked of a whole seed (the
    /// suite's `looks`).
    #[test]
    fn a_soul_writes_its_pack_model_and_icon() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-ghosts");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        // The model quickest to make.
        let soul = living::soul_of(name::SOUL_TORCH_SLUG).unwrap();
        let dog = Dog::Richard.soul().actor;
        write(&romfs, &mut builder, &mut tables, &[*soul.actor, *dog]).unwrap();
        builder.finish().unwrap();
        let counter = |item| {
            let row = crate::rsdb::row(&tables.pouch, item).unwrap();
            row.get(field::POUCH_STOCKABLE.get()).is_some()
        };
        assert!(counter(soul.actor) && !counter(dog));
        let pack = made_pack(&romfs, soul.actor, &KeyModes::default()).unwrap();
        let pack = pack.unwrap_or_else(|| panic!("no pack for {}", soul.actor));
        let path = crate::actors::path_of(&pack, MODEL).unwrap();
        let info = crate::actors::resolved(&pack, &path).unwrap();
        let shown = info.text(field::FMDB_NAME).unwrap();
        assert_eq!(*shown, ghost::name(face::number(soul)));
        for file in [
            crate::paths::model_path(shown),
            crate::paths::icon_path(soul.actor),
        ] {
            assert!(!crate::game::read_built(&romfs, &dir, &file).is_empty());
        }
    }
}
