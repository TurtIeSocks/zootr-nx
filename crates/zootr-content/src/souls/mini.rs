//! Each soul's look: its boss, small ([`crate::small`]), as the enemy
//! dictionary shows it. The dictionary's actor for each boss names the
//! model and what it plays on it: a pose, and the bones it hides.

use anyhow::Result;
use ounce_romfs::{ActorPack, ModBuilder, Romfs};

use super::SOULS;
use crate::shown::Shown;
use crate::small::{Small, small};

/// What each mini boss's name starts with: ours, as `_Rando_` says, so
/// nothing looks for it in the dump.
const MINI: &str = "Item_Rando_SoulMini";

/// What the dictionary shows of soul `n`'s boss.
pub(super) fn shown(romfs: &Romfs, n: usize) -> Result<Shown> {
    Shown::of(&ActorPack::load(romfs, SOULS[n - 1].shown)?)
}

/// Soul `n`'s mini boss, made from the dump as [`write()`] writes it.
pub(super) fn mini(romfs: &Romfs, n: usize) -> Result<Small> {
    let shown = shown(romfs, n)?;
    small(romfs, &shown, named(n, shown.project.len()), None, None)
}

/// Soul `n`'s mini boss's name, as long as its boss's model's.
pub(super) fn name(romfs: &Romfs, n: usize) -> Result<String> {
    Ok(named(n, shown(romfs, n)?.project.len()))
}

/// A mini boss's name `len` long: [`MINI`] and soul `n`'s number.
fn named(n: usize, len: usize) -> String {
    format!("{MINI}{n:0width$}", width = len - MINI.len())
}

/// Writes soul `n`'s mini boss and gives its model's name.
pub(super) fn write(romfs: &Romfs, builder: &mut ModBuilder, n: usize) -> Result<String> {
    mini(romfs, n)?.write(builder)
}

#[cfg(test)]
mod tests {
    use ounce_formats::shapes_of;

    use super::*;
    use crate::game::dev_dump;
    use crate::shown::Anim;
    use crate::small::pivots;
    use crate::small::tests::assert_stands;

    /// Volvagia's flames turn about pivots that shrink with her.
    #[test]
    fn volvagias_pivots_shrink_with_her() {
        let Some(romfs) = dev_dump() else { return };
        let mini = mini(&romfs, 5).unwrap();
        let held: Vec<String> = (shapes_of(&mini.data).unwrap().into_iter())
            .flat_map(|s| pivots(&mini.data, &s.name, 0.6).unwrap())
            .collect();
        assert_eq!(held.len(), 3, "{held:?}");
    }

    /// Every boss's stand is asked of a whole seed (the suite's `looks`).
    #[test]
    fn a_mini_boss_stands_at_its_size_and_spins_about_its_middle() {
        let Some(romfs) = dev_dump() else { return };
        let mini = mini(&romfs, 1).unwrap();
        assert_eq!(mini.name.len(), shown(&romfs, 1).unwrap().project.len());
        assert_stands(&mini.data);
    }

    /// A pose the boss's archive lacks would bake it in its bind pose: it's
    /// refused.
    #[test]
    fn a_pose_the_archive_lacks_is_an_error() {
        let Some(romfs) = dev_dump() else { return };
        let (n, pose) = (1..=SOULS.len())
            .find_map(|n| {
                let shown = shown(&romfs, n).unwrap();
                let pose = shown.variations.into_iter().find(|v| v.kind == Anim::Pose);
                pose.map(|p| (n, p))
            })
            .unwrap();
        // The boss's model in the archive's place: a file without the pose.
        let model = romfs.read(&shown(&romfs, n).unwrap().model()).unwrap();
        let (dir, rel) = (scratch::dir("zootr-soul-pose"), pose.archive());
        let at = dir.join(&rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, romfs.dicts().compress(&rel, &model).unwrap()).unwrap();
        let lacking = romfs.layered(vec![dir.to_path_buf()]);
        let error = mini(&lacking, n).err().map(|e| format!("{e:#}"));
        assert!(
            error.as_deref().is_some_and(|e| e.contains(&pose.anim)),
            "{error:?}"
        );
    }
}
