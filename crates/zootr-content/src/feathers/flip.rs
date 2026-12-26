//! The front flip of the second jump Roc's Feather gives Link: his own
//! backflip played backwards, in an archive of its own at each age, so he
//! flips back as ever.

use std::f32::consts::PI;

use anyhow::{Context, Result};
use ounce_formats::{bases, fska, lone_clip, rename, rename_whole};
use ounce_romfs::{ModBuilder, Romfs};
use zootr_hook::FLIP;

use crate::actors::rewrite_with;
use crate::ageless_items::listed;
use crate::known::{ActorName, Name, actor, field};
use crate::paths::anim_file;

/// Each Link, and the archive with his backflip.
const LINKS: [(&ActorName, &Name); 2] = [
    (actor::PLAYER_CHILD, field::PLAYER_CHILD_01_ANIMATION),
    (actor::PLAYER_ADULT, field::PLAYER_ADULT_01_ANIMATION),
];
/// The archive's number, and what the flip's has in its place.
const NUMBER: (&str, &str) = ("01", "DJ");
/// He throws his head back to lead a backflip. Backwards, it would hang
/// until he lands and snap forward, so it leans half as far the other way:
/// he tucks his chin.
const TUCKED: [&Name; 2] = [field::NECK, field::HEAD];
const TUCK: f32 = -0.5;

/// Gives each Link the flip, once the mods are laid: it adds to the pack
/// they leave him.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    for (link, archive) in LINKS {
        let from = archive.get();
        let name = from.replacen(NUMBER.0, NUMBER.1, 1);
        let data = flip(&romfs.read(&anim_file(from))?)?;
        let data = rename(&data, from, &name)?;
        builder.add(&anim_file(&name), &data, &anim_file(from))?;
        let pack = builder.pack(link)?;
        let edit = listed(&pack, &pack.param()?, &[name])?;
        rewrite_with(builder, &pack, [edit])?;
    }
    Ok(())
}

/// The flip alone, out of an archive with a backflip.
fn flip(archive: &[u8]) -> Result<Vec<u8>> {
    let back = field::BACK_FLIP.get();
    let mut data = lone_clip(archive, back)?;
    let start = bases(&data, back)?.context("no backflip")?;
    fska::reverse(&mut data, back)?;
    for bone in TUCKED {
        let turn = (start.iter())
            .find(|(name, _)| name == bone.get())
            .and_then(|(_, base)| Some(base.rotate?[2]))
            .with_context(|| format!("no turn of {bone}"))?;
        // It rests at no turn or a half one, by how it's rigged.
        let rest = (turn / PI).round() * PI;
        fska::scale_turn(&mut data, back, bone.get(), rest, TUCK)?;
    }
    rename_whole(&data, back, FLIP.to_str()?)
}

#[cfg(test)]
mod tests {
    use ounce_formats::{animation_names, fska::frames};
    use ounce_romfs::ActorPack;

    use super::*;

    /// Each angle `bone` turns through about axis `i` over `clip`.
    fn turns(data: &[u8], clip: &str, bone: &Name, i: usize) -> Vec<f32> {
        let poses = frames(data, clip, bone.get()).unwrap().unwrap();
        poses.iter().map(|b| b.rotate.unwrap()[i]).collect()
    }

    /// How far `turns` go from the nearest half turn, each way.
    fn strays(turns: &[f32]) -> (f32, f32) {
        let rest = (turns[0] / PI).round() * PI;
        (turns.iter()).fold((0.0, 0.0), |(low, high), t| {
            (low.min(t - rest), high.max(t - rest))
        })
    }

    #[test]
    fn the_flip_is_the_backflip_backwards_with_the_chin_tucked() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (back, front) = (field::BACK_FLIP.get(), FLIP.to_str().unwrap());
        for (link, archive) in LINKS {
            let own = romfs.read(&anim_file(archive.get())).unwrap();
            let data = flip(&own).unwrap();
            assert_eq!(animation_names(&data), [front], "{link}");
            assert!(data.len() < 256 << 10, "{link}: {} bytes", data.len());
            let mut was = turns(&own, back, field::SKL_ROOT, 0);
            was.reverse();
            let now = turns(&data, front, field::SKL_ROOT, 0);
            assert_eq!(now.len(), was.len(), "{link}");
            for (now, was) in now.iter().zip(&was) {
                assert!((now - was).abs() < 1e-3, "{link}: {now}, not {was}");
            }
            for bone in TUCKED {
                let was = strays(&turns(&own, back, bone, 2));
                let now = strays(&turns(&data, front, bone, 2));
                let want = (TUCK * was.1, TUCK * was.0);
                let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
                assert!(
                    near(now.0, want.0) && near(now.1, want.1),
                    "{link}'s {bone}: {now:?}, not {want:?}"
                );
            }
        }
    }

    #[test]
    fn each_link_lists_a_flip_of_his_own_and_keeps_his_backflip() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-front-flip");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        write(&romfs, &mut builder).unwrap();
        for (link, archive) in LINKS {
            let was = crate::heights::archives(&ActorPack::load(&romfs, link).unwrap()).unwrap();
            let now = crate::heights::archives(&builder.pack(link).unwrap()).unwrap();
            let name = archive.get().replacen(NUMBER.0, NUMBER.1, 1);
            assert_eq!(now.split_last().unwrap(), (&name, &was[..]), "{link}");
            let data = builder.read(&anim_file(&name)).unwrap();
            assert_eq!(animation_names(&data), [FLIP.to_str().unwrap()]);
            let own = anim_file(archive.get());
            assert!(builder.read(&own).unwrap() == romfs.read(&own).unwrap());
        }
    }
}
