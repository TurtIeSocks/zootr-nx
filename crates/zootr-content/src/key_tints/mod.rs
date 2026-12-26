//! Keys in their dungeon's color. Each dungeon with keys gets a copy of
//! the key model, its albedo tinted, and copies of the key actors showing
//! it: the small key's chest content and floor key, and the boss key where
//! the dungeon has one. The dungeon's key chests and floor keys name the
//! copies, and each copy keeps its pouch row, so the game credits a small
//! key. A chest's flow knows the boss key only by its own name, so the hook
//! credits a boss key copy, and a seed without the hook keeps the boss key
//! as it is. With key rings, each dungeon's ring is a small key copy the
//! game doesn't count, showing a ring of its keys ([`rings`]), and the hook
//! fills the counter. With Keysanity the same copy is a single key, and
//! shows one. The Gerudo
//! Fortress's keys, their own actors already, show a model of their own.

mod bosses;
mod rings;

use anyhow::{Context, Result};
use ounce_formats::Byml;
use ounce_romfs::{ActorPack, ModBuilder, Romfs, pack_file};
#[cfg(any(test, feature = "fixture"))]
use zootr_hook::Credit;

use crate::actors::{CopyFile, Tables, raw};
use crate::checks::{self, DROP_ACTOR, GYAML};
#[cfg(any(test, feature = "fixture"))]
use crate::copies::as_credits;
use crate::copies::{AnswersTo, Sets, copy, own_pack, pointed};
use crate::dungeon::Dungeon;
use crate::keys::copies::{copied_as, copy_text};
use crate::keys::{
    BOSS, BOSS_COPY, DUNGEONS, FORTRESS_KEY, KeyModes, KeyPlace, SMALL, boss_copy, boss_flag,
    chest_key, dungeon_of, fortress, ring, small_flag,
};
use crate::known::{ItemName, area, item};
use crate::notes;
use crate::paint::{Color, Host, Look};
use crate::settings::KeyMode;
use crate::text::{Copies, CopyLine, Named, Says};
pub use bosses::{Bosses, write_castle};

/// The small key's, named like the floor key that shows it.
pub(crate) const SMALL_LOOK: Look = Look {
    host: item::OBJ_DUNGEON_SMALL_KEY,
    material: None,
    kinds: &["Alb", "AO", "Mtl", "Nrm", "Rgh"],
    others: &[],
    copy: "Obj_Rando_SmallKey",
    matte: false,
    glows: false,
    flat: false,
    shine: None,
};
/// The boss key's. Its gem glows from its own emissive map, left red so a
/// boss key still reads as one.
pub(crate) const BOSS_LOOK: Look = Look {
    host: BOSS,
    material: None,
    kinds: &["Alb", "AO", "Emc", "Inner_Nrm", "Mtl", "Nrm", "Rgh"],
    others: &[],
    copy: BOSS_COPY,
    matte: false,
    glows: false,
    flat: false,
    shine: None,
};
/// A key ring's: the small key's textures with a plain metal corner, on a
/// model of the dungeon's keys around a hoop.
pub(crate) const RING_LOOK: Look = Look {
    copy: "Obj_Rando_KeyRing_",
    ..SMALL_LOOK
};

/// A temple's color: its medallion song's.
const SONGS: [(Dungeon, &ItemName); 5] = [
    (Dungeon::ForestTemple, item::MELODY_FOREST_MINUET),
    (Dungeon::FireTemple, item::MELODY_FIRE_BOLERO),
    (Dungeon::WaterTemple, item::MELODY_WATER_SERENADE),
    (Dungeon::ShadowTemple, item::MELODY_SHADOW_NOCTURNE),
    (Dungeon::SpiritTemple, item::MELODY_SPIRIT_REQUIEM),
];
/// The rest. Ganon's black is lifted so the key still reads as metal. The
/// Training Ground's is cream, not Prelude of Light's yellow, which a chest
/// would show near the gold look's. Ivory read as plain silver in game.
const OWN: [(Dungeon, Color); 3] = [
    (Dungeon::BottomOfTheWell, [40, 185, 190]),
    (Dungeon::TrainingGround, [235, 215, 160]),
    (Dungeon::GanonsCastle, [45, 45, 50]),
];

/// The Gerudo Fortress's keys are their own actors already, one for each
/// thief. They show the small key model after the dungeons'.
const FORTRESS_COLOR: Color = [215, 40, 150];

/// The color of `place`'s keys.
pub fn key_color(place: KeyPlace) -> Option<Color> {
    let KeyPlace::Dungeon(dungeon) = place else {
        return Some(FORTRESS_COLOR);
    };
    let song = SONGS.iter().find(|(d, _)| *d == dungeon);
    song.and_then(|(_, s)| notes::color(s))
        .or_else(|| OWN.iter().find(|(d, _)| *d == dungeon).map(|(_, c)| *c))
}

/// Whose key `item` is when it says so itself: a dungeon's tinted key, key
/// copy or ring, or a Fortress key.
pub fn key_place(item: &ItemName) -> Option<KeyPlace> {
    if item.starts_with(FORTRESS_KEY) {
        return Some(KeyPlace::Fortress);
    }
    let tinted = DUNGEONS.into_iter().find(|&d| chest_key(d) == item);
    tinted.map_or_else(|| copied_as(item).map(|(_, p)| p), |d| Some(d.into()))
}

/// The model `place`'s ring copy shows as its mode deals it: the ring of
/// its keys, or where its keys come one at a time its single tinted key.
fn ring_model(place: KeyPlace, mode: KeyMode) -> String {
    match mode {
        KeyMode::Rings => RING_LOOK.name(place.number()),
        KeyMode::Singles => SMALL_LOOK.name(place.number()),
    }
}

/// The pack a ring or boss key copy is built as, the same as [`write()`]
/// writes it for `modes`, for a holder that stands in for it. `None` for any
/// other item.
pub fn copy_pack(romfs: &Romfs, item: &ItemName, modes: &KeyModes) -> Result<Option<ActorPack>> {
    let Some((template, model)) = copy_of(item, modes) else {
        return Ok(None);
    };
    let template = ActorPack::load(romfs, template)?;
    own_pack(&template, item, &model).map(Some)
}

/// Writes the key copies among `items`, for another player's item to show:
/// each shows a model [`write()`] paints whatever the seed deals.
pub fn write_copies(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    items: &[ItemName],
    modes: &KeyModes,
) -> Result<()> {
    for item in items {
        if let Some((template, model)) = copy_of(item, modes) {
            let template = ActorPack::load(romfs, template)?;
            copy(builder, tables, &template, item, &model, AnswersTo::Itself)?;
        }
    }
    Ok(())
}

/// The key `item` copies and the model it shows as its place's mode deals
/// it.
fn copy_of(item: &ItemName, modes: &KeyModes) -> Option<(&'static ItemName, String)> {
    let (template, place) = copied_as(item)?;
    let model = match place {
        KeyPlace::Dungeon(d) if template == BOSS => boss_copy(d).to_string(),
        place => ring_model(place, modes.mode(place)),
    };
    Some((template, model))
}

/// The text each copy's get shows, copied from its template's and naming
/// its dungeon: a copy answers to its own name, so the game looks its
/// lines up under it.
pub fn captions(modes: &KeyModes, bosses: Bosses, fortress: bool) -> Copies<'static> {
    let new =
        made(modes.copies(), bosses, fortress)
            .into_iter()
            .flat_map(|(copy, template, place)| {
                let says = copy_text(template, place, modes).map(|(english, bracketed)| {
                    english.map_or(Says::Source, |english| {
                        Says::Named(Named {
                            place: label(place),
                            english,
                            bracketed,
                        })
                    })
                });
                CopyLine::get_text(copy, template, says)
            });
    Copies::of_items(new)
}

/// `place`'s label in `LocationMsg/Location`. Ganon's Castle reads
/// "Inside Ganondorf's Castle" under its own, so it takes the castle's.
fn label(place: KeyPlace) -> &'static str {
    match place {
        KeyPlace::Dungeon(Dungeon::GanonsCastle) => area::GANON_CASTLE.get(),
        place => place.name().get(),
    }
}

/// Each ring (with `rings`), boss key copy (with `bosses`) and the
/// Fortress key copy (with `fortress`) the seed makes, with the game's key
/// it copies and whose it is.
pub fn made(
    rings: bool,
    bosses: Bosses,
    fortress: bool,
) -> Vec<(ItemName, &'static ItemName, KeyPlace)> {
    let mut made = Vec::new();
    for d in DUNGEONS {
        if rings {
            made.push((ring(d), SMALL, d.into()));
        }
        if bosses.has(d) {
            made.push((boss_copy(d), BOSS, d.into()));
        }
    }
    if fortress {
        made.push((self::fortress(), SMALL, KeyPlace::Fortress));
    }
    made
}

/// What each copy sets as it's found: with `bosses` a boss key's flag, with
/// a dungeon's keys coming as a ring that ring's counter, full, with them
/// coming one at a time one more on its counter, and with `fortress` the
/// Fortress's counter the same way.
pub fn sets(bosses: Bosses, modes: &KeyModes, fortress: bool) -> Vec<(ItemName, Sets)> {
    let mut out = Vec::new();
    let small = |place: KeyPlace| {
        let counter = small_flag(place);
        let sets = match modes.mode(place) {
            KeyMode::Rings => Sets::Int(counter, place.keys() as i32),
            KeyMode::Singles => Sets::Add(counter, 1),
        };
        (ring(place), sets)
    };
    for d in DUNGEONS {
        if bosses.has(d) {
            out.push((boss_copy(d), Sets::Bool(boss_flag(d))));
        }
        if modes.copies() {
            out.push(small(d.into()));
        }
    }
    if fortress {
        out.push(small(KeyPlace::Fortress));
    }
    out
}

/// [`sets`] as the hook's table names it. The seed adds the map copies'
/// (`generate::write`), so only tests ask for the keys' alone.
#[cfg(any(test, feature = "fixture"))]
pub fn credits(bosses: Bosses, modes: &KeyModes, fortress: bool) -> Vec<(ItemName, Credit)> {
    as_credits(sets(bosses, modes, fortress))
}

/// Writes each dungeon's model and actor copies, the boss key's only with
/// `bosses`, and with `modes` dealing copies the ring: showing a ring where
/// a dungeon's keys come as one, a single key where they come one at a
/// time. With `fortress` it makes the Fortress key's copy too.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    bosses: Bosses,
    modes: &KeyModes,
    fortress: bool,
) -> Result<()> {
    write_for(&DUNGEONS, romfs, builder, tables, bosses, modes, fortress)?;
    uncounted(tables, bosses, modes.copies(), fortress)
}

/// [`write()`]'s models and copies for `dungeons` alone, and the Fortress.
fn write_for(
    dungeons: &[Dungeon],
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    bosses: Bosses,
    modes: &KeyModes,
    fortress: bool,
) -> Result<()> {
    let small = Host::read(romfs, &SMALL_LOOK)?;
    let boss_look = Host::read(romfs, &BOSS_LOOK)?;
    let floor = ActorPack::load(romfs, SMALL_LOOK.host)?;
    let chest = ActorPack::load(romfs, SMALL)?;
    let boss_chest = ActorPack::load(romfs, BOSS)?;
    // A ring's model, where `place`'s keys come as one.
    let ring_of = |builder: &mut ModBuilder, place: KeyPlace, tint: Color| -> Result<String> {
        let mode = modes.mode(place);
        let name = ring_model(place, mode);
        if mode == KeyMode::Rings {
            let model = rings::model(&small.model, place.keys() as usize)?;
            small.write_as(builder, &name, &model, tint, Some(&rings::CORNER))?;
        }
        Ok(name)
    };
    for &d in dungeons {
        let place = KeyPlace::from(d);
        let tint = key_color(place).with_context(|| format!("no color for {d}"))?;
        let name = small.paint(builder, place.number(), tint)?;
        copy(
            builder,
            tables,
            &chest,
            &chest_key(d),
            &name,
            AnswersTo::Template,
        )?;
        copy(
            builder,
            tables,
            &floor,
            &ItemName::of(&name),
            &name,
            AnswersTo::Template,
        )?;
        let model = ring_of(builder, place, tint)?;
        if modes.copies() {
            copy(builder, tables, &chest, &ring(d), &model, AnswersTo::Itself)?;
        }
        if bosses.has(d) {
            let model = boss_look.paint(builder, place.number(), tint)?;
            copy(
                builder,
                tables,
                &boss_chest,
                &boss_copy(d),
                &model,
                AnswersTo::Itself,
            )?;
        }
    }
    let place = KeyPlace::Fortress;
    small.paint(builder, place.number(), FORTRESS_COLOR)?;
    if fortress {
        let model = ring_of(builder, place, FORTRESS_COLOR)?;
        copy(
            builder,
            tables,
            &chest,
            &self::fortress(),
            &model,
            AnswersTo::Itself,
        )?;
    }
    Ok(())
}

/// Points the game's own Fortress keys, the thieves', at the model [`write()`]
/// paints for them.
pub fn tint_thieves(romfs: &Romfs, builder: &mut ModBuilder, tables: &mut Tables) -> Result<()> {
    let place = KeyPlace::Fortress;
    let name = SMALL_LOOK.name(place.number());
    // The others' packs hold the first's param, and the game keeps the copy
    // of whichever loads first.
    let mut first = Vec::new();
    for k in 1..=place.keys() {
        let pack = ActorPack::load(romfs, &format!("{FORTRESS_KEY}{k:02}"))?;
        let own = repoint(builder, &pack, &name, &first)?;
        if k == 1 {
            first = own;
        }
        tables.show(&pack.name, SMALL_LOOK.host, &name)?;
    }
    Ok(())
}

/// Every credited copy's pouch row is a plain item. The template's deal
/// would count a small key for the dungeon Link stands in (`SmallKey`), or
/// keep a pickup from handing over a boss key (`NotPushToPouch`).
fn uncounted(tables: &mut Tables, bosses: Bosses, rings: bool, fortress: bool) -> Result<()> {
    let copies: Vec<_> = (made(rings, bosses, fortress).into_iter())
        .map(|(c, ..)| c)
        .collect();
    tables.plain_deal(&copies)
}

/// `pack` rewritten in place to show `model`, holding `more` files as well.
/// Returns the files it wrote of its own.
fn repoint(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    model: &str,
    more: &[(String, Vec<u8>)],
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut writer = pack.writer();
    writer.add_files(more.iter().cloned());
    let mut own = Vec::new();
    for CopyFile { path, doc, like } in pointed(pack, &pack.name, model)? {
        let data = doc.to_binary();
        let like_size = raw(pack, &like)?.len();
        match path == like {
            true => builder.resize(&path, like_size, data.len())?,
            false => builder.add_entry(&path, &like, like_size, data.len())?,
        }
        own.push((path, data));
    }
    writer.add_files(own.iter().cloned());
    builder.write(&pack_file(&pack.name), &writer.to_binary())?;
    Ok(own)
}

/// Swaps the keys placed in `rel`'s map, a dungeon's, for that dungeon's
/// copies: a chest's content and a floor key, and with `bosses` its boss
/// key. Returns how many.
pub fn swap(rel: &str, root: &mut Byml, bosses: bool) -> Result<usize> {
    let Some(dungeon) = dungeon_of(rel) else {
        return Ok(0);
    };
    let floor = SMALL_LOOK.name(KeyPlace::from(dungeon).number());
    let mut contents = vec![(SMALL, chest_key(dungeon))];
    if bosses && dungeon.boss_key() {
        contents.push((BOSS, boss_copy(dungeon)));
    }
    let mut swapped = 0;
    for actor in checks::actors_mut(root)? {
        if checks::str_field(actor, GYAML) == Some(SMALL_LOOK.host.as_ref()) {
            actor
                .as_mut_map()?
                .insert(GYAML.into(), floor.as_str().into());
            swapped += 1;
        }
        let Some(dynamic) = actor.as_mut_map()?.get_mut(crate::checks::DYNAMIC) else {
            continue;
        };
        let held = checks::str_field(dynamic, DROP_ACTOR);
        if let Some((_, copy)) = contents
            .iter()
            .find(|(from, _)| held == Some(from.as_ref()))
        {
            dynamic
                .as_mut_map()?
                .insert((&**DROP_ACTOR).into(), copy.get().into());
            swapped += 1;
        }
    }
    Ok(swapped)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::Fields;

    use super::*;
    use crate::actors::{MODEL, path_of, renamed};
    use crate::copies::POUCH_TEXT;
    use crate::game::dev_dump;
    use crate::keys::copies::english_name;
    use crate::known::{Name, field};
    use crate::settings::DungeonKeys;

    #[test]
    fn a_key_copy_is_labelled_by_its_own_lines() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let label = |a: &ItemName| crate::names::name_label(&romfs, a).unwrap();
        assert!(label(crate::keys::SMALL).is_some());
        let ring = super::ring(Dungeon::BottomOfTheWell);
        assert_eq!(label(&ring), Some(format!("{ring}_Name")));
        let boss = super::boss_copy(Dungeon::ForestTemple);
        assert_eq!(label(&boss), Some(format!("{boss}_Name")));
        let beans = crate::known::ours::name::MAGIC_BEANS;
        for item in crate::known::ours().filter(|i| i != beans) {
            assert_eq!(label(&item), Some(format!("{item}_Name")));
        }
    }

    #[test]
    fn a_copy_s_text_names_its_dungeon_in_english_and_in_brackets_elsewhere() {
        use ounce_formats::{Msbt, Part};
        let Some(romfs) = dev_dump() else { return };
        let (forest, ganon) = (Dungeon::ForestTemple, Dungeon::GanonsCastle);
        let text = |s: &str| vec![Part::Text(s.into())];
        let (rings, singles) = (
            captions(&KeyModes::fixed(DungeonKeys::Rings), true.into(), false),
            captions(&KeyModes::fixed(DungeonKeys::Singles), false.into(), false),
        );
        let rels = crate::text::archives(&romfs).unwrap();
        assert_eq!(rels.len(), 16);
        for rel in rels {
            let data = romfs.read(&rel).unwrap();
            let read = |d: &[u8], file: &str| {
                let sarc = roead::sarc::Sarc::new(d).unwrap();
                Msbt::parse(sarc.get_data(file).unwrap()).unwrap()
            };
            let pouch = format!("{POUCH_TEXT}.msbt");
            let (old, places) = (read(&data, &pouch), read(&data, crate::names::AREAS));
            let line = |m: &Msbt, label: String| m.get(&label).unwrap().unwrap();
            let ring_text = read(&crate::text::copied(&data, &rel, &rings).unwrap(), &pouch);
            let single_text = read(&crate::text::copied(&data, &rel, &singles).unwrap(), &pouch);
            let (small, boss_key) = (SMALL.get(), BOSS.get());
            // Every language keeps the game's own captions but a ring's
            // and a single key's in English.
            assert_eq!(
                line(&ring_text, format!("{}_GetCaption", boss_copy(forest))),
                line(&old, format!("{boss_key}_GetCaption")),
                "{rel}"
            );
            if crate::text::is_english(&rel) {
                let cases = [
                    (
                        &ring_text,
                        ring(forest),
                        "_GetMessage",
                        "You found the Forest Temple key ring!",
                    ),
                    (&ring_text, ring(forest), "_Name", "Forest Temple Key Ring"),
                    (
                        &ring_text,
                        ring(forest),
                        "_GetCaption",
                        "It holds every Forest Temple small key.",
                    ),
                    (
                        &ring_text,
                        ring(ganon),
                        "_Name",
                        "Ganondorf's Castle Key Ring",
                    ),
                    (
                        &ring_text,
                        ring(ganon),
                        "_GetMessage",
                        "You found Ganondorf's Castle key ring!",
                    ),
                    (
                        &ring_text,
                        boss_copy(ganon),
                        "_GetMessage",
                        "You found Ganondorf's Castle boss key!",
                    ),
                    (
                        &single_text,
                        ring(ganon),
                        "_GetMessage",
                        "You found Ganondorf's Castle small key!",
                    ),
                    (
                        &ring_text,
                        boss_copy(forest),
                        "_GetMessage",
                        "You found the Forest Temple boss key!",
                    ),
                    (
                        &ring_text,
                        boss_copy(ganon),
                        "_Name",
                        "Ganondorf's Castle Boss Key",
                    ),
                    (
                        &single_text,
                        ring(forest),
                        "_GetMessage",
                        "You found a Forest Temple small key!",
                    ),
                    (
                        &single_text,
                        ring(forest),
                        "_GetCaption",
                        "It unlocks one Forest Temple door.",
                    ),
                ];
                for (m, copy, part, want) in cases {
                    assert_eq!(
                        line(m, format!("{copy}{part}")),
                        text(want),
                        "{rel} {copy}{part}"
                    );
                }
                continue;
            }
            let code = crate::text::language_of(&rel);
            let wide = code.ends_with("zh") || code.ends_with("ja");
            let (open, close) = if wide { ("（", "）") } else { (" (", ")") };
            let bracketed = |source: String, place: &Name| {
                let mut want = line(&old, source);
                want.push(Part::Text(open.into()));
                want.extend(line(&places, place.get().into()));
                want.push(Part::Text(close.into()));
                // Adjacent text runs read back as one.
                want.into_iter()
                    .fold(Vec::new(), |mut out: Vec<Part>, part| {
                        match (out.last_mut(), part) {
                            (Some(Part::Text(last)), Part::Text(t)) => last.push_str(&t),
                            (_, part) => out.push(part),
                        }
                        out
                    })
            };
            let cases = [
                (
                    &ring_text,
                    ring(forest),
                    "_GetMessage",
                    small,
                    area::FOREST_TEMPLE,
                ),
                (
                    &ring_text,
                    ring(forest),
                    "_Name",
                    small,
                    area::FOREST_TEMPLE,
                ),
                (&ring_text, ring(ganon), "_Name", small, area::GANON_CASTLE),
                (
                    &ring_text,
                    boss_copy(forest),
                    "_GetMessage",
                    boss_key,
                    area::FOREST_TEMPLE,
                ),
                (
                    &single_text,
                    ring(forest),
                    "_GetMessage",
                    small,
                    area::FOREST_TEMPLE,
                ),
            ];
            for (m, copy, part, template, place) in cases {
                let want = bracketed(format!("{template}{part}"), place);
                assert_eq!(line(m, format!("{copy}{part}")), want, "{rel} {copy}{part}");
            }
            assert_eq!(
                line(&ring_text, format!("{}_GetCaption", ring(forest))),
                line(&old, format!("{small}_GetCaption")),
                "{rel}"
            );
        }
    }

    #[test]
    fn each_copy_credits_its_dungeon_s_flag_or_counter() {
        if crate::game::no_names() {
            return;
        }
        let bosses = DUNGEONS.iter().filter(|d| d.boss_key()).count();
        assert_eq!(
            credits(true.into(), &KeyModes::fixed(DungeonKeys::Start), false).len(),
            bosses
        );
        assert_eq!(
            credits(false.into(), &KeyModes::fixed(DungeonKeys::Rings), false).len(),
            DUNGEONS.len()
        );
        assert!(credits(false.into(), &KeyModes::fixed(DungeonKeys::Vanilla), false).is_empty());
        // The Fortress copy, one more on its counter, as `probe data` names it.
        let fortress = credits(false.into(), &KeyModes::fixed(DungeonKeys::Vanilla), true);
        assert_eq!(
            fortress,
            [(
                super::fortress(),
                Credit::Add(crate::saved::FORTRESS_KEYS.id(), 1)
            )]
        );
        let forest = Dungeon::ForestTemple;
        let credits = credits(true.into(), &KeyModes::fixed(DungeonKeys::Rings), false);
        let of = |name: ItemName| credits.iter().find(|(n, _)| *n == name).map(|c| c.1);
        // The Forest Temple's, as `probe data` names them.
        assert_eq!(of(boss_copy(forest)), Some(Credit::Bool(0x4273_33a0)));
        assert_eq!(
            of(ring(forest)),
            Some(Credit::Int(crate::saved::FOREST_TEMPLE_KEYS.id(), 5))
        );
        let singles = super::credits(true.into(), &KeyModes::fixed(DungeonKeys::Singles), false);
        let one = singles
            .iter()
            .find(|(n, _)| *n == ring(forest))
            .map(|c| c.1);
        assert_eq!(
            one,
            Some(Credit::Add(crate::saved::FOREST_TEMPLE_KEYS.id(), 1))
        );
    }

    /// The hook gives the keys found what a copy credits to the keys held.
    #[test]
    fn the_hook_pairs_each_place_s_held_counter_with_its_found_one() {
        use crate::saved::Saved;
        if crate::game::no_names() {
            return;
        }
        let counter = |name: String| Saved::at(ounce_formats::murmur3(name));
        let pairs =
            KeyPlace::all().map(|p| (counter(small_flag(p)), counter(crate::keys::found_flag(p))));
        assert!(pairs.eq(zootr_hook::small_keys::COUNTERS));
        let boss = counter(boss_flag(Dungeon::ForestTemple));
        assert_eq!(zootr_hook::small_keys::found(boss), None);
    }

    #[test]
    fn a_mixed_seed_fills_its_ring_dungeons_counter_and_ticks_the_rest_one_a_key() {
        if crate::game::no_names() {
            return;
        }
        let modes = KeyModes::roll(DungeonKeys::Mixed, 7);
        let sets = sets(true.into(), &modes, false);
        let mixed = modes.rings().len();
        assert!(mixed > 0 && mixed < DUNGEONS.len(), "seed 7 rolls one way");
        for d in DUNGEONS {
            let counter = small_flag(d);
            let found = sets.iter().find(|(name, _)| *name == ring(d));
            let want = match modes.mode(d) {
                KeyMode::Rings => Sets::Int(counter, d.keys() as i32),
                KeyMode::Singles => Sets::Add(counter, 1),
            };
            assert_eq!(found.map(|(_, sets)| sets), Some(&want), "{d}");
        }
    }

    #[test]
    fn a_mixed_seed_names_each_copy_after_its_own_dungeon_s_mode() {
        let modes = KeyModes::roll(DungeonKeys::Mixed, 7);
        for d in DUNGEONS {
            let (_, english) = english_name(&ring(d), &modes).unwrap();
            let want = match modes.mode(d) {
                KeyMode::Rings => "{} Key Ring",
                KeyMode::Singles => "{} Small Key",
            };
            assert_eq!(english, want, "{d}");
        }
    }

    #[test]
    fn every_dungeon_with_keys_has_a_color() {
        // A song's color comes from its name.
        if crate::game::no_names() {
            return;
        }
        for d in DUNGEONS {
            assert!(key_color(d.into()).is_some(), "{d}");
        }
    }

    #[test]
    fn copies_are_named_as_long_as_their_host() {
        if crate::game::no_names() {
            return;
        }
        for look in [&SMALL_LOOK, &BOSS_LOOK, &RING_LOOK] {
            assert_eq!(
                look.name(KeyPlace::Fortress.number()).len(),
                look.host.len()
            );
        }
    }

    #[test]
    fn each_dungeon_s_keys_name_its_copies() {
        let Some(romfs) = dev_dump() else { return };
        let (mut per_dungeon, mut bosses) = (HashMap::new(), HashMap::new());
        for rel in checks::banc_files(&romfs).unwrap() {
            let mut doc = checks::load_banc(&romfs, &rel).unwrap();
            let mut plain = doc.root.clone();
            swap(&rel, &mut plain, false).unwrap();
            for actor in checks::actors(&plain).unwrap() {
                let held = actor.look(crate::checks::DYNAMIC);
                let held = held
                    .and_then(|d| checks::str_field(d, DROP_ACTOR))
                    .unwrap_or("");
                assert!(!held.starts_with(BOSS_LOOK.copy), "{rel} without the hook");
            }
            let swapped = swap(&rel, &mut doc.root, true).unwrap();
            let Some(d) = dungeon_of(&rel) else {
                assert_eq!(swapped, 0, "{rel}");
                continue;
            };
            *per_dungeon.entry(d).or_insert(0) += swapped;
            for actor in checks::actors(&doc.root).unwrap() {
                let gyaml = checks::str_field(actor, GYAML);
                assert_ne!(gyaml, Some(SMALL_LOOK.host.as_ref()), "{rel}");
                let held = actor.look(crate::checks::DYNAMIC);
                let held = held.and_then(|d| checks::str_field(d, DROP_ACTOR));
                for key in [SMALL, BOSS] {
                    assert_ne!(held, Some(key.as_ref()), "{rel}");
                }
                *bosses.entry(d).or_insert(0) += usize::from(held == Some(&*boss_copy(d)));
            }
        }
        for d in DUNGEONS {
            assert!(per_dungeon[&d] > 0, "no keys swapped in {d}");
            assert_eq!(bosses[&d], usize::from(d.boss_key()), "{d}'s boss key");
        }
    }

    /// The Forest Temple's copies and the Fortress's, their keys dealt as
    /// `keys` has them.
    fn forest(romfs: &Romfs, keys: &KeyModes, tag: &str) -> (scratch::Scratch, Tables) {
        let dir = scratch::dir(&format!("zootr-{tag}-{keys:?}"));
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let mut tables = Tables::load(romfs).unwrap();
        let only = [Dungeon::ForestTemple];
        write_for(
            &only,
            romfs,
            &mut builder,
            &mut tables,
            true.into(),
            keys,
            true,
        )
        .unwrap();
        builder.finish().unwrap();
        (dir, tables)
    }

    #[test]
    fn a_copy_s_pack_built_in_memory_is_the_one_the_seed_writes() {
        let Some(romfs) = dev_dump() else { return };
        for keys in [
            KeyModes::fixed(DungeonKeys::Rings),
            KeyModes::fixed(DungeonKeys::Singles),
        ] {
            let (dir, _) = forest(&romfs, &keys, "copy-pack");
            let temple = Dungeon::ForestTemple;
            for copy in [ring(temple), boss_copy(temple), fortress()] {
                let rel = pack_file(&copy);
                let bytes = crate::game::read_built(&romfs, &dir, &rel);
                let written = ActorPack::from_bytes(&copy, bytes.to_vec()).unwrap();
                let built = copy_pack(&romfs, &copy, &keys).unwrap().unwrap();
                assert_eq!(built.files(), written.files(), "{copy} {keys:?}");
                for f in built.files() {
                    assert_eq!(built.raw(&f), written.raw(&f), "{copy} {keys:?}: {f}");
                }
            }
            let hookshot = copy_pack(&romfs, item::HOOKSHOT, &keys).unwrap();
            assert!(hookshot.is_none());
        }
    }

    #[test]
    fn a_shelved_copy_measures_as_the_key_it_copies() {
        use crate::heights::{self, Role, UPRIGHT};
        let Some(romfs) = dev_dump() else { return };
        let goods = ActorPack::load(&romfs, item::SHOP_DEKU_STICK).unwrap();
        let pose = crate::standins::TOKEN_POSE.to_string();
        let temple = Dungeon::ForestTemple;
        let hosts = [
            (ring(temple), SMALL_LOOK.host),
            (fortress(), SMALL_LOOK.host),
            (boss_copy(temple), BOSS_LOOK.host),
        ];
        for keys in [DungeonKeys::Singles, DungeonKeys::Rings].map(KeyModes::fixed) {
            let (_, tables) = forest(&romfs, &keys, "key-tints-hulls");
            let hull = |pack: &ActorPack| {
                let shown = heights::shown(&goods, pack, Role::Shelf, Some(&pose)).unwrap();
                shown.hull(&tables.actor, &pack.name).unwrap()
            };
            for (copy, host) in hosts.iter() {
                let made = copy_pack(&romfs, copy, &keys).unwrap().unwrap();
                let host = ActorPack::load(&romfs, host).unwrap();
                let (copied, own) = (hull(&made), hull(&host));
                let spans = (copied.span(&UPRIGHT), own.span(&UPRIGHT));
                assert_eq!(copied, own, "{copy} {keys:?}: {spans:?}");
            }
        }
    }

    #[test]
    fn each_copy_shows_its_own_model_from_its_own_file_and_a_ring_its_keys() {
        let Some(romfs) = dev_dump() else { return };
        let romfs = &romfs;
        // Some dungeons show a ring and some a single key.
        let keys = &KeyModes::roll(DungeonKeys::Mixed, 7);
        for mode in [KeyMode::Rings, KeyMode::Singles] {
            assert!(DUNGEONS.iter().any(|&d| keys.mode(d) == mode));
        }
        let dir = scratch::dir(&format!("zootr-key-tints-{keys:?}"));
        let mut builder = ModBuilder::new(romfs, &dir).unwrap();
        let mut tables = Tables::load(romfs).unwrap();
        write(romfs, &mut builder, &mut tables, true.into(), keys, false).unwrap();
        tint_thieves(romfs, &mut builder, &mut tables).unwrap();
        builder.finish().unwrap();
        let read = |rel: &str| crate::game::read_built(romfs, &dir, rel);
        let info = |name: &str| path_of(&ActorPack::load(romfs, name).unwrap(), MODEL).unwrap();
        let has = |bytes: &[u8], s: &str| bytes.windows(s.len()).any(|w| w == s.as_bytes());
        let fmdb = |name: &str| {
            let row = crate::actors::row(&tables.actor, name).unwrap();
            let fmdb = row.text(field::FMDB_NAME);
            fmdb.map(|s| s.to_string())
        };
        let key_vertices = |model: &str| {
            let shape = rings::SHAPE.replace(SMALL_LOOK.host.get(), model);
            let lods =
                ounce_formats::lods(&read(&crate::paths::model_path(model)), &shape).unwrap();
            lods[0].vertices.len()
        };
        let one = key_vertices(&SMALL_LOOK.name(1));
        for d in DUNGEONS {
            let n = KeyPlace::from(d).number();
            let small = SMALL_LOOK.name(n);
            let mut copies = vec![
                (chest_key(d), SMALL, small.clone()),
                (ItemName::of(&small), SMALL, small),
            ];
            if d.boss_key() {
                let boss = boss_copy(d);
                copies.push((boss, BOSS, boss.to_string()));
            }
            let ringed = keys.mode(d) == KeyMode::Rings;
            let shown = match keys.mode(d) {
                KeyMode::Rings => RING_LOOK.name(n),
                KeyMode::Singles => SMALL_LOOK.name(n),
            };
            let rings = d.keys() as usize * usize::from(ringed);
            assert!(key_vertices(&shown) >= one * rings.max(1), "{shown}");
            if rings > 0 {
                // The hoop, with any Triforces, weighs less than two keys.
                assert!(key_vertices(&shown) < one * (rings + 2), "{shown}");
                for kind in SMALL_LOOK.kinds {
                    assert!(
                        !read(&crate::paths::texture_path(&shown, kind)).is_empty(),
                        "{shown} {kind}"
                    );
                }
            }
            copies.push((ring(d), SMALL, shown));
            let credited = made(true, true.into(), false);
            for (copy, template, _) in &copies {
                let own = credited.iter().any(|(c, ..)| c == copy);
                let pouch = crate::actors::row(&tables.pouch, copy).unwrap();
                let deal = pouch.get(field::POUCH_SPECIAL_DEAL.get()).unwrap();
                let actor = crate::actors::row(&tables.actor, copy).unwrap();
                let called = actor.get(field::ACTOR_NAME.get()).unwrap();
                let called_is = if own { copy.get() } else { template.get() };
                assert_eq!(called.as_string().unwrap(), called_is, "{copy}");
                if own {
                    assert_eq!(
                        deal.as_string().unwrap(),
                        crate::actors::PLAIN_DEAL,
                        "{copy}"
                    );
                }
            }
            for (copy, template, model) in copies {
                assert!(
                    !read(&crate::paths::model_path(&model)).is_empty(),
                    "{model}"
                );
                assert_eq!(fmdb(&copy), Some(model), "{copy}");
                crate::actors::row(&tables.pouch, &copy).unwrap();
                let pack = read(&pack_file(&copy));
                let own = renamed(&info(template), &copy);
                assert!(has(&pack, &own), "{copy} has no ModelInfo of its own");
            }
        }
        let floor_info = info(SMALL_LOOK.host);
        let fortress = KeyPlace::Fortress;
        for k in 1..=fortress.keys() {
            let key = format!("{FORTRESS_KEY}{k:02}");
            assert_eq!(fmdb(&key), Some(SMALL_LOOK.name(fortress.number())));
            let pack = read(&pack_file(&key));
            assert!(has(&pack, &renamed(&floor_info, &key)), "{key}");
        }
    }
}
