//! What a seed puts at a placed holder ([`crate::holders::pickups`]): one
//! that holds something else than in the vanilla game gets a pickup for it,
//! a stand-in built on a pickup that gives a major item when no `Obj_*`
//! form exists.

pub use crate::holders::pickups::*;
use crate::known::{ItemName, item};

mod drops;
mod first_bag;
pub mod groups;
pub(crate) mod landing;
mod moves;
pub mod nodes;
pub mod seats;
pub mod shared;
mod stale;
pub mod steps;
pub mod taken;
pub mod trees;
pub mod water;
pub mod webs;

pub use drops::pickup_for;

/// Every actor a pickup stand-in is built on: placed, dropped, hovering.
pub const TEMPLATES: [&ItemName; 3] = [drops::TEMPLATE, drops::DROPPED, item::OBJ_TOKEN_GOLD];
pub use moves::{lifter_drops, lifters, moved, stand_ins, tabled, write};

/// Each stand-in's actor is this plus its holder's number.
const NEW: &str = "Obj_Rando_";

/// Whether `holder` stands once, whatever step of its item Link is due: a
/// tree or an enemy. Its first step's drop goes stale at once and leaves
/// the next ([`steps`]).
fn in_turn(holder: &str) -> bool {
    TREES.places(holder) || foes::is_foe(holder)
}

#[cfg(test)]
mod tests {
    use oot_api::Placement;
    use ounce_romfs::ActorPack;

    use super::drops::{DROPPED, LANDS, PLACED_ONLY, TEMPLATE};
    use super::*;
    use crate::actors::{Tables, model, own_pose, resolved};
    use crate::game::dev_dump;
    use crate::heights::{self, Role};
    use crate::jabu_body::{BODIES, MOTION};
    use crate::known::item;
    use crate::marks::{MARKED, SHRUBS};
    use crate::notes;
    use crate::settings::Setting;
    use crate::standins::{TOKEN_POSE, pose};

    #[test]
    fn only_a_dropped_template_and_the_drops_lands() {
        let Some(romfs) = dev_dump() else { return };
        let lands = |actor: &str| {
            let pack = ActorPack::load(&romfs, actor).unwrap();
            pack.files().iter().any(|f| f.starts_with(LANDS))
        };
        assert!(lands(DROPPED) && lands(item::OBJ_RUPEE_GREEN));
        assert!(!lands(TEMPLATE));
        assert!(PLACED_ONLY.iter().all(|p| !lands(p)));
    }

    #[test]
    fn whatever_a_holder_drops_falls() {
        let Some(romfs) = dev_dump() else { return };
        let motions = |actor: &str| {
            let pack = ActorPack::load(&romfs, actor).unwrap();
            let mut files = pack.files();
            files.retain(|f| f.starts_with(BODIES));
            let motion = |f: &String| resolved(&pack, f).unwrap().get(MOTION).cloned();
            files.iter().map(motion).collect::<Vec<_>>()
        };
        let falling = motions(DROPPED).pop().unwrap();
        let falls = |actor: &str| {
            let motions = motions(actor);
            !motions.is_empty() && motions.iter().all(|m| *m == falling)
        };
        assert!(PLACED_ONLY.iter().all(|p| !falls(p)));
        let new_game = crate::start_edits::new_game(&crate::settings::every_shuffle()).unwrap();
        let dropped: std::collections::BTreeSet<String> = (dealt(&romfs, &new_game).unwrap())
            .iter()
            .filter_map(|c| pickup_for(&c.item, true))
            .collect();
        assert!(dropped.len() > 5, "{dropped:?}");
        for actor in &dropped {
            assert!(falls(actor), "{actor} never falls");
        }
    }

    /// Each pickup lying loose is a check holding itself, dealt only with
    /// the loose items setting on: 186 rupee and heart placements, the
    /// Deku Tree's three underwater hearts and Lake Hylia's nut, seed and
    /// stick.
    #[test]
    fn a_loose_pickup_holds_itself_and_its_setting_deals_it() {
        let Some(romfs) = dev_dump() else { return };
        let loose = LOOSE.checks(&romfs).unwrap();
        assert_eq!(loose.len(), 192);
        assert!(loose.iter().all(|c| c.item == c.holder));
        let deals = |on: bool| {
            let mut settings = crate::settings::every_shuffle();
            settings.set(Setting::LooseItems, on);
            let new_game = crate::start_edits::new_game(&settings).unwrap();
            let dealt = dealt(&romfs, &new_game).unwrap();
            dealt.iter().filter(|c| LOOSE.holds(c)).count()
        };
        assert_eq!(deals(false), 0);
        assert_eq!(deals(true), 192);
    }

    /// The heart and rupee under each of the Deku Tree's three scrubs are
    /// its drops, not checks: no kind holds them, and loose items deal
    /// none of them.
    #[test]
    fn a_scrubs_drops_are_no_checks() {
        let Some(romfs) = dev_dump() else { return };
        let drops = scrub_drops::placements(&romfs).unwrap();
        assert_eq!(drops.len(), 6);
        // The 2F scrub's Recovery Heart, near the Slingshot room.
        assert!(drops.contains(&Placement::DekuTree2FScrubHeart.hash()));
        let every = every(&romfs).unwrap();
        assert!(every.iter().all(|c| !drops.contains(&c.hash)));
        let mut settings = crate::settings::every_shuffle();
        settings.set(Setting::LooseItems, true);
        let new_game = crate::start_edits::new_game(&settings).unwrap();
        let dealt = dealt(&romfs, &new_game).unwrap();
        assert!(dealt.iter().all(|c| !drops.contains(&c.hash)));
    }

    #[test]
    fn every_breakable_the_shuffle_deals_has_a_marked_copy() {
        use crate::pickups::{
            BUSHES, BUTTERFLIES, CRATES, FLYING_POTS, GRASS, HIVES, POTS, ROCKS, TREES,
        };
        let kinds = [
            &POTS,
            &FLYING_POTS,
            &CRATES,
            &ROCKS,
            &GRASS,
            &BUSHES,
            &TREES,
            &HIVES,
            &BUTTERFLIES,
        ];
        for host in kinds.iter().flat_map(|k| k.actors) {
            assert!(
                MARKED.iter().any(|(a, _)| a == host) || SHRUBS.contains(host),
                "{host}"
            );
        }
    }

    #[test]
    fn a_song_off_the_shelf_stands_up_in_its_medallions_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let song = ActorPack::load(&romfs, item::MELODY_WATER_SERENADE).unwrap();
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            let pose = pose(&tables.actor, &song, Role::Rest).unwrap();
            assert_eq!(pose, notes::pose(), "on {}", template.name);
        }
    }

    /// An ocarina a holder drops tilts in its own pose, as in a chest's
    /// get: its pack names no animations, so it played the template's,
    /// and lay flat on the ground and in its get (#912).
    #[test]
    fn an_ocarina_off_the_shelf_tilts_in_its_own_pose() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        for name in [item::OCARINA_FAIRY, item::OCARINA_TIME] {
            let ocarina = ActorPack::load(&romfs, name).unwrap();
            let own = own_pose(&model(&tables.actor, name).unwrap().unwrap());
            for template in crate::pickups::TEMPLATES {
                let template = ActorPack::load(&romfs, template).unwrap();
                let pose = pose(&tables.actor, &ocarina, Role::Rest).unwrap();
                assert_eq!(pose, own, "{name} on {}", template.name);
            }
        }
    }

    #[test]
    fn the_kokiri_sword_leans_off_the_shelf_as_the_master_sword_does() {
        let Some(romfs) = dev_dump() else { return };
        let tables = Tables::load(&romfs).unwrap();
        let lean = own_pose(item::WEAPON_SWORD_BIGGORON);
        let swords = [item::WEAPON_SWORD_KOKIRI, item::WEAPON_SWORD_MASTER]
            .map(|s| ActorPack::load(&romfs, s).unwrap());
        for template in crate::pickups::TEMPLATES {
            let template = ActorPack::load(&romfs, template).unwrap();
            // Its height against its length in the token's pose, where it
            // lies along its own Z.
            let aslant = |sword: &ActorPack| {
                let pose = pose(&tables.actor, sword, Role::Rest).unwrap();
                assert_eq!(pose, lean, "{} on {}", sword.name, template.name);
                let hull = |pose: &str| {
                    let shown = heights::shown(&template, sword, Role::Rest, Some(pose));
                    shown.unwrap().hull(&tables.actor, &sword.name).unwrap()
                };
                hull(&pose).reach(1) / hull(TOKEN_POSE).reach(2)
            };
            // The bottle's pose stood it on end (1.0), its own rolled it
            // aslant on the ground (#912).
            let [kokiri, master] = swords.each_ref().map(aslant);
            assert!((kokiri - master).abs() < 0.05, "on {}", template.name);
        }
    }
}
