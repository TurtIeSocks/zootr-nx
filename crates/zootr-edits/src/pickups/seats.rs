//! Boulders', heavy rocks' and cracked walls' checks. A broken boulder,
//! rock or wall is gone for good (its key never resets), so its item can't
//! be its drop: a drop can roll off a ledge or into lava, and nothing is left to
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
//! ([`lifted`]), whatever it holds. A cracked wall's stands only once the
//! wall is broken ([`broken`]), and read lazily: its model leaves a gap
//! along its bottom middle, and an eager gate leaves the seat loaded there,
//! asleep and untakeable but in plain sight through the gap (seen at three
//! walls, 2027-01-01). A lazy gate takes it away until the wall breaks.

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
/// Link can't take it from the rock's middle.
const ASIDE: [(Check, [f32; 2]); 5] = [
    // A silver rupee: toward where Link stands as he lifts the rock.
    (Check::GanonsCastleFireTrialGoldRock, [0.9, -0.6]),
    // The cliff's face: toward the path.
    (Check::DMTFallingRocksPathRedBoulder, [-0.5, -0.5]),
    // A cracked floor opens a hole: onto its edge, where Link swings.
    (Check::DodongosCavern1FBeforeBossCrackedFloor, [0.0, -4.0]),
    (Check::FireTemple3FBoulderMazeCrackedFloor, [-3.2, 0.0]),
    // High up in the wall, out of reach: to the room's floor below.
    (Check::SpiritTemple2FLizalfosSunRoomWall, [2.25, 0.0]),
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
const GROUND: [(Check, f32); 85] = [
    (Check::BotWB2BasementBoulder4, -0.06),
    (Check::BotWB2BasementBoulder5, 0.11),
    (Check::BotWB2BasementBoulder7, 0.21),
    (Check::BotWB2BasementBoulder8, 0.36),
    (Check::ColossusGreatFairyFountainWall, 0.21),
    (Check::DMCGreatFairyFountainWall, 0.63),
    (Check::DMCNearDekuScrubRedBoulder2, -0.77),
    (Check::DMCNearFireTempleRedBoulder1, -0.13),
    (Check::DMCNearFireTempleRedBoulder2, -0.07),
    (Check::DMCNearFireTempleRedBoulder3, -0.05),
    (Check::DMTAboveDodongosCavernRedBoulder, -0.11),
    (Check::DMTAboveSignpostsBoulder1, 0.15),
    (Check::DMTAboveSignpostsRedBoulder1, 0.24),
    (Check::DMTAboveSignpostsRedBoulder2, 0.64),
    (Check::DMTChestWall, 0.27),
    (Check::DMTFallingRocksPathRedBoulder, -0.09),
    (Check::DMTGreatFairyFountainWall, 0.24),
    (Check::DMTNearDodongosCavernRedBoulder1, 0.06),
    (Check::DMTNearDodongosCavernRedBoulder2, 0.06),
    (Check::DMTNearKakarikoWall, 0.57),
    (Check::DodongosCavern1FBeforeBossCrackedFloor, 0.29),
    (Check::DodongosCavern1FEntranceWall, 0.25),
    (Check::DodongosCavern1FMainHallWall1, 0.29),
    (Check::DodongosCavern1FMainHallWall2, 0.37),
    (Check::DodongosCavern1FMainHallWall3, -0.05),
    (Check::DodongosCavern1FMainHallWall4, 0.13),
    (Check::DodongosCavern2FBladeRoomWall1, 0.14),
    (Check::DodongosCavern2FBladeRoomWall2, 0.40),
    (Check::DodongosCavern2FMainHallWall2, 0.15),
    (Check::DodongosCavern2FSkullEastEye, -0.42),
    (Check::DodongosCavern2FSkullWestEye, -0.43),
    (Check::DodongosCavern2FStaircaseWall1, -0.35),
    (Check::DodongosCavern2FStaircaseWall2, 0.24),
    (Check::FireTemple1FBigLavaRoomWall, 0.12),
    (Check::FireTemple3FBoulderMazeCrackedFloor, -0.07),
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
    (Check::GCMiddleFloorWall1, 0.38),
    (Check::GCMiddleFloorWall2, 0.16),
    (Check::GCMiddleFloorWall3, 0.17),
    (Check::GCMiddleFloorWall4, 0.29),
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
    (Check::GraveyardFairyFountainWall, 0.32),
    (Check::HCGardenWall, 0.23),
    (Check::HCStormsGrottoWall1, 0.18),
    (Check::HCStormsGrottoWall2, 0.38),
    (Check::HCStormsGrottoWall3, 0.23),
    (Check::HFNearCowGrottoBoulder, 0.46),
    (Check::HFWestBoulder, 0.41),
    (Check::OGCGoldRock, -0.07),
    (Check::ShadowTempleB3GibdoRoomWall, 0.39),
    (Check::ShadowTempleB4BoatRoomWall, 0.06),
    (Check::SpiritTemple2FLizalfosSunRoomWall, -4.85),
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

/// The program a wall keeps its seats by, for the wall placed as `of`, a
/// `holder` whose check is `check`: the hook's known Bool for the check,
/// which its known poll sets once the wall's key says it's broken. A wall's
/// model leaves a gap along its bottom middle, so an item lying where it
/// stood shows through it, and could be taken through the wall (maintainer,
/// 2027-01-01, smashable walls spec). A wall the game takes away by a gate of
/// its own, as it does the Hyrule Castle garden's once Link owns a Great
/// Fairy's gift, is open too: nothing is left to break, and its item would
/// never show. `None` for any other holder, whose model covers its seat. The
/// Bool is the seed's own, so it's read by name rather than through GameData,
/// which has no entry for it while the maps are being written.
pub(crate) fn broken(
    checks: &[ItemCheck],
    holder: &str,
    of: u64,
    check: u64,
    gd: &GameData,
) -> Result<Option<Vec<Op>>> {
    if !WALLS.places(holder) {
        return Ok(None);
    }
    let broken = by_name(&crate::picked::known_flag(check), Op::Bool);
    let own = checks.iter().find(|c| c.hash == of);
    Ok(Some(match own.and_then(|c| c.presence.clone()) {
        Some(Presence { flag, negated }) => {
            let gone = Presence {
                flag,
                negated: !negated,
            };
            shows::or(broken, shows::read(&gone, gd)?)
        }
        None => broken,
    }))
}

/// The BoolExp a seat holding no steps stands by: a gold rock's lift, or a
/// wall's break.
fn stands(seat: u64) -> String {
    format!("Rando_Stands_{seat}")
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
    /// The BoolExp each seat stands by ([`stands`]), but a step's: a gold
    /// rock's lift, or a wall's break, and whether the game reads it lazily.
    /// A gold rock's seat sits inside the rock's model, which hides it, so it
    /// can lie there asleep until the lift. A cracked wall's model leaves a
    /// gap, so its seat is read lazily and isn't in the map at all until the
    /// wall breaks.
    stands: HashMap<u64, (String, bool)>,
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
            let broken = broken(checks, m.holder, m.of, links.main(m.of), gd)?;
            let (own, lazy) = match (own_gate(m.of), broken) {
                (None, None) => {
                    // A plain pickup's seat stands until its check is got.
                    if !m.built() {
                        seats.gates.insert(m.hash, got);
                    }
                    continue;
                }
                (Some(own), _) => (shows::read(&own, gd)?, false),
                (_, Some(broken)) => (broken, true),
            };
            let program = match m.built() {
                true => own,
                false => shows::and(own, not(by_name(&got, Op::Exp))),
            };
            seats.exps.push((stands(m.hash), program));
            seats.stands.insert(m.hash, (stands(m.hash), lazy));
        }
        Ok(seats)
    }

    /// Place each seat in `root`, a map's doc: a copy of its boulder, under
    /// its own hash and without what makes it a boulder (its drop, scale
    /// and baked collision) or what it stood on (a gate of the game's own,
    /// which a cracked wall can carry: the Hyrule Castle garden's wall is
    /// gone once Link owns a Great Fairy's Gift of Improved Spin, and a seat
    /// standing on that would go with it, uncollected), standing until the
    /// check is got. Run before the step gates and the fields, which give
    /// each seat its gate and its pickup. Whether any was placed.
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
            // A seat stands by its own gate, never the one its holder stands
            // on: the copy sheds that too, or the two fight.
            for key in [DYNAMIC, "Scale", checks::BAKED, checks::PRESENCE] {
                map.remove(key);
            }
            if let Some(gate) = self.gates.get(&hash) {
                checks::gate(&mut seat, gate, true)?;
            }
            if let Some((gate, lazy)) = self.stands.get(&hash) {
                match lazy {
                    true => checks::gate(&mut seat, gate, false)?,
                    false => checks::gate_eager(&mut seat, gate, false)?,
                }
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

    /// Whether placement `a`'s gate is read lazily: the actor is made and
    /// taken away with the flag, rather than loaded asleep beside it.
    fn lazy(a: &Byml) -> bool {
        a.as_map().unwrap()["Presence"].as_map().unwrap()[field::IS_CHECK_LAZY.get()]
            .as_bool()
            .unwrap()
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
            let lies = one(root, seat(rock, k));
            let gate = presence_of(lies).unwrap();
            assert!(!gate.negated);
            gate.flag
        };
        let unpicked = not(by_name(&picked::got(rock), Op::Exp));

        let (root, exps) = place(&HashMap::from([(rock, item::SHIELD_MIRROR.into())]));
        assert_eq!(exps[&gate(&root, 0)], lift);
        assert!(presence_of(one(&root, rock)).is_none(), "the rock stays");
        assert!(!lazy(one(&root, seat(rock, 0))), "the rock hides its seat");

        let (root, exps) = place(&HashMap::new());
        assert_eq!(exps[&gate(&root, 0)], shows::and(lift.clone(), unpicked));
        assert!(!lazy(one(&root, seat(rock, 0))), "the rock hides its seat");

        let (root, exps) = place(&HashMap::from([(rock, item::HOOKSHOT.into())]));
        for k in 0..2 {
            assert!(exps[&gate(&root, k)].starts_with(&lift));
        }
    }

    /// A cracked wall in Dodongo's Cavern's entrance room.
    const WALL: u64 = Check::DodongosCavern1FEntranceWall.hash();

    /// The wall stays where it stands and its seat lies where it stood,
    /// physics off, under a fresh hash. The seat stands only once the wall
    /// is broken: its gate is the hook's known Bool for the check, which
    /// its known poll sets from the wall's own spot, and it goes once taken.
    #[test]
    fn a_walls_item_shows_once_the_wall_is_broken() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let checks = WALLS.checks(&romfs).unwrap();
        let (steps, root, spots) = in_map(
            &WALLS,
            WALL,
            &HashMap::new(),
            Lines::climbing(),
            &HashMap::new(),
            None,
        );
        assert!(steps.copies.is_empty(), "the seat copies the wall");
        let seats = Seats::new(
            &checks,
            &HashMap::new(),
            Lines::climbing(),
            &gd,
            Links::apart(),
        )
        .unwrap();
        let exps: HashMap<_, _> = steps.exps.into_iter().chain(seats.exps).collect();
        // The wall itself is untouched.
        let wall = one(&root, WALL);
        assert_eq!(str_field(wall, GYAML), Some(actor::WALL_CRACK.get()));
        assert!(presence_of(wall).is_none(), "the wall keeps standing");
        // Its seat is the rupee it brings, lying where it stood.
        let lies = one(&root, seat(WALL, 0));
        assert_eq!(str_field(lies, GYAML), Some(item::OBJ_RUPEE_GREEN.get()));
        for key in [DYNAMIC, "Scale", checks::BAKED] {
            assert!(!lies.as_map().unwrap().contains_key(key), "{key}");
        }
        // It stands by the wall's break, read lazily so nothing shows
        // through the gap, and goes once taken.
        let gate = presence_of(lies).unwrap();
        assert!(!gate.negated);
        assert!(lazy(lies), "the seat lies in the open until the blast");
        assert_eq!(
            exps[&gate.flag],
            shows::and(
                by_name(&picked::known_flag(WALL), Op::Bool),
                not(by_name(&picked::got(WALL), Op::Exp)),
            )
        );
        // The wall lists a spot no take matches, which the known poll reads.
        let spot = spots.iter().find(|s| s.placed == WALL).unwrap();
        assert_eq!(
            (spot.flag, spot.name, spot.held, spot.open),
            (0, 0, 0, false)
        );
        assert_eq!(spot.known, murmur3(picked::known_flag(WALL)));
        // Its seat's spot is the one a take ticks.
        let seat_spot = spots.iter().find(|s| s.placed == seat(WALL, 0)).unwrap();
        assert_eq!(seat_spot.flag, murmur3(picked::flag(WALL)));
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

    /// Every cracked wall's seat stands by its own gate, read lazily, so none
    /// of them lies in the open from the start.
    #[test]
    fn every_walls_seat_stands_by_its_break() {
        let Some(romfs) = dev_dump() else { return };
        for c in WALLS.checks(&romfs).unwrap() {
            let (_, root, _) = in_map(
                &WALLS,
                c.hash,
                &HashMap::new(),
                Lines::climbing(),
                &HashMap::new(),
                None,
            );
            let lies = one(&root, seat(c.hash, 0));
            let gate = presence_of(lies)
                .unwrap_or_else(|| panic!("{}'s seat stands from the start", c.hash));
            assert_eq!(
                (gate.flag, gate.negated),
                (stands(seat(c.hash, 0)), false),
                "{}",
                c.hash
            );
            assert!(lazy(lies), "{}'s seat shows through the gap", c.hash);
        }
    }

    /// The Hyrule Castle garden wall stands on a flag of the game's own: it's
    /// gone once Link owns a Great Fairy's Gift of Improved Spin. Its seat
    /// sheds that gate and stands by its own: the item shows once the wall is
    /// broken or that flag takes it away, and stays until Link takes it.
    #[test]
    fn a_walls_seat_sheds_the_gate_its_wall_stands_on() {
        let Some(romfs) = dev_dump() else { return };
        let wall = Check::HCGardenWall.hash();
        let check = WALLS
            .checks(&romfs)
            .unwrap()
            .into_iter()
            .find(|c| c.hash == wall)
            .unwrap();
        let doc = checks::load_banc(&romfs, &check.file).unwrap();
        let own = presence_of(one(&doc.root, wall)).expect("the game takes this wall out itself");
        assert!(own.negated);
        assert!(
            own.flag.ends_with(item::FAIRY_BLESS_MP.get()),
            "{}",
            own.flag
        );
        let (steps, root, _) = in_map(
            &WALLS,
            wall,
            &HashMap::new(),
            Lines::climbing(),
            &HashMap::new(),
            None,
        );
        assert!(steps.copies.is_empty(), "the seat copies the wall");
        let lies = one(&root, seat(wall, 0));
        let gate = presence_of(lies).unwrap();
        assert!(!gate.negated);
        assert_eq!(gate.flag, stands(seat(wall, 0)));
        assert!(lazy(lies));
        let gd = GameData::load(&romfs).unwrap();
        let program = broken(&[check], actor::WALL_CRACK.get(), wall, wall, &gd).unwrap();
        let gone = Presence {
            negated: false,
            ..own
        };
        let known = by_name(&picked::known_flag(wall), Op::Bool);
        let open = shows::or(known, shows::read(&gone, &gd).unwrap());
        assert_eq!(program, Some(open));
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
