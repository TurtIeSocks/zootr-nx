//! Boss souls (boss souls spec): with souls shuffled, a boss waits for its
//! soul, an item of our own in the pool. Each shows its boss, small
//! ([`mini`]), a copy made as another game's item is
//! ([`crate::foreign`]): the small key's pouch content under its own name,
//! so the game counts nothing. Its `IsGet`, which the game's own grant
//! sets as it's found, says Link holds it, and brings its boss ([`gate`]).

use anyhow::{Context, Result};
use oot_api::Placement;
use ounce_formats::{Byml, Texture, par_batches, top_level};
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use crate::actors::{Added, Tables};
use crate::foreign::{Copied, STAND_IN};
use crate::gamedata;
use crate::keys::{KeyModes, SMALL};
use crate::known::ours::name;
use crate::known::{ActorName, ItemName, actor};
use crate::made::{self, Made};
use crate::made_once;
use crate::paint::{self, Color};
use crate::settings::{NewGame, Setting};
use crate::text::{Copies, CopyLine, Says};

pub mod gate;
mod look;
mod mini;
use look::ICON;

/// One soul.
pub struct Soul {
    pub name: &'static ItemName,
    /// What the item list calls it.
    pub english: &'static str,
    /// Its get's second line: who waits where.
    caption: &'static str,
    color: Color,
    /// Its boss as the enemy dictionary shows it ([`mini`]).
    shown: &'static ActorName,
    /// What stands only once it's found ([`gate`]): the boss, its parts, and
    /// the box that starts its intro.
    waits: &'static [Placement],
    /// The setting that puts it in the pool.
    setting: Setting,
}

/// Every soul. Twinrova's is Koume's and Kotake's too, and Ganon's is
/// Ganondorf's.
pub const SOULS: [Soul; 9] = [
    Soul {
        name: name::SOUL_GOHMA,
        english: "Gohma's Soul",
        caption: "Now Gohma waits in the Great Deku Tree.",
        color: [150, 200, 60],
        shown: actor::ENEMY_DUNGEON_BOSS_GOHMA_DICTIONARY,
        waits: &[Placement::Gohma, Placement::GohmaBox],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_KING_DODONGO,
        english: "King Dodongo's Soul",
        caption: "Now King Dodongo waits in Dodongo's Cavern.",
        color: [200, 100, 40],
        shown: actor::ENEMY_DUNGEON_BOSS_DODONGO_DICTIONARY,
        waits: &[Placement::KingDodongo, Placement::KingDodongoBox],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_BARINADE,
        english: "Barinade's Soul",
        caption: "Now Barinade waits inside Jabu-Jabu's Belly.",
        color: [110, 220, 220],
        shown: actor::ENEMY_DUNGEON_BOSS_BARINADE_DICTIONARY,
        // His door asks instead of a box.
        waits: &[Placement::Barinade],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_PHANTOM_GANON,
        english: "Phantom Ganon's Soul",
        caption: "Now Phantom Ganon waits in the Forest Temple.",
        color: [60, 160, 90],
        shown: actor::ENEMY_DUNGEON_BOSS_PHANTOM_GANON_DICTIONARY,
        waits: &[Placement::PhantomGanon, Placement::PhantomGanonBox],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_VOLVAGIA,
        english: "Volvagia's Soul",
        caption: "Now Volvagia waits in the Fire Temple.",
        color: [240, 60, 30],
        shown: actor::ENEMY_DUNGEON_BOSS_VOLVAGIA_DICTIONARY,
        waits: &[Placement::Volvagia, Placement::VolvagiaBox],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_MORPHA,
        english: "Morpha's Soul",
        caption: "Now Morpha waits in the Water Temple.",
        color: [60, 120, 240],
        shown: actor::ENEMY_DUNGEON_BOSS_MORPHA_DICTIONARY,
        waits: &[Placement::Morpha, Placement::MorphaBox],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_BONGO_BONGO,
        english: "Bongo Bongo's Soul",
        caption: "Now Bongo Bongo waits in the Shadow Temple.",
        color: [150, 80, 200],
        shown: actor::ENEMY_DUNGEON_BOSS_BONGO_BONGO_DICTIONARY,
        waits: &[
            Placement::BongoBongoRightHand,
            Placement::BongoBongo,
            Placement::BongoBongoLeftHand,
            Placement::BongoBongoBox,
        ],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_TWINROVA,
        english: "Twinrova's Soul",
        caption: "Now Koume and Kotake wait in the Spirit Temple.",
        color: [240, 150, 200],
        shown: actor::ENEMY_DUNGEON_BOSS_TWINROVA_DICTIONARY,
        waits: &[
            Placement::Koume,
            Placement::Kotake,
            Placement::Twinrova,
            Placement::TwinrovaBox,
        ],
        setting: Setting::ShuffleBossSouls,
    },
    Soul {
        name: name::SOUL_GANON,
        english: "Ganon's Soul",
        caption: "Now Ganondorf waits in Ganon's Castle.",
        color: [150, 20, 30],
        // The beast he turns into.
        shown: actor::ENEMY_DUNGEON_BOSS_GANON_DICTIONARY,
        // Ganondorf (his door asks), Ganon's two halves, and the box in the
        // final battle's field.
        waits: &[
            Placement::Ganondorf,
            Placement::GanonSecondHalf,
            Placement::GanonFirstHalf,
            Placement::GanonBox,
        ],
        setting: Setting::ShuffleGanonsSoul,
    },
];

/// The soul `item` is, with its number, counting from 1.
fn numbered(item: &ItemName) -> Option<(usize, &'static Soul)> {
    (1..).zip(&SOULS).find(|(_, s)| s.name == item)
}

/// Whether `item` is a boss's soul.
pub fn is_soul(item: &ItemName) -> bool {
    numbered(item).is_some()
}

/// The souls `new_game` adds to the pool.
pub fn pooled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let on = SOULS.map(|s| new_game.on.has(s.setting).then_some(s.name));
    on.into_iter().flatten()
}

/// The souls `new_game` doesn't shuffle: each boss is there without one.
pub fn unshuffled(new_game: &NewGame) -> impl Iterator<Item = &'static ItemName> + use<> {
    let off = SOULS.map(|s| (!new_game.on.has(s.setting)).then_some(s.name));
    off.into_iter().flatten()
}

/// The souls a seed writes: those it shuffles, and any among `items`, what
/// its checks give or show.
fn made(new_game: &NewGame, items: &[ItemName]) -> Vec<ItemName> {
    (SOULS.iter())
        .filter(|s| new_game.on.has(s.setting) || items.contains(s.name))
        .map(|s| *s.name)
        .collect()
}

/// A soul's copy, showing `model`.
fn copied<'a>(soul: &'a Soul, model: &'a str) -> Copied<'a> {
    Copied {
        name: soul.name,
        shows: STAND_IN,
        model: Some(model),
    }
}

/// `item`'s pack, if it's a soul, built as [`write()`] writes it.
fn copy_pack(romfs: &Romfs, item: &ItemName, modes: &KeyModes) -> Result<Option<ActorPack>> {
    let Some((n, soul)) = numbered(item) else {
        return Ok(None);
    };
    copied(soul, &mini::name(romfs, n)?)
        .pack(romfs, modes)
        .map(Some)
}

/// Writes the model, icon, pack and rows of each of `souls`.
fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    souls: &[ItemName],
) -> Result<()> {
    let key = ActorPack::load(romfs, SMALL)?;
    let made = par_batches(souls.iter().filter_map(numbered).collect(), |(n, soul)| {
        made_once::files(romfs, &format!("soul {}", soul.name), || {
            let icon = icon_file(romfs, soul.name, soul.color)?;
            Ok(vec![mini::mini(romfs, *n)?.file(), icon])
        })
    });
    for ((n, soul), files) in made {
        (files?.iter()).try_for_each(|file| file.write(builder))?;
        let model = mini::name(romfs, n)?;
        copied(soul, &model).write(romfs, builder, tables, &key, &KeyModes::default())?;
        // Heaps as big as the dictionary's for its boss's model.
        tables.take(soul.name, soul.shown, &[] as &[&str])?;
    }
    tables.plain_deal(souls)
}

/// Every soul's model, as the seed writes it: its name and bytes.
pub fn own_models(romfs: &Romfs) -> Result<Vec<(String, Vec<u8>)>> {
    (1..=SOULS.len())
        .map(|n| mini::mini(romfs, n).map(|m| (m.name, m.data)))
        .collect()
}

/// Each of `souls`, saved as a small key's copy is: its `IsGet`.
fn game_data(root: &mut Byml, souls: &[ItemName]) -> Result<()> {
    gamedata::join_structs(root, SMALL, souls)
}

/// The text each of `souls` shows, in the small key's lines' places.
fn captions(souls: &[ItemName]) -> Copies<'static> {
    let new = (souls.iter().filter_map(numbered)).flat_map(|(_, s)| {
        let lines = [
            s.english.to_owned(),
            format!("You got {}!", s.english),
            s.caption.to_owned(),
        ];
        CopyLine::get_text(s.name, SMALL, lines.map(Says::Text))
    });
    Copies::of_items(new)
}

/// The soul `item`'s icon, decoded.
fn icon(romfs: &Romfs, item: &ItemName) -> Result<Texture> {
    let (_, soul) = numbered(item).with_context(|| format!("{item} is no soul"))?;
    spirit_icon(romfs, soul.color)
}

/// A soul's icon in `color`.
pub fn spirit_icon(romfs: &Romfs, color: Color) -> Result<Texture> {
    let bottled = top_level(&romfs.read(ICON)?).context("the bottled Poe's icon")?;
    Ok(unbottled(&bottled, color))
}

/// The soul `item`'s icon's file, in `color`.
pub(crate) fn icon_file(romfs: &Romfs, item: &ItemName, color: Color) -> Result<Added> {
    made::icon(romfs, item, ICON, |art| {
        Ok(unbottled(&top_level(art)?, color))
    })
}

/// Where the spirit sits in the bottled Poe's icon, as parts of its side:
/// its center, and how far it reaches.
const SPIRIT: ([f32; 2], f32) = ([0.504, 0.633], 0.22);

/// The bottled Poe's spirit out of its bottle, as big as the icon and in
/// `color`. The spirit is the icon's only purple: cork, glass and their
/// reflections are left out by hue.
fn unbottled(bottled: &Texture, color: Color) -> Texture {
    let ([cx, cy], reach) = SPIRIT;
    let (w, h) = (bottled.width, bottled.height);
    let mut out = bottled.clone();
    let ease = |from: f32, to: f32, x: f32| {
        let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for (i, px) in out.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // Where this texel falls from the center, in reaches.
        let (dx, dy) = (
            (i % w) as f32 / w as f32 * 2.0 - 1.0,
            (i / w) as f32 / h as f32 * 2.0 - 1.0,
        );
        let from = blend(bottled, cx + dx * reach, cy + dy * reach);
        let (hue, saturation, value) = paint::hsv([from[0], from[1], from[2]]);
        let purple = ease(0.66, 0.72, hue) * (1.0 - ease(0.95, 1.0, hue));
        let edge = 1.0 - ease(0.85, 1.0, dx.hypot(dy));
        for (to, tint) in px.iter_mut().zip(color) {
            let tint = tint as f32;
            let lit = match value < LIT {
                true => tint * value / LIT,
                false => tint + (255.0 - tint) * (value - LIT) / (1.0 - LIT) * SHINE,
            };
            *to = lit.round() as u8;
        }
        px[3] = (255.0 * purple * ease(0.18, 0.5, saturation) * edge).round() as u8;
    }
    out
}

/// The brightness a soul shows its own color at, and how near white its
/// brightest comes.
const LIT: f32 = 0.75;
const SHINE: f32 = 0.6;

/// `t`'s color at `x` and `y`, parts of its sides, blended from the four
/// texels round it.
fn blend(t: &Texture, x: f32, y: f32) -> [u8; 4] {
    let (x, y) = (x * t.width as f32, y * t.height as f32);
    let (fx, fy) = (x.fract(), y.fract());
    let at = |dx: usize, dy: usize| {
        let x = (x as usize + dx).min(t.width - 1);
        let y = (y as usize + dy).min(t.height - 1);
        &t.rgba[(y * t.width + x) * 4..][..4]
    };
    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    std::array::from_fn(|k| {
        let mix = |l: u8, r: u8| l as f32 * (1.0 - fx) + r as f32 * fx;
        (mix(a[k], b[k]) * (1.0 - fy) + mix(c[k], d[k]) * fy).round() as u8
    })
}

/// The bosses' souls.
pub static OURS: Made = Made {
    items: || SOULS.map(|s| *s.name).to_vec(),
    in_seed: made,
    pack: copy_pack,
    write,
    game_data: Some(game_data),
    captions: Some(|_, souls| captions(souls)),
    icon: Some(icon),
    models: Some(own_models),
    looks: &[],
};

#[cfg(test)]
mod tests {
    use oot_api::Area;
    use ounce_formats::Fields;

    use super::*;
    use crate::actors::MODEL;
    use crate::copies::MADE;
    use crate::game::dev_dump;
    use crate::known::is_ours;
    use crate::made::made_pack;
    use crate::settings::Settings;
    use crate::vocab::Item;

    /// A new game with each of `on` turned on.
    fn game(on: &[Setting]) -> NewGame {
        let settings: Settings = (on.iter()).map(|&id| (id, true.into())).collect();
        NewGame::from_settings(&settings).unwrap()
    }

    /// A seed writes what it shuffles, and a soul a plando placed or
    /// another player's item shows.
    #[test]
    fn a_seed_writes_only_the_souls_it_has() {
        needs_names!();
        let off = game(&[]);
        assert!((OURS.in_seed)(&off, &[]).is_empty());
        let morpha = *name::SOUL_MORPHA;
        let placed = (OURS.in_seed)(&off, &[morpha, ItemName::of("Item_Fake")]);
        assert_eq!(placed, [morpha]);
        assert_eq!(numbered(&morpha).unwrap().0, 6);
        let both = game(&[Setting::ShuffleBossSouls]);
        assert_eq!((OURS.in_seed)(&both, &[morpha]).len(), 8);
    }

    #[test]
    fn a_new_game_starts_with_a_soul_only_while_its_shuffled() {
        let Some(romfs) = dev_dump() else { return };
        let base = crate::pouch::Pouch::load(&romfs).unwrap();
        let starts = |on: &[Setting]| {
            let mut pouch = base.clone();
            crate::starter_bags::seed(&mut pouch, &game(on));
            let souls = [Item::MorphaSoul, Item::GanonSoul];
            let mut start = crate::starting::Start::of(&souls);
            start.settle(&pouch);
            souls.map(|soul| start.holds(soul))
        };
        assert_eq!(starts(&[]), [false, false]);
        assert_eq!(starts(&[Setting::ShuffleBossSouls]), [true, false]);
        assert_eq!(starts(&[Setting::ShuffleGanonsSoul]), [false, true]);
    }

    #[test]
    fn every_soul_is_ours() {
        needs_names!();
        for soul in SOULS {
            assert!(is_ours(soul.name) && soul.name.starts_with(MADE));
        }
    }

    /// Dream World's bosses and Boss Rush's fight without a soul: no rule
    /// there names one, nor does any word that says what kills a boss.
    #[test]
    fn dream_world_and_the_kill_words_name_no_soul() {
        let files = zootr_logic::data::tree();
        let dream = files
            .iter()
            .filter(|(at, _)| at.contains(Area::DreamWorld.word()));
        let mut read = 0;
        for (at, text) in dream.chain(files.iter().filter(|(at, _)| at.ends_with("enemies.toml"))) {
            read += 1;
            assert!(!text.contains("soul-"), "{at}");
        }
        assert!(read > 1);
        let words = files
            .iter()
            .find(|(at, _)| at.ends_with("player/abilities.toml"));
        let kills = (words.unwrap().1.lines()).filter(|l| l.starts_with("kill-"));
        assert!(kills.clone().count() > 10);
        for kill in kills {
            assert!(!kill.contains("soul"), "{kill}");
        }
    }

    /// A soul writes a pack the seed's own stand-ins read back, showing its
    /// boss, and an icon in its color. Every soul's is asked of a whole seed
    /// (the suite's `looks`).
    #[test]
    fn a_soul_writes_its_pack_model_and_icon() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-souls");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let gohma = name::SOUL_GOHMA;
        write(&romfs, &mut builder, &mut tables, &[*gohma]).unwrap();
        builder.finish().unwrap();
        let pack = made_pack(&romfs, gohma, &KeyModes::default()).unwrap();
        let path = crate::actors::path_of(pack.as_ref().unwrap(), MODEL).unwrap();
        let info = crate::actors::resolved(pack.as_ref().unwrap(), &path).unwrap();
        let shown = info.text(crate::known::field::FMDB_NAME).unwrap();
        assert_eq!(*shown, mini::name(&romfs, 1).unwrap());
        let icon = icon(&romfs, gohma).unwrap();
        // Solid in the middle, clear in a corner.
        let alpha = |x: usize, y: usize| icon.rgba[(y * icon.width + x) * 4 + 3];
        assert!(alpha(icon.width / 2, icon.height / 3) > 200);
        assert_eq!(alpha(0, 0), 0);
        let drawn = crate::paths::icon_path(gohma);
        assert!(!crate::game::read_built(&romfs, &dir, &drawn).is_empty());
    }
}
