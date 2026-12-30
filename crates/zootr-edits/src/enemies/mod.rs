//! Quiet enemies: drill and sweep seeds keep enemies out of the way, so
//! nothing grabs Link or knocks him back while the harness walks to a
//! holder and uses it. Each enemy stays placed, since logic graphs and
//! groups name it by hash, but it never shows (`checks::take_out`). An enemy a check needs stays: one that holds, sells or gives a
//! check, and one whose death a chest's gate reads, so the sweep beats it
//! for real. Specs: quiet enemies (2026-11-18), real enemy kills
//! (2026-11-19).

use std::collections::HashSet;

use anyhow::Result;
use ounce_formats::Byml;
use ounce_romfs::Romfs;

use crate::checks::{GYAML, actors_mut, hash_of, str_field, take_out};
use crate::known::{ActorName, actor};
use crate::pickups::foes;

pub mod shuffle;

/// Enemy kinds kept whole, each with its variants (a scrub's leaf). Their
/// checks carry no placement of theirs: a gift's, a Business Scrub's leaf,
/// or the Gerudo thieves', whose keys the carpenters' flow moves to each
/// thief once beaten (`fortress`).
const KEPT: [&ActorName; 6] = [
    actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF,
    actor::ENEMY_POE_BIG,
    actor::ENEMY_SCRUB_BUSINESS,
    actor::ENEMY_SCRUB_DEKU,
    actor::ENEMY_SCRUB_FOREST_STAGE,
    actor::ENEMY_SKULL_KID,
];

/// Whether the actor named `gyaml` is of `kind`, or a variant of it (a
/// scrub's leaf).
pub fn of_kind(gyaml: &str, kind: &ActorName) -> bool {
    (gyaml.strip_prefix(kind.get())).is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
}

/// Whether the actor named `gyaml` is an enemy of no kind kept whole.
pub fn quiet(gyaml: &str) -> bool {
    gyaml.starts_with(crate::actors::ENEMY) && !KEPT.iter().any(|k| of_kind(gyaml, k))
}

/// The enemy placements a seed keeps by hash: the `dealt` checks, every
/// check any setting deals (a Gold Skulltula, a thief's key, a flying
/// pot) but an enemy's own drop, every enemy a chest's gate reads, and
/// each of `steps`, a holder and its copy: only the step Link is due
/// stands, so with the copies gone nothing gives any other.
pub fn kept(romfs: &Romfs, dealt: &HashSet<u64>, steps: &[(u64, u64)]) -> Result<HashSet<u64>> {
    let mut out = dealt.clone();
    out.extend(steps.iter().map(|(_, copy)| *copy));
    let every = crate::start_edits::new_game(&crate::settings::every_shuffle())?;
    out.extend(
        crate::holders::roster::dealt(romfs, &every)?
            .iter()
            .filter(|c| !foes::holds(c))
            .map(|c| c.hash),
    );
    out.extend(crate::gates::enemies(romfs)?);
    Ok(out)
}

/// Keep out each enemy in `root` that isn't one of the `kept` placements.
/// Returns the hashes changed.
pub fn hide(root: &mut Byml, kept: &HashSet<u64>) -> Result<Vec<u64>> {
    let mut changed = Vec::new();
    for a in actors_mut(root)? {
        let Some(hash) = hash_of(a) else {
            continue;
        };
        if kept.contains(&hash) || !str_field(a, GYAML).is_some_and(quiet) {
            continue;
        }
        take_out(a)?;
        changed.push(hash);
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::checks::{NEVER, actors, gate, load_banc};
    use crate::known::{Name, area, field, map};

    fn room(gyamls: &[&str]) -> Byml {
        let placed = gyamls
            .iter()
            .enumerate()
            .map(|(i, g)| Byml::from_iter([("Hash", Byml::from(i as u64)), (GYAML, (*g).into())]));
        Byml::from_iter([("Actors", Byml::from(placed.collect::<Vec<_>>()))])
    }

    /// The flag actor `i` of `root` waits on, and whether it waits for it
    /// off.
    fn waits(root: &Byml, i: usize) -> Option<(String, bool)> {
        let gate = actors(root).unwrap()[i].as_map().unwrap();
        let gate = gate.get("Presence")?.as_map().unwrap();
        Some((
            gate[field::FLAG_NAME.get()]
                .as_string()
                .unwrap()
                .to_string(),
            gate[field::IS_NEGATION.get()].as_bool().unwrap(),
        ))
    }

    #[test]
    fn plain_enemies_wait_on_the_flag_and_the_rest_stay() {
        needs_names!();
        let thief = format!("{}_03", actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF.get());
        let mut root = room(&[
            "Enemy_FakeOcto",
            &thief,
            actor::ENEMY_SCRUB_BUSINESS_LEAF.get(),
            // A check, or one a gate reads, though an enemy.
            actor::ENEMY_FLYING_POT_SPIRIT_TEMPLE.get(),
            actor::ENEMY_SKULLTULA.get(),
            "Obj_FakeCrate",
        ]);
        let checks = HashSet::from([3]);
        assert_eq!(hide(&mut root, &checks).unwrap(), [0, 4]);
        assert_eq!(waits(&root, 0), Some((NEVER.into(), false)));
        assert_eq!(waits(&root, 4), Some((NEVER.into(), false)));
        assert!([1, 2, 3, 5].iter().all(|&i| waits(&root, i).is_none()));
    }

    #[test]
    fn an_enemy_s_own_presence_gives_way() {
        needs_names!();
        let mut root = room(&["Enemy_FakeOcto"]);
        let actor = &mut actors_mut(&mut root).unwrap()[0];
        gate(actor, "FakeRoom_Cleared", true).unwrap();
        assert_eq!(hide(&mut root, &HashSet::new()).unwrap(), [0]);
        assert_eq!(waits(&root, 0), Some((NEVER.into(), false)));
    }

    #[test]
    fn a_kept_kind_s_prefix_is_a_whole_word() {
        needs_names!();
        let near = format!("{}Fake", actor::ENEMY_POE_BIG.get());
        assert!(quiet(&near));
        assert!(!quiet(&format!("{}_FakeLeaf", actor::ENEMY_POE_BIG.get())));
    }

    #[test]
    fn the_shadow_temple_s_like_like_goes_and_its_gold_skulltulas_stay() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let rel = crate::placed::static_file(area::SHADOW_TEMPLE, map::SHADOW_TEMPLE);
        let mut root = load_banc(&romfs, &rel).unwrap().root;
        let of = |root: &Byml, kind: &Name| -> HashSet<u64> {
            let placed = actors(root).unwrap().iter();
            placed
                .filter(|a| str_field(a, GYAML) == Some(&**kind))
                .filter_map(hash_of)
                .collect()
        };
        let (like_likes, tokens) = (
            of(&root, actor::ENEMY_LIKE_LIKE),
            of(&root, actor::ENEMY_SKULLTULA_GOLD),
        );
        assert_eq!((like_likes.len(), tokens.len()), (1, 5));
        let kept = kept(&romfs, &HashSet::new(), &[]).unwrap();
        let hidden: HashSet<u64> = hide(&mut root, &kept).unwrap().into_iter().collect();
        assert!(like_likes.is_subset(&hidden));
        assert!(tokens.is_disjoint(&hidden));
        // The two Gibdos whose deaths raise a chest.
        let gibdos = of(&root, actor::ENEMY_GIBDO);
        assert!(gibdos.intersection(&kept).count() >= 2);
        assert!(gibdos.intersection(&kept).all(|h| !hidden.contains(h)));
    }

    #[test]
    fn a_gold_skulltula_s_later_steps_stay() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let of = Check::DekuTree3FGSCompassRoom.hash();
        let copy = crate::checks::copy_hash(of, 1);
        let kept = kept(&romfs, &HashSet::new(), &[(of, copy)]).unwrap();
        assert!(kept.contains(&of) && kept.contains(&copy));
    }

    #[test]
    fn the_fortress_keeps_its_four_thieves() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let kept = kept(&romfs, &HashSet::new(), &[]).unwrap();
        let mut thieves = 0;
        for (rel, doc) in
            crate::checks::load_bancs(&romfs, crate::checks::banc_files(&romfs).unwrap())
        {
            if !rel.contains(map::GERUDO_FORTRESS_ADULT.get()) {
                continue;
            }
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            let hidden: HashSet<u64> = hide(&mut root, &kept).unwrap().into_iter().collect();
            for a in actors(&root).unwrap() {
                let thief = str_field(a, GYAML)
                    .is_some_and(|g| g.starts_with(actor::ENEMY_MIDDLE_BOSS_GERUDO_THIEF.get()));
                if thief {
                    thieves += 1;
                    assert!(!hidden.contains(&hash_of(a).unwrap()));
                }
            }
        }
        assert_eq!(thieves, 4);
    }

    #[test]
    fn jabus_stinger_room_keeps_the_stingers_its_chest_waits_on() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        // The room 9 Stingers, whose deaths raise its chest.
        const STINGERS: [Check; 4] = [
            Check::Jabu1FBoomerangRoomStinger1,
            Check::Jabu1FBoomerangRoomStinger3,
            Check::Jabu1FBoomerangRoomStinger4,
            Check::Jabu1FBoomerangRoomStinger2,
        ];
        const CHEST: u64 = Check::Jabu1FBoomerangChest.hash();
        let gate = crate::gates::trace(&romfs).unwrap();
        let gate = gate.iter().find(|g| g.hash == CHEST).unwrap();
        let read: Vec<_> = gate
            .expr
            .atoms()
            .into_iter()
            .map(|a| format!("{a:?}"))
            .collect();
        let kept = kept(&romfs, &HashSet::new(), &[]).unwrap();
        for s in STINGERS.map(|p| p.hash()) {
            assert!(kept.contains(&s), "{s} not kept; the gate reads {read:?}");
        }
    }
}
