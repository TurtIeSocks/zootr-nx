//! The hook's table of holders ([`Spot`]): what each drops, where it
//! stands and how far its drop may lie, so a take finds the holder it
//! dropped from.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::{Byml, murmur3};
use zootr_hook::Spot;

use super::{After, Holder, LYING, flag, known_flag};
use crate::checks::{self, GYAML, ItemCheck, TRANSLATE, hash_of, str_field, vec3};
use crate::foe_drops;
use crate::known::MapName;
use crate::pickups::seats;
use crate::pickups::{FLYING_POTS, GRASS, Kind, POTS, ROCKS, TALL_GRASS};

/// How far, in metres, a [`ROAMING`] holder's drop may lie from where it
/// stood ([`Spot::far`]), when its name is shared and [`alone`] can't let
/// it reach anywhere. A flying pot flies at Link and breaks where it hits
/// him: in the Spirit Temple's lobby that's up to 20 m from its stand, by
/// the door, and further when it misses him and flies on to the wall. A
/// rock carried a few steps and thrown downhill lands over 9 m from it.
pub(super) const ROAMING_REACH: u16 = 32;

/// The holders that can break away from where they stood: the pots that fly
/// at Link, and what he can carry off. Hyrule Field's grass isn't liftable, so
/// it stays where it stood.
pub(super) const ROAMING: [&Kind; 5] = [&FLYING_POTS, &POTS, &ROCKS, &GRASS, &TALL_GRASS];

/// How far, in metres, an enemy's drop may lie from where it was placed:
/// it's beaten wherever the fight takes it.
pub(super) const FOE_REACH: u16 = 64;

/// Each of `holders` placed in `root`, a Banc file's doc, as the hook's
/// table lists it: by what it drops, or what it is when it drops nothing
/// (Ruto's letter). A step's placement past a holder's own, or a boulder's
/// seat, among `copies` by the placement each copies, ticks its holder's
/// flag. A boulder itself holds nothing. A twinned holder's step copies
/// sit side by side ([`side_by_side`]). Run once the fields are written,
/// so each names the shuffled item. `map` is the one `root` places them in.
pub fn spots(
    map: &MapName,
    root: &Byml,
    holders: &[Holder],
    copies: &[(u64, u64)],
) -> Result<Vec<Spot>> {
    let by_hash: HashMap<u64, &Holder> = holders.iter().map(|h| (h.hash, h)).collect();
    // A seat both eras share copies two boulders: the first listed wins.
    let copied: HashMap<u64, u64> = copies.iter().rev().map(|&(of, c)| (c, of)).collect();
    let holder = |placed: u64| by_hash.get(copied.get(&placed).unwrap_or(&placed));
    let mut out = Vec::new();
    for actor in checks::actors(root)? {
        let Some(placed) = hash_of(actor) else {
            continue;
        };
        let Some(&h) = holder(placed) else {
            continue;
        };
        let Holder {
            hash,
            check,
            after,
            far,
            keyed,
            ..
        } = h;
        let at =
            vec3(actor, TRANSLATE).with_context(|| format!("holder {placed} stands nowhere"))?;
        if *after == After::Seated && placed == *hash {
            // A cracked wall lists a spot of its own, which no take matches:
            // the known poll reads its key and sets the Bool its seat stands
            // by (`pickups::seats::broken`).
            if seats::WALLS.places(str_field(actor, GYAML).unwrap_or_default()) {
                out.push(Spot {
                    flag: 0,
                    name: 0,
                    at: at.map(|v| v.round() as i16),
                    placed,
                    twin: 0,
                    held: 0,
                    far: 0,
                    follows: false,
                    known: murmur3(known_flag(*check)),
                    open: false,
                    map: Spot::map_hash(map.as_bytes()),
                });
            }
            continue;
        }
        let drop = crate::marks::dropped(actor).or_else(|| str_field(actor, GYAML));
        let drop = drop.with_context(|| format!("holder {placed} is nothing"))?;
        out.push(Spot {
            flag: murmur3(flag(*check)),
            name: Spot::name_hash(drop.as_bytes()),
            at: at.map(|v| v.round() as i16),
            placed,
            // The hook won't tick a twinned spot whose key says it's whole.
            twin: h.twin().filter(|_| *keyed).unwrap_or(0),
            held: h.held().map_or(0, murmur3),
            far: *far,
            follows: false,
            // Known-able: a breakable's break (Twin, Gone), an enemy's defeat
            // (Once) or a pickup lying in the open's reach (Taken). A boulder's seat,
            // Ruto's letter and a Skulltula are not. Nor is what lies in a
            // beaten enemy's place: it isn't there before the fight, so
            // coming near says nothing, and his room marks it at the kill.
            known: match after {
                After::Twin(_) | After::Gone | After::Once | After::Taken(_) => {
                    murmur3(known_flag(*check))
                }
                After::Seated | After::Deleted | After::Killed(_) | After::Lain => 0,
            },
            open: matches!(after, After::Taken(_)),
            map: Spot::map_hash(map.as_bytes()),
        });
    }
    Ok(side_by_side(out))
}

/// Each pickup lying in the open among `pieces` that isn't a holder — one
/// dealt what shows no step at a time, so it never stands until picked and
/// [`spots`] lists no spot for it — as the hook's table lists it: where it
/// lies on `map` and its [`known_flag`], which Link coming near sets
/// ([`Spot::revealed`]).
pub fn walkups(
    map: &MapName,
    root: &Byml,
    holders: &[Holder],
    pieces: &[ItemCheck],
) -> Result<Vec<Spot>> {
    let stands: HashSet<u64> = holders.iter().map(|h| h.hash).collect();
    let lying: HashSet<u64> = (pieces.iter())
        .filter(|c| LYING.iter().any(|k| k.holds(c)))
        .map(|c| c.hash)
        .collect();
    let mut out = Vec::new();
    for actor in checks::actors(root)? {
        let Some(placed) = hash_of(actor) else {
            continue;
        };
        if !lying.contains(&placed) || stands.contains(&placed) {
            continue;
        }
        let at =
            vec3(actor, TRANSLATE).with_context(|| format!("walk-up {placed} lies nowhere"))?;
        out.push(Spot {
            // No drop of its own: it *is* the item, taken by the game, so
            // it ticks no picked flag and matches no take ([`zootr_hook::nearest`]).
            flag: 0,
            name: 0,
            at: at.map(|v| v.round() as i16),
            placed,
            twin: 0,
            held: 0,
            far: 0,
            follows: false,
            known: murmur3(known_flag(placed)),
            open: true,
            map: Spot::map_hash(map.as_bytes()),
        });
    }
    Ok(out)
}

/// `spots`, each twinned holder's step copies moved up beside its first
/// and marked as following it, so the hook breaks them together
/// ([`zootr_hook::break_together`]). A holder's copies share its twin.
/// Its other age's copy doesn't, and breaks on its own. Every other spot
/// keeps its place.
fn side_by_side(spots: Vec<Spot>) -> Vec<Spot> {
    let mut out: Vec<Spot> = Vec::with_capacity(spots.len());
    for s in spots {
        let same = |o: &Spot| s.twin != 0 && o.twin == s.twin;
        match out.iter().rposition(same) {
            Some(i) => out.insert(i + 1, Spot { follows: true, ..s }),
            None => out.push(s),
        }
    }
    out
}

/// Adds a spot to `spots` for each step a tree's or an enemy's drop swaps
/// to where it lies, `chained` by the holder, beside the holder's own: a
/// take of any of them is the holder's.
pub fn chain(spots: &mut Vec<Spot>, chained: &[(u64, String)]) {
    for (of, actor) in chained {
        if let Some(i) = spots.iter().position(|s| s.placed == *of) {
            let step = Spot {
                name: Spot::name_hash(actor.as_bytes()),
                follows: spots[i].twin != 0,
                ..spots[i]
            };
            spots.insert(i + 1, step);
        }
    }
}

/// Let each of `spots` whose drop is a stand-in built for its holder
/// alone, among `stand_ins` (holder, actor), reach any distance
/// ([`zootr_hook::ANYWHERE`]): no other drop in the game bears its name,
/// so a take needn't ask where it lies. One sharing its 16-bit name hash
/// with another spot keeps its reach, unless it's an enemy's item and the
/// one lying in its place, which never stand together.
pub fn alone(spots: &mut [Spot], stand_ins: &[(u64, String)], holders: &[Holder]) {
    let lain = foe_drops::all_lain(holders);
    let built: HashSet<u16> = (stand_ins.iter())
        .map(|(_, actor)| Spot::name_hash(actor.as_bytes()))
        .collect();
    let mut count = HashMap::<u16, usize>::new();
    for s in spots.iter().filter(|s| !lain.contains(&s.placed)) {
        *count.entry(s.name).or_default() += 1;
    }
    for s in spots.iter_mut() {
        if built.contains(&s.name) && count.get(&s.name) == Some(&1) {
            s.far = zootr_hook::ANYWHERE;
        }
    }
}

/// The GameData entries the hook reads `spots` from: [`Spot::WORDS`] each, at
/// [`Spot::key`].
pub fn entries(spots: &[Spot]) -> Vec<(u32, u64)> {
    (spots.iter().zip(0..))
        .flat_map(|(s, i)| {
            (0..)
                .zip(s.words())
                .map(move |(w, v)| (Spot::key(i, w).id(), v))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use oot_api::Check;

    use super::super::tests::{moved, pool};
    use super::super::{holders, place};
    use super::*;
    use crate::checks::DROP_ACTOR;
    use crate::game::dev_dump;
    use crate::holders::links::Links;
    use crate::pickups::{BUTTERFLIES, CRATES, FIELD_GRASS, LOOSE_KEYS, MINI_BOSSES};

    #[test]
    fn a_holder_lists_its_flag_its_shuffled_drop_and_where_it_stands() {
        let Some(_) = dev_dump() else { return };
        let (romfs, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let rock = pieces.iter().find(|c| ROCKS.holds(c)).unwrap();
        let mut doc = checks::load_banc(&romfs, &rock.file).unwrap();
        let field = format!(
            "{}.Dynamic.{}=Obj_FakeStandIn_001",
            rock.hash,
            DROP_ACTOR.get()
        );
        place(&mut doc.root, &holders).unwrap();
        checks::set_fields(&mut doc.root, &[field]).unwrap();
        let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
        let mine = spots
            .iter()
            .find(|s| s.flag == murmur3(flag(rock.hash)))
            .unwrap();
        assert_eq!(mine.name, Spot::name_hash(b"Obj_FakeStandIn_001"));
        let actors = checks::actors(&doc.root).unwrap();
        let placed = actors
            .iter()
            .find(|a| hash_of(a) == Some(rock.hash))
            .unwrap();
        let at = vec3(placed, TRANSLATE).unwrap();
        assert_eq!(mine.at, at.map(|v| v.round() as i16));
        // Its take breaks its twin along with it.
        let rock_holder = holders.iter().find(|h| h.hash == rock.hash).unwrap();
        assert_eq!(After::Twin(mine.twin), rock_holder.after);
        assert_eq!(mine.placed, rock.hash);
        assert_eq!(mine.far, ROAMING_REACH);
        // Only a take on its own map is its.
        assert_eq!(mine.map, Spot::map_hash(b"FakeHill_Child"));
        assert!(!mine.open);
        // Twins aren't listed: one spot per holder in the file. A boulder's
        // is its seat's, placed with the seats.
        let here = holders
            .iter()
            .filter(|h| h.after != After::Seated)
            .filter(|h| {
                pieces
                    .iter()
                    .any(|c| c.hash == h.hash && c.file == rock.file)
            })
            .count();
        assert_eq!(spots.len(), here);
    }

    /// It turns without setting its key, so its key says it's whole when
    /// Link takes what it gave.
    #[test]
    fn a_butterflys_take_ticks_though_its_key_says_whole() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = BUTTERFLIES.checks(&romfs).unwrap();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let fly = &pieces[0];
        let mut doc = checks::load_banc(&romfs, &fly.file).unwrap();
        let drop = "Obj_FakeStandIn_001";
        let field = format!("{}.Dynamic.{}={drop}", fly.hash, DROP_ACTOR.get());
        place(&mut doc.root, &holders).unwrap();
        checks::set_fields(&mut doc.root, &[field]).unwrap();
        let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
        let mine = *spots.iter().find(|s| s.placed == fly.hash).unwrap();
        let at = mine.at.map(f32::from);
        let whole = |_| true;
        let (_, ticked) = zootr_hook::nearest(
            spots.into_iter(),
            drop.as_bytes(),
            at,
            mine.map,
            |_| false,
            whole,
        )
        .unwrap();
        assert_eq!(ticked, mine);
        // Its plain twin still waits for the next map load.
        assert_eq!(mine.held, murmur3(super::super::held(fly.hash)));
    }

    #[test]
    fn a_holder_that_breaks_off_its_spot_reaches_further_than_one_that_stays() {
        let Some(_) = dev_dump() else { return };
        let (_, pieces) = pool();
        let holders = holders(&pieces, &moved(&pieces), Links::apart());
        let far = |kind: &Kind| -> BTreeSet<u16> {
            let of: HashSet<u64> = (pieces.iter().filter(|c| kind.holds(c)))
                .map(|c| c.hash)
                .collect();
            (holders.iter().filter(|h| of.contains(&h.hash)))
                .map(|h| h.far)
                .collect()
        };
        for kind in [&FLYING_POTS, &POTS, &ROCKS, &GRASS, &TALL_GRASS] {
            assert_eq!(far(kind), [ROAMING_REACH].into());
        }
        assert_eq!(far(&CRATES), [0].into());
        assert_eq!(far(&FIELD_GRASS), [0].into());
    }

    #[test]
    fn a_stand_in_its_spot_alone_drops_reaches_anywhere() {
        let Some(romfs) = dev_dump() else { return };
        let spot = |flag, name: &str, far| Spot {
            flag,
            name: Spot::name_hash(name.as_bytes()),
            at: [0, 0, 0],
            placed: flag.into(),
            twin: 0,
            held: 0,
            far,
            open: false,
            follows: false,
            known: 0,
            map: 0,
        };
        let check = MINI_BOSSES.checks(&romfs).unwrap();
        let check = (check.into_iter()).find(|c| c.hash == Check::JabuB1BigOcto.hash());
        let foes = holders(&[check.unwrap()], &HashMap::new(), Links::apart());
        let mut spots = [
            spot(1, "Obj_FakeStandIn_001", ROAMING_REACH),
            spot(2, "Obj_FakeStandIn_002", 0),
            spot(3, "Obj_FakeStandIn_002", 0),
            spot(4, "Obj_FakeGreen", ROAMING_REACH),
            // One check's two spots, a child's and an adult's.
            spot(5, "Obj_FakeStandIn_003", 0),
            spot(5, "Obj_FakeStandIn_003", 0),
            // An enemy's, and what lies in its place.
            spot(6, "Obj_FakeStandIn_004", 0),
            Spot {
                placed: foe_drops::lain(Check::JabuB1BigOcto.hash()),
                ..spot(6, "Obj_FakeStandIn_004", 0)
            },
        ];
        let stand_ins = [1, 2, 3, 4].map(|n| (9, format!("Obj_FakeStandIn_00{n}")));
        alone(&mut spots, &stand_ins, &foes);
        let far: Vec<u16> = spots.iter().map(|s| s.far).collect();
        // Two spots sharing a name keep their reach, and a vanilla drop
        // only one spot holds can still drop elsewhere.
        let any = zootr_hook::ANYWHERE;
        assert_eq!(far, [any, 0, 0, ROAMING_REACH, 0, 0, any, any]);
    }

    #[test]
    fn a_holders_step_copies_sit_side_by_side_after_its_first() {
        let spot = |flag: u32, placed: u64, twin| Spot {
            flag,
            name: 0,
            at: [0; 3],
            placed,
            twin,
            held: 0,
            far: 0,
            open: false,
            follows: false,
            known: 0,
            map: 0,
        };
        // Holder 1's copies come last in the file. Holder 9 has no twin
        // (a Gold Skulltula), so its two spots stay apart and unmarked. 13 is
        // the other age's copy of holder 1, with a twin of its own.
        let spots = vec![
            spot(1, 10, 50),
            spot(9, 90, 0),
            spot(2, 20, 60),
            spot(9, 91, 0),
            spot(1, 13, 70),
            spot(1, 11, 50),
            spot(1, 12, 50),
        ];
        let out = side_by_side(spots);
        let order: Vec<_> = out.iter().map(|s| (s.placed, s.follows)).collect();
        assert_eq!(
            order,
            [
                (10, false),
                (11, true),
                (12, true),
                (90, false),
                (20, false),
                (91, false),
                (13, false)
            ]
        );
    }

    #[test]
    fn each_spot_is_five_entries_the_hook_reads_back_by_index() {
        let spot = |flag| Spot {
            flag,
            name: 7,
            at: [-3, 0, 900],
            placed: u64::MAX - u64::from(flag),
            twin: u64::from(flag) << 40,
            held: flag * 3,
            far: flag as u16 * 5,
            open: flag == 1,
            follows: flag == 2,
            known: flag * 0x0100_0000,
            map: flag as u16 * 0x3fff,
        };
        let spots = [spot(1), spot(2)];
        let entries = entries(&spots);
        let keys: Vec<u32> = entries.iter().map(|e| e.0).collect();
        assert_eq!(
            keys,
            (0..10)
                .map(|k| crate::saved::SPOTS.nth(k).id())
                .collect::<Vec<_>>()
        );
        for (i, s) in (0..).zip(spots) {
            let word = |w| {
                entries
                    .iter()
                    .find(|e| e.0 == Spot::key(i, w).id())
                    .unwrap()
                    .1
            };
            assert_eq!(Spot::from_words([0, 1, 2, 3, 4].map(word)), s);
        }
    }

    #[test]
    fn no_two_maps_share_a_hash() {
        let Some(romfs) = dev_dump() else { return };
        let files = checks::banc_files(&romfs).unwrap();
        let maps: BTreeSet<&str> = files.iter().map(|f| crate::placed::map_of(f)).collect();
        let hashes: BTreeSet<u16> = (maps.iter())
            .map(|m| Spot::map_hash(m.as_bytes()))
            .collect();
        assert_eq!(hashes.len(), maps.len());
    }

    #[test]
    fn a_pickup_lying_in_the_open_lists_where_it_lies_and_its_known_bool() {
        let Some(_) = dev_dump() else { return };
        let (romfs, _) = pool();
        // Keys dealt what shows no step at a time lie in the open and are
        // no holder's, so the walk-up table lists each.
        let pieces = LOOSE_KEYS.checks(&romfs).unwrap();
        let key = &pieces[0];
        let doc = checks::load_banc(&romfs, &key.file).unwrap();
        let spots = walkups(&MapName::of("FakeHill_Child"), &doc.root, &[], &pieces).unwrap();
        assert!(!spots.is_empty());
        for s in &spots {
            // It *is* the item, taken by the game: no flag, no drop, no
            // twin, and marked known by Link's walk, not a break.
            assert_eq!(
                (s.flag, s.name, s.twin, s.held, s.far, s.follows),
                (0, 0, 0, 0, 0, false)
            );
            assert_eq!(s.map, Spot::map_hash(b"FakeHill_Child"));
            assert!(s.open);
            assert_eq!(s.known, murmur3(known_flag(s.placed)));
        }
        let mine = spots.iter().find(|s| s.placed == key.hash).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        let placed = actors
            .iter()
            .find(|a| hash_of(a) == Some(key.hash))
            .unwrap();
        let at = vec3(placed, TRANSLATE).unwrap();
        assert_eq!(mine.at, at.map(|v| v.round() as i16));
        // Dealt a line's level instead, each stands until picked and its
        // own spot carries the walk: the walk-up table lists none.
        let stepped = |c: &ItemCheck| (c.hash, checks::Dropped::from(crate::known::item::HOOKSHOT));
        let drops: HashMap<u64, checks::Dropped> = pieces.iter().map(stepped).collect();
        let holders = holders(&pieces, &drops, Links::apart());
        assert!(
            walkups(&MapName::of("FakeHill_Child"), &doc.root, &holders, &pieces)
                .unwrap()
                .is_empty()
        );
    }
}
