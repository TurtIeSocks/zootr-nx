//! Boulders' and heavy rocks' checks. A broken boulder or a thrown rock
//! is gone for good (its key never resets), so its item can't be its
//! drop: a drop can roll off a ledge or into lava, and nothing is left to
//! break again. The item lies where the rock stood instead, until Link
//! takes it (maintainer, 2026-11-25): a seat, a copy of the rock's
//! placement under a fresh hash holding the item as a pickup lying loose
//! does, inside the rock until it breaks or is lifted away. A boulder
//! drops nothing.
//!
//! A stand-in seat is gone once taken by its own key, as a heart piece's
//! is. A seat holding a plain pickup, which may come back, stands until
//! its boulder's check is got (`picked::After::Seated`).
//!
//! A gold rock's seat stands only once Link has lifted the rock
//! ([`lifted`]), whatever it holds.

use std::collections::HashMap;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::Byml;

use super::moved;
use crate::checks::{self, DYNAMIC, Dropped, ItemCheck, TRANSLATE, copy_hash, hash_of, rehash};
use crate::gamedata::{GameData, Op};
use crate::holders::links::Links;
pub use crate::holders::pickups::seats::*;
use crate::known::field;
use crate::shows::{self, by_name, not};
use crate::world::Presence;

/// Where seats start among a placement's copies: well past any step's.
const SEAT: usize = 1 << 16;

/// Where step `k` of the item of the boulder placed as `of` lies.
pub fn seat(of: u64, k: usize) -> u64 {
    copy_hash(of, SEAT + k)
}

/// The field that keeps the holder placed as `of` from rolling its pack's
/// table: the empty table some boulders and the Gold Skulltula trees
/// already name.
pub fn no_drop(of: u64) -> String {
    format!("{of}.{DYNAMIC}.{}=None", field::DROP_DROP_TABLE)
}

/// A holder with a key that never resets, for a gold rock's seat to copy:
/// the rock has none.
const KEYED: Check = Check::GCMazeAdultSilverRock1;

/// The placement whose key the seat of the boulder placed as `of` copies.
pub fn keyed_as(of: u64) -> u64 {
    lifted(of).map_or(of, |_| KEYED.hash())
}

/// How far from its rock a seat lies flat, in metres along x and z, where
/// something else stands in the rock's middle.
const ASIDE: [(Check, [f32; 2]); 2] = [
    // A silver rupee: toward where Link stands as he lifts the rock.
    (Check::GanonsCastleFireTrialGoldRock, [0.9, -0.6]),
    // The cliff's face: toward the path.
    (Check::DMTFallingRocksPathRedBoulder, [-0.5, -0.5]),
];

/// How far from the rock placed as `of` its seat lies flat, along x and z.
pub fn aside(of: u64) -> [f32; 2] {
    let row = ASIDE.iter().find(|(rock, _)| rock.hash() == of);
    row.map_or([0.0; 2], |(_, by)| *by)
}

/// How far over its placement the ground at its seat lies, in metres, for
/// each rock not standing on it: the game sinks some into the floor, where
/// an item would lie unseen, and leaves some over it. The derive checks
/// each against the floor it reads (`nav::sunk`).
const GROUND: [(Check, f32); 53] = [
    (Check::BotWB2BasementBoulder4, -0.06),
    (Check::BotWB2BasementBoulder5, 0.11),
    (Check::BotWB2BasementBoulder7, 0.21),
    (Check::BotWB2BasementBoulder8, 0.36),
    (Check::DMCNearDekuScrubRedBoulder2, -0.77),
    (Check::DMCNearFireTempleRedBoulder1, -0.13),
    (Check::DMCNearFireTempleRedBoulder2, -0.07),
    (Check::DMCNearFireTempleRedBoulder3, -0.05),
    (Check::DMTAboveDodongosCavernRedBoulder, -0.11),
    (Check::DMTAboveSignpostsBoulder1, 0.15),
    (Check::DMTAboveSignpostsRedBoulder1, 0.24),
    (Check::DMTAboveSignpostsRedBoulder2, 0.64),
    (Check::DMTFallingRocksPathRedBoulder, -0.09),
    (Check::DMTNearDodongosCavernRedBoulder1, 0.06),
    (Check::DMTNearDodongosCavernRedBoulder2, 0.06),
    (Check::GCMazeAdultSilverRock3, 0.08),
    (Check::GCMazeAdultSilverRock5, 0.06),
    (Check::GCMazeAdultSilverRock6, 0.07),
    (Check::GCMazeAdultSilverRock7, 0.05),
    (Check::GCMazeAdultSilverRock17, 0.06),
    (Check::GCMazeBoulder3, 0.07),
    (Check::GCMazeBoulder5, 0.05),
    (Check::GCMazeBoulder6, 0.13),
    (Check::GCMazeBoulder7, 0.06),
    (Check::GCMazeChildSilverRock3, 0.08),
    (Check::GCMazeChildSilverRock5, 0.06),
    (Check::GCMazeChildSilverRock6, 0.07),
    (Check::GCMazeChildSilverRock7, 0.05),
    (Check::GCMazeChildSilverRock17, 0.06),
    (Check::GCMazeRedBoulder2, 0.08),
    (Check::GCMazeRedBoulder4, 0.10),
    (Check::GCMazeRedBoulder5, -0.06),
    (Check::GCUpperStaircaseBoulder1, 0.18),
    (Check::GCUpperStaircaseBoulder4, 0.08),
    (Check::GVBoulder, 0.50),
    (Check::GVNearChestRedBoulder1, 0.68),
    (Check::GVNearChestRedBoulder2, -0.11),
    (Check::GVNearChestRedBoulder3, 0.21),
    (Check::GVNearPillarRedBoulder1, 0.06),
    (Check::GVNearPillarRedBoulder2, -0.13),
    (Check::GVNearPillarRedBoulder3, -0.44),
    (Check::GVNearPillarRedBoulder4, 0.30),
    (Check::GVNearPillarRedBoulder5, 0.31),
    (Check::HFNearCowGrottoBoulder, 0.46),
    (Check::HFWestBoulder, 0.41),
    (Check::OGCGoldRock, -0.07),
    (Check::ZFAdultSilverRock1, 0.26),
    (Check::ZFAdultSilverRock2, 0.22),
    (Check::ZFAdultSilverRock3, 0.22),
    (Check::ZFChildSilverRock1, 0.26),
    (Check::ZFChildSilverRock2, 0.23),
    (Check::ZFChildSilverRock3, 0.22),
    (Check::ZRNearStormsGrottoBoulder1, 0.10),
];

/// How far over the rock placed as `of` the ground at its seat lies.
pub fn ground(of: u64) -> f32 {
    let row = GROUND.iter().find(|(rock, _)| rock.hash() == of);
    row.map_or(0.0, |(_, up)| *up)
}

/// The gate the rock placed as `of` keeps on its seats: once it's lifted,
/// if it's a gold one.
pub(crate) fn own_gate(of: u64) -> Option<Presence> {
    lifted(of).map(|flag| Presence {
        flag,
        negated: false,
    })
}

/// The BoolExp a gold rock's seat holding no steps stands by.
fn risen(seat: u64) -> String {
    format!("Rando_Risen_{seat}")
}

/// Every boulder's seats.
#[derive(Default)]
pub struct Seats {
    /// Each seat, by the boulder it copies.
    pub pairs: Vec<(u64, u64)>,
    /// The BoolExp each seat holding a plain pickup stands by, until its
    /// boulder's check is got. A step's seat stands by its step's gate
    /// (`pickups::steps`).
    gates: HashMap<u64, String>,
    /// The BoolExp each gold rock's seat stands by ([`risen`]), but a
    /// step's. Read eagerly, so the get of what lies there can't take it.
    risen: HashMap<u64, String>,
    pub exps: Vec<(String, Vec<Op>)>,
}

impl Seats {
    pub fn new(
        checks: &[ItemCheck],
        drops: &HashMap<u64, Dropped>,
        progressive: crate::progressive::Lines,
        gd: &GameData,
        links: &Links,
    ) -> Result<Self> {
        let mut seats = Self::default();
        let boulders: Vec<ItemCheck> = checks.iter().filter(|c| holds(c)).cloned().collect();
        for m in moved(&boulders, drops, progressive, links) {
            // Both ages use the same seat and the same stand-in, so a
            // native pickup remembers collection across eras as well.
            let boulders = std::iter::once(&m.of).chain(links.copies(m.of));
            seats.pairs.extend(boulders.map(|&of| (of, m.hash)));
            // A built stand-in keeps a key that never resets, so it's gone
            // once taken. Gated too, it went mid-get: the Mirror Shield's
            // get holds it while its take sets the gate, and the get hung.
            if m.step.is_some() {
                continue;
            }
            let got = crate::picked::got(m.of);
            match (own_gate(m.of), m.built()) {
                (None, true) => {}
                (None, false) => {
                    seats.gates.insert(m.hash, got);
                }
                (Some(own), built) => {
                    let lifted = shows::read(&own, gd)?;
                    let program = match built {
                        true => lifted,
                        false => shows::and(lifted, not(by_name(&got, Op::Exp))),
                    };
                    seats.exps.push((risen(m.hash), program));
                    seats.risen.insert(m.hash, risen(m.hash));
                }
            }
        }
        Ok(seats)
    }

    /// Place each seat in `root`, a map's doc: a copy of its boulder, under
    /// its own hash and without what makes it a boulder (its drop, scale
    /// and baked collision), standing until the check is got. Run before
    /// the step gates and the fields, which give each seat its gate and its
    /// pickup. Whether any was placed.
    pub fn place(&self, root: &mut Byml) -> Result<bool> {
        let Some(list) = checks::actor_list(root)? else {
            return Ok(false);
        };
        let mut new = Vec::new();
        for &(of, hash) in &self.pairs {
            let Some(boulder) = list.iter().find(|a| hash_of(a) == Some(of)) else {
                continue;
            };
            let mut seat = boulder.clone();
            rehash(&mut seat, hash)?;
            let map = seat.as_mut_map()?;
            for key in [DYNAMIC, "Scale", checks::BAKED] {
                map.remove(key);
            }
            if let Some(gate) = self.gates.get(&hash) {
                checks::gate(&mut seat, gate, true)?;
            }
            if let Some(gate) = self.risen.get(&hash) {
                checks::gate_eager(&mut seat, gate, false)?;
            }
            let [x, z] = aside(of);
            let by = [x, ground(of), z];
            if by != [0.0; 3] {
                let at = checks::vec3(&seat, TRANSLATE).context("a rock stands nowhere")?;
                let at = [0, 1, 2].map(|i| at[i] + by[i]);
                (seat.as_mut_map()?).insert(TRANSLATE.into(), checks::triple(at));
            }
            new.push(seat);
        }
        let placed = !new.is_empty();
        list.extend(new);
        Ok(placed)
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;
    use ounce_formats::murmur3;
    use zootr_hook::Spot;

    use super::*;
    use crate::checks::{GYAML, TRANSLATE, str_field};
    use crate::game::dev_dump;
    use crate::known::{actor, item};
    use crate::picked;
    use crate::pickups::steps::Steps;
    use crate::pickups::steps::tests::in_map;
    use crate::progressive::Lines;
    use crate::settings::{NewGame, Setting, Words};
    use crate::world::presence_of;

    /// A boulder in the adult Goron City.
    const BOULDER: u64 = Check::GCUpperStaircaseBoulder4.hash();
    /// A Death Mountain Crater boulder over a grotto, naming no drop table.
    const NO_TABLE: u64 = OVER_GROTTOS[0].hash();
    /// A red boulder only the child's Death Mountain Crater places. Most
    /// of the crater's stand in both ages' maps under one hash.
    const CHILD_RED: u64 = Check::DMCNearFireTempleRedBoulder2.hash();
    /// A silver rock in the child's and the adult's Goron City maze.
    const CHILD_SILVER: u64 = Check::GCMazeChildSilverRock1.hash();
    const ADULT_SILVER: u64 = Check::GCMazeAdultSilverRock1.hash();

    /// The boulder placed as `hash`, dealt `drops`, with every edit the
    /// seed makes to its map: the map, and the hook's spots in it.
    fn placed(hash: u64, drops: &HashMap<u64, Dropped>, lines: Lines) -> (Byml, Vec<Spot>, Steps) {
        let field = Some(no_drop(hash));
        let (steps, root, spots) = in_map(&BOULDERS, hash, drops, lines, &HashMap::new(), field);
        (root, spots, steps)
    }

    /// The one placement `hash` in `root`.
    fn one(root: &Byml, hash: u64) -> &Byml {
        let mut found = (checks::actors(root).unwrap().iter()).filter(|a| hash_of(a) == Some(hash));
        let a = found
            .next()
            .unwrap_or_else(|| panic!("no placement {hash}"));
        assert!(found.next().is_none(), "{hash} placed twice");
        a
    }

    fn dynamic(a: &Byml) -> Option<&Byml> {
        a.as_map().unwrap().get(DYNAMIC)
    }

    #[test]
    fn a_boulder_holds_its_item_in_a_seat_and_drops_nothing() {
        if dev_dump().is_none() {
            return;
        }
        let drops = HashMap::from([(BOULDER, Dropped::from(item::SHIELD_MIRROR))]);
        let (root, spots, _) = placed(BOULDER, &drops, Lines::climbing());
        let (boulder, lies) = (one(&root, BOULDER), one(&root, seat(BOULDER, 0)));
        // The boulder stays itself, minus its drop.
        assert_eq!(
            str_field(boulder, GYAML),
            Some(actor::OBJ_BROKEN_ROCK_A_01.get())
        );
        assert!(presence_of(boulder).is_none());
        let table = dynamic(boulder).and_then(|d| str_field(d, field::DROP_DROP_TABLE.get()));
        assert_eq!(table, Some("None"));
        // The seat lies on the ground there, a stand-in standing until taken.
        assert!(
            str_field(lies, GYAML)
                .unwrap()
                .starts_with(super::super::NEW)
        );
        let at = |a: &Byml| checks::vec3(a, TRANSLATE).unwrap();
        let [x, y, z] = at(boulder);
        assert_ne!(ground(BOULDER), 0.0);
        assert_eq!(at(lies), [x, y + ground(BOULDER), z]);
        for key in [DYNAMIC, "Scale", checks::BAKED] {
            assert!(!lies.as_map().unwrap().contains_key(key), "{key}");
        }
        assert!(
            presence_of(lies).is_none(),
            "a stand-in's key keeps it taken"
        );
        // The hook ticks the boulder's flag at the seat alone.
        assert_eq!(spots.len(), 1);
        assert_eq!(spots[0].placed, seat(BOULDER, 0));
        assert_eq!(spots[0].flag, murmur3(picked::flag(BOULDER)));
    }

    #[test]
    fn a_boulder_dealt_its_own_rupee_still_holds_it_in_a_seat() {
        if dev_dump().is_none() {
            return;
        }
        let (root, _, _) = placed(BOULDER, &HashMap::new(), Lines::climbing());
        let lies = one(&root, seat(BOULDER, 0));
        assert_eq!(str_field(lies, GYAML), Some(item::OBJ_RUPEE_GREEN.get()));
        // A rupee comes back, so the seat stands until the check is got.
        let gate = presence_of(lies).unwrap();
        assert_eq!((gate.flag, gate.negated), (picked::got(BOULDER), true));
    }

    #[test]
    fn a_boulder_dealt_a_line_shows_each_step_in_a_seat_of_its_own() {
        if dev_dump().is_none() {
            return;
        }
        let drops = HashMap::from([(BOULDER, Dropped::from(item::HOOKSHOT))]);
        let (root, spots, steps) = placed(BOULDER, &drops, Lines::climbing());
        assert!(steps.copies.is_empty(), "the seats copy the boulder");
        for k in 0..2 {
            let gate = presence_of(one(&root, seat(BOULDER, k))).unwrap();
            assert_eq!(gate.flag, crate::pickups::steps::gate(seat(BOULDER, k)));
            assert!(!gate.negated);
        }
        assert_eq!(spots.len(), 2);
    }

    /// A gold rock's seat waits for the lift whatever it holds: a stand-in,
    /// a plain pickup, which also goes once it's got, and each step.
    #[test]
    fn a_gold_rocks_item_shows_once_link_lifts_it() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let rock = Check::OGCGoldRock.hash();
        let lift = shows::read(&own_gate(rock).unwrap(), &gd).unwrap();
        let checks = GOLD_ROCKS.checks(&romfs).unwrap();
        let place = |drops: &HashMap<u64, Dropped>| {
            let (lines, module) = (Lines::climbing(), HashMap::new());
            let (steps, root, spots) = in_map(&GOLD_ROCKS, rock, drops, lines, &module, None);
            let seats = Seats::new(&checks, drops, lines, &gd, Links::apart()).unwrap();
            let exps: HashMap<_, _> = steps.exps.into_iter().chain(seats.exps).collect();
            assert_eq!(spots[0].flag, murmur3(picked::flag(rock)));
            (root, exps)
        };
        let gate = |root: &Byml, k| {
            let gate = presence_of(one(root, seat(rock, k))).unwrap();
            assert!(!gate.negated);
            gate.flag
        };
        let unpicked = not(by_name(&picked::got(rock), Op::Exp));

        let (root, exps) = place(&HashMap::from([(rock, item::SHIELD_MIRROR.into())]));
        assert_eq!(exps[&gate(&root, 0)], lift);
        assert!(presence_of(one(&root, rock)).is_none(), "the rock stays");

        let (root, exps) = place(&HashMap::new());
        assert_eq!(exps[&gate(&root, 0)], shows::and(lift.clone(), unpicked));

        let (root, exps) = place(&HashMap::from([(rock, item::HOOKSHOT.into())]));
        for k in 0..2 {
            assert!(exps[&gate(&root, k)].starts_with(&lift));
        }
    }

    /// The Fire Trial's lies clear of the silver rupee under its rock.
    #[test]
    fn the_seat_over_a_silver_rupee_lies_beside_it() {
        if dev_dump().is_none() {
            return;
        }
        let rock = Check::GanonsCastleFireTrialGoldRock;
        let (steps, root, _) = in_map(
            &GOLD_ROCKS,
            rock.hash(),
            &HashMap::new(),
            Lines::climbing(),
            &HashMap::new(),
            None,
        );
        assert!(steps.copies.is_empty());
        let at = |h| checks::vec3(one(&root, h), TRANSLATE).unwrap();
        let rupee = (checks::actors(&root).unwrap().iter())
            .filter(|a| str_field(a, GYAML) == Some(actor::OBJ_RUPEE_TOKEN_SILVER.get()))
            .filter_map(|a| checks::vec3(a, TRANSLATE))
            .map(|r| ounce_formats::vec3::dist(r, at(seat(rock.hash(), 0))))
            .fold(f32::MAX, f32::min);
        assert!((0.8..1.5).contains(&rupee), "{rupee} m");
    }

    /// A gold rock has no key to copy, so its seats copy one that lasts.
    #[test]
    fn a_gold_rocks_seat_copies_a_key_that_never_resets() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let resets: HashMap<u64, i64> = gd.key_resets().collect();
        for kind in [&GOLD_ROCKS, &SILVER_ROCKS] {
            for c in kind.checks(&romfs).unwrap() {
                assert_eq!(gd.has_key(c.hash), *kind == SILVER_ROCKS);
                assert_eq!(resets[&keyed_as(c.hash)], resets[&KEYED.hash()]);
            }
        }
    }

    /// The table some boulders already name is the string the seed writes.
    #[test]
    fn a_boulder_naming_no_table_names_it_as_the_seed_does() {
        let Some(romfs) = dev_dump() else { return };
        let checks = BOULDERS.checks(&romfs).unwrap();
        let check = checks.iter().find(|c| c.hash == NO_TABLE).unwrap();
        let doc = checks::load_banc(&romfs, &check.file).unwrap();
        let table = dynamic(one(&doc.root, NO_TABLE)).unwrap();
        assert_eq!(
            table.as_map().unwrap()[field::DROP_DROP_TABLE.get()],
            Byml::String("None".into())
        );
        assert!(no_drop(NO_TABLE).ends_with("Drop__DropTable=None"));
    }

    /// A boulder asks its tool, and a red boulder or silver rock only a
    /// child's map places can't be got while its tool is an adult's.
    #[test]
    fn a_boulder_asks_its_tool_and_a_childs_red_boulder_is_never() {
        let Some(romfs) = dev_dump() else { return };
        let book = crate::rules::Book::built_in().unwrap();
        let new_game = NewGame {
            on: Words::of([Setting::Rocks]),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        assert!(checks.iter().any(|c| c.hash == CHILD_RED));
        let ctx = crate::rules::Ctx::unrolled(&new_game);
        let world = crate::logic::World::build(&romfs, book, &ctx, &checks).unwrap();
        assert!(world.never(CHILD_RED));
        assert!(!world.never(BOULDER));
        // So with a silver rock: only the adult lifts one, for now.
        assert!(world.never(CHILD_SILVER));
        assert!(!world.never(ADULT_SILVER));
    }
}
