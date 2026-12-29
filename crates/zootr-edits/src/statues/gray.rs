//! The gray of the people who stay while their soul is missing ([`mute`]).
//!
//! Each keeps their actor and their model, and gets two looks more: gray,
//! and their own colors again. The game sets a model's colors once, as it's
//! made, so the hook has it set them anew when their soul is found. It knows
//! the gray by its name, which says what they're gray for.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, Fields, Paint, materials, murmur3};
use ounce_romfs::{ActorPack, ModBuilder, Romfs, actor_path, pack_file, pack_path};
use zootr_hook::gray::PREFIX;

use super::look::{Look, fullest, model, stone};
use super::mute::{self, Muted};
use crate::actors::{ANIMATION, COMPONENTS, MODEL, Tables, doc, raw, renamed, resolved, with_ref};
use crate::known::{ActorName, ItemName, actor, field};
use crate::settings::NewGame;

/// `fmdb` in gray while `soul` is missing.
fn gray(fmdb: &str, soul: &ItemName) -> Look {
    let color = format!("{PREFIX}{:08x}", murmur3(mute::missing(soul)));
    Look {
        name: format!("{color}_{fmdb}"),
        color,
    }
}

/// `fmdb` in its own colors.
fn own(fmdb: &str) -> Look {
    let name = format!("Rando_Own_{fmdb}");
    Look {
        color: format!("{name}_Color"),
        name,
    }
}

/// What gives `model` back what `stone` takes.
fn restored(model: &[u8], stone: &[Paint]) -> Result<Vec<Paint>> {
    let all = materials(model)?;
    let back = |gray: &Paint| {
        let own = all.iter().find(|m| m.name == gray.material);
        let own = own.with_context(|| format!("no {}", gray.material))?;
        let samplers = own.samplers.iter().zip(&own.textures);
        let textures = samplers.filter(|(s, _)| gray.textures.iter().any(|(g, _)| g == *s));
        let params = own.params.iter();
        let params = params.filter(|(hash, _)| gray.params.iter().any(|(g, _)| g == hash));
        Ok(Paint {
            material: own.name.clone(),
            textures: textures.map(|(s, t)| (s.clone(), t.clone())).collect(),
            params: params.copied().collect(),
        })
    };
    stone.iter().map(back).collect()
}

/// Play `gray` over the colors `model` has, and those over `own`.
fn wear(model: &mut BymlMap, gray: &Look, own: &Look) -> Result<()> {
    let key = field::MODEL_VARIATION_ANIMS.get();
    let theirs = model.get(key).map(|a| a.as_array().map(<[Byml]>::to_vec));
    let mut anims = vec![gray.played()];
    anims.extend(theirs.transpose()?.unwrap_or_default());
    anims.push(own.played());
    model.insert(key.into(), Byml::Array(anims));
    Ok(())
}

/// Who takes all they don't say themselves from someone silent, and so has a
/// copy of that one's file in their pack.
const HEIRS: [(&ActorName, &[&ActorName]); 4] = [
    (
        actor::NPC_GERUDO_009,
        &[
            actor::NPC_GERUDO_010,
            actor::NPC_GERUDO_011,
            actor::NPC_GERUDO_012,
            actor::NPC_GERUDO_013,
            actor::NPC_GERUDO_014,
            actor::NPC_GERUDO_015,
            actor::NPC_GERUDO_016,
            actor::NPC_GERUDO_017,
            actor::NPC_GERUDO_018,
            actor::NPC_GERUDO_020,
        ],
    ),
    (actor::NPC_HYLIA_005_CHILD, &[actor::NPC_HYLIA_005_ADULT]),
    (actor::NPC_HYLIA_049_CHILD, &[actor::NPC_HYLIA_049_ADULT]),
    (
        actor::NPC_HYLIA_SOLDIER_009_CHILD,
        &[actor::NPC_HYLIA_SOLDIER_027_CHILD],
    ),
];

fn heirs(actor: &ActorName) -> &'static [&'static ActorName] {
    let found = HEIRS.iter().find(|(from, _)| *from == actor);
    found.map_or(&[], |(_, heirs)| heirs)
}

/// Give each silent person their two looks.
pub fn write(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    new_game: &NewGame,
) -> Result<()> {
    dress(romfs, builder, tables, &mute::muted(new_game))
}

fn dress(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    muted: &[Muted],
) -> Result<()> {
    // Before anyone's gray: an heir would take it with the rest.
    for heir in muted.iter().flat_map(|(actor, _)| heirs(actor)) {
        keep(builder, heir).with_context(|| format!("{heir}'s own look"))?;
    }
    for &who in muted {
        dye(romfs, builder, tables, who).with_context(|| format!("{}'s gray", who.0))?;
    }
    Ok(())
}

/// Give the actor file at `at` room for the parts it now names itself, where
/// it took them from another. Each costs the game more than its bytes, so
/// it's sized like the file in `pack` that holds the most.
fn room(
    builder: &mut ModBuilder,
    pack: &ActorPack,
    at: &str,
    had: usize,
    has: usize,
) -> Result<()> {
    let full = fullest(pack)?;
    let size = raw(pack, &full)?.len();
    builder.resize_like(at, had, has, &full, size)
}

/// Have `heir`'s own file name the model and animations they have now.
fn keep(builder: &mut ModBuilder, heir: &ActorName) -> Result<()> {
    let pack = builder.pack(heir.get())?;
    let refs = pack.param()?[COMPONENTS].as_map()?.clone();
    let at = actor_path(heir.get());
    let old = raw(&pack, &at)?;
    let like = BymlDoc::parse(&old)?;
    let mut param = like.root.as_map()?.clone();
    for key in [MODEL, ANIMATION] {
        let path = pack_path(refs.text(key).with_context(|| format!("no {key}"))?);
        param = with_ref(&param, key.get(), &path)?;
    }
    let new = doc(param, &like).to_binary();
    room(builder, &pack, &at, old.len(), new.len())?;
    let mut writer = pack.writer();
    writer.add_file(at, new);
    builder.write(&pack_file(heir.get()), &writer.to_binary())
}

fn dye(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    (actor, soul): Muted,
) -> Result<()> {
    let pack = builder.pack(actor.get())?;
    let refs = pack.param()?[COMPONENTS].as_map()?.clone();
    let info_at = pack_path(refs.text(MODEL).context("no model")?);
    let mut info = resolved(&pack, &info_at)?;
    let fmdb = info.text(field::FMDB_NAME).context("no fmdb")?;
    let (gray, own) = (gray(fmdb, soul), own(fmdb));
    let model = model(romfs, &info)?;
    let paints = stone(&model, false)?;
    own.write(builder, || restored(&model, &paints))?;
    gray.write(builder, || Ok(paints))?;

    wear(&mut info, &gray, &own)?;
    let anim_at = pack_path(refs.text(ANIMATION).context("no animations")?);
    let mut animation = resolved(&pack, &anim_at)?;
    for look in [&gray, &own] {
        look.carry(&mut animation)?;
    }

    let mut writer = pack.writer();
    let param_at = actor_path(actor.get());
    let old = raw(&pack, &param_at)?;
    let like = BymlDoc::parse(&old)?;
    let mut param = like.root.as_map()?.clone();
    // Files of their own: others share these, and the game keeps whichever
    // it loads first.
    for (key, at, map) in [(MODEL, info_at, info), (ANIMATION, anim_at, animation)] {
        let path = renamed(&at, &format!("{actor}_RandoGray"));
        let theirs = raw(&pack, &at)?;
        let bytes = doc(map, &BymlDoc::parse(&theirs)?).to_binary();
        builder.add_scaled_entry(&path, &at, theirs.len(), bytes.len())?;
        param = with_ref(&param, key.get(), &path)?;
        writer.add_file(path, bytes);
    }
    let new = doc(param, &like).to_binary();
    room(builder, &pack, &param_at, old.len(), new.len())?;
    writer.add_file(param_at.as_str(), new.as_slice());
    builder.write(&pack_file(actor.get()), &writer.to_binary())?;
    // The game keeps whichever copy it loads first.
    for heir in heirs(actor) {
        let mut writer = builder.pack(heir.get())?.writer();
        writer.add_file(param_at.as_str(), new.as_slice());
        builder.write(&pack_file(heir.get()), &writer.to_binary())?;
    }

    let mut rows = Ok(());
    tables.edit(actor.get(), |actor, game| {
        rows = (gray.carry(actor))
            .and_then(|()| own.carry(actor))
            .and_then(|()| wear(game, &gray, &own));
    })?;
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::actor;
    use crate::statues::people;

    /// Their own colors cover each thing the gray does, as the model has it.
    #[test]
    fn whatever_turns_gray_gets_its_color_back() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let pack = ActorPack::load(&romfs, actor::NPC_HYLIA_066_CHILD.get()).unwrap();
        let at = crate::actors::path_of(&pack, MODEL).unwrap();
        let model = model(&romfs, &resolved(&pack, &at).unwrap()).unwrap();
        let gray = stone(&model, false).unwrap();
        let own = restored(&model, &gray).unwrap();
        assert!(!gray.is_empty());
        for (g, o) in gray.iter().zip(&own) {
            assert_eq!(g.material, o.material);
            assert_eq!(g.textures.len(), o.textures.len());
            assert_eq!(g.params.len(), o.params.len());
            assert!(g != o, "{} never changes", g.material);
        }
    }

    /// The hook reads a gray's reason out of its name.
    #[test]
    fn a_grays_name_says_what_it_is_for() {
        let (_, soul) = people::muted().next().unwrap();
        let gray = gray("Fake", soul);
        let when = zootr_hook::gray::reason(gray.color.as_bytes());
        assert_eq!(when, Some(murmur3(mute::missing(soul))));
    }

    /// Whoever loads first, each has a look of their own: their gray if
    /// they're silent, else the one they had.
    #[test]
    fn a_gray_is_worn_by_nobody_else() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-gray");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let muted: Vec<_> = people::muted().collect();
        dress(&romfs, &mut builder, &mut tables, &muted).unwrap();
        let mut everyone: Vec<_> = muted.iter().map(|(actor, _)| *actor).collect();
        everyone.extend(HEIRS.iter().flat_map(|(_, heirs)| *heirs));
        for who in everyone {
            let silent = muted.iter().any(|(actor, _)| *actor == who);
            let before = ActorPack::load(&romfs, who.get()).unwrap();
            let after = builder.pack(who.get()).unwrap();
            for key in [MODEL, ANIMATION] {
                let had = crate::actors::path_of(&before, key).unwrap();
                let gray = renamed(&had, &format!("{who}_RandoGray"));
                let has = crate::actors::path_of(&after, key).unwrap();
                assert_eq!(has, if silent { gray } else { had }, "{who}");
                assert!(after.raw(&has).is_some(), "{who} has no {has}");
            }
        }
        for (from, heirs) in HEIRS {
            let at = actor_path(from.get());
            let theirs = raw(&builder.pack(from.get()).unwrap(), &at).unwrap();
            for heir in heirs {
                let copy = raw(&builder.pack(heir.get()).unwrap(), &at).unwrap();
                assert_eq!(copy, theirs, "{heir}'s copy of {from}");
            }
        }
    }

    /// Naming a part costs the game more than its bytes: sized by those alone,
    /// Talon's file ran out of room and the Market crashed as it loaded.
    #[test]
    fn a_file_that_names_more_parts_has_room_for_them() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-gray-room");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = Tables::load(&romfs).unwrap();
        let muted: Vec<_> = people::muted().collect();
        dress(&romfs, &mut builder, &mut tables, &muted).unwrap();
        let mut everyone: Vec<_> = muted.iter().map(|(actor, _)| *actor).collect();
        everyone.extend(HEIRS.iter().flat_map(|(_, heirs)| *heirs));
        for who in everyone {
            let pack = ActorPack::load(&romfs, who.get()).unwrap();
            let at = actor_path(who.get());
            let full = fullest(&pack).unwrap();
            let has = builder.entry(&at).unwrap();
            assert!(has >= builder.entry(&full).unwrap(), "{who} has {has}");
        }
    }
}
