use std::collections::BTreeSet;

use zootr_hook::Spot;

use super::*;
use crate::checks::GYAML;
use crate::foe_drops::links::{DST, LINKS, SRC, end};
use crate::game::dev_dump;
use crate::gamedata;
use crate::known::{ActorName, MapName, actor, item};
use crate::pickups;
use crate::settings::{NewGame, Setting, Words};
use crate::spots::Spot as Row;
use crate::world::presence_of;

/// Kokiri Forest's rock.
const ROCK: u64 = Check::KFRockCircleChildRock4.hash();
/// Ruto's letter.
const LETTER: u64 = Check::LHUnderwaterItem.hash();
/// The Ice Cavern pots gone once crushed.
const ICE_RED: u64 = Check::IceCavernMapRoomPot4.hash();
const ICE_BLUE: u64 = Check::IceCavernFreezardCorridorPot1.hash();

/// Every one of `pieces` dealt something else than its own item.
pub(super) fn moved(pieces: &[ItemCheck]) -> HashMap<u64, Dropped> {
    let other = |_| Dropped::from(ItemName::of("Obj_FakeDrop"));
    pieces.iter().map(|c| (c.hash, other(c))).collect()
}

fn at(holder: &ActorName, hash: u64) -> Row {
    Row {
        hash,
        holder: holder.get().into(),
        item: "Obj_FakeDrop".into(),
        ..Default::default()
    }
}

pub(super) fn pool() -> (ounce_romfs::Romfs, Vec<ItemCheck>) {
    let romfs = dev_dump().unwrap();
    let mut new_game = NewGame::rings();
    new_game.on = Words::of([
        Setting::Pots,
        Setting::Crates,
        Setting::Rocks,
        Setting::Grass,
        Setting::TallGrass,
        Setting::FieldGrass,
        Setting::Bushes,
        Setting::Hives,
        Setting::GoldSkulltulas,
    ]);
    let pieces = pickups::dealt(&romfs, &new_game).unwrap();
    (romfs, pieces)
}

#[test]
fn breakables_get_twins_and_skulltulas_stand_until_picked() {
    if dev_dump().is_none() {
        return;
    }
    let (_, pieces) = pool();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let skulltulas = pickups::SKULLTULAS.checks(&dev_dump().unwrap()).unwrap();
    let skulltulas: BTreeSet<u64> = skulltulas.iter().map(|s| s.hash).collect();
    assert_eq!(skulltulas.len(), 100);
    // Every physical variant remains here. Permanently missable
    // holders are out, including the ones that never spawn.
    // The bushes, 160, and the gold rocks, 5.
    assert_eq!(holders.len(), 904 + 160 + 100 + 63 + 42 + 5);
    let killed = |h: &&Holder| matches!(h.after, After::Killed(_));
    let killed: BTreeSet<u64> = holders.iter().filter(killed).map(|h| h.hash).collect();
    assert_eq!(killed, skulltulas);
    // The bean soil ones keep their gate.
    let gated = holders
        .iter()
        .filter(|h| matches!(h.after, After::Killed(Some(_))));
    assert_eq!(gated.count(), 10);
    assert!(
        holders
            .iter()
            .all(|h| h.after != After::Twin(h.hash) && h.after != After::Twin(0))
    );
    let gone: Vec<u64> = holders
        .iter()
        .filter(|h| h.after == After::Gone)
        .map(|h| h.hash)
        .collect();
    assert_eq!(gone, [ICE_RED, ICE_BLUE]);
    assert!(holders.iter().all(|h| h.after != After::Deleted));
    assert_eq!(
        flag_at(&at(actor::OBJ_LIFT_ROCK_A_01, ROCK)),
        Some(flag(ROCK))
    );
    let skulltula = *skulltulas.first().unwrap();
    let spot = at(actor::ENEMY_SKULLTULA_GOLD, skulltula);
    assert_eq!(flag_at(&spot), Some(flag(skulltula)));
}

#[test]
fn a_dealt_breakable_stands_marked_and_its_twin_and_the_undealt_stay_vanilla() {
    use pickups::{
        BUSHES, CRATES, FIELD_GRASS, FLYING_POTS, GRASS, HIVES, POTS, ROCKS, TALL_GRASS,
    };
    let Some(romfs) = dev_dump() else { return };
    for kind in [
        &POTS,
        &FLYING_POTS,
        &CRATES,
        &ROCKS,
        &GRASS,
        &TALL_GRASS,
        &FIELD_GRASS,
        &BUSHES,
        &HIVES,
    ] {
        let pieces = kind.checks(&romfs).unwrap();
        // One dealt, the rest of its file as if their kind were off.
        let dealt = &pieces[..1];
        let holders = holders(dealt, &moved(dealt), Links::apart());
        let mut doc = checks::load_banc(&romfs, &dealt[0].file).unwrap();
        place(&mut doc.root, &holders).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        let gyaml = |hash: u64| {
            let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            checks::str_field(a, checks::GYAML).unwrap().to_owned()
        };
        let host = &dealt[0].holder;
        assert_eq!(gyaml(dealt[0].hash), crate::marks::marked(host).unwrap());
        if let After::Twin(twin) = holders[0].after {
            assert_eq!(&gyaml(twin), host);
        }
        let undealt = pieces[1..].iter().filter(|c| c.file == dealt[0].file);
        for other in undealt {
            assert_eq!(gyaml(other.hash), other.holder, "{}", other.hash);
        }
    }
}

#[test]
fn a_key_lying_in_place_dealt_a_line_stands_until_picked() {
    let Some(romfs) = dev_dump() else { return };
    let mut pieces = pickups::LOOSE_KEYS.checks(&romfs).unwrap();
    pieces.extend(pickups::FORTRESS_KEYS.checks(&romfs).unwrap());
    let hookshot = |c: &ItemCheck| (c.hash, Dropped::from(item::HOOKSHOT));
    let drops = pieces.iter().map(hookshot).collect();
    let holders = holders(&pieces, &drops, Links::apart());
    assert_eq!(holders.len(), 2 + 4);
    assert!(
        holders
            .iter()
            .all(|h| matches!(h.after, After::Taken(None)))
    );
}

#[test]
fn a_skulltula_keeping_its_token_stays_vanilla() {
    let Some(romfs) = dev_dump() else { return };
    let pieces = pickups::SKULLTULAS.checks(&romfs).unwrap();
    let kept = &pieces[..1];
    let mut drops = moved(&pieces);
    drops.remove(&kept[0].hash);
    let holders = holders(&pieces, &drops, Links::apart());
    assert_eq!(holders.len(), 100 - 1);
    assert!(holders.iter().all(|h| h.hash != kept[0].hash));
    let token = Row {
        vanilla: kept[0].item.to_string(),
        item: kept[0].item.to_string(),
        ..at(actor::ENEMY_SKULLTULA_GOLD, kept[0].hash)
    };
    assert_eq!(flag_at(&token), None);
    // Its placement keeps its vanilla gate, if any.
    let mut doc = checks::load_banc(&romfs, &kept[0].file).unwrap();
    let before = doc.root.clone();
    place(&mut doc.root, &holders).unwrap();
    let find = |root: &Byml| {
        let actors = checks::actors(root).unwrap();
        let a = actors.iter().find(|a| hash_of(a) == Some(kept[0].hash));
        a.map(|a| presence_of(a).map(|p| (p.flag, p.negated)))
    };
    assert_eq!(find(&doc.root), find(&before));
}

/// Holders a logic module's group names at the top, whose twin, named
/// beside them, hung their map's load while its gate was read lazily
/// (issue #458): each now stands with a twin read eagerly.
#[test]
fn a_module_named_holder_stands_with_an_eager_twin_from_the_next_load() {
    let pots = [
        Check::GCLowerStaircaseChildPot2.hash(), // Goron City's Deku Stick pot
        crate::carpenters::CELLS[3].pot.hash(),
        Check::BotWB1GibdoRoomPot2.hash(), // Bottom of the Well's camera wall pot
        Check::ForestTemple2FUpperStalfosPot1.hash(),
    ];
    for pot in pots {
        twinned(&pickups::POTS, pot);
    }
    // The Kokiri Forest rock circle's Rock 13, child.
    twinned(&pickups::ROCKS, Check::KFRockCircleChildRock13.hash());
}

/// A leafy plant's twin on an eager gate crashed Kokiri Forest's load.
#[test]
fn a_leafy_plants_twin_is_gated_lazily_and_a_ferns_eagerly() {
    let plant = Check::KFNearHouseOfTwinsChildBush3.hash();
    let fern = Check::KFWeedingYardChildBush3.hash();
    gates(&pickups::BUSHES, plant, true);
    gates(&pickups::BUSHES, fern, false);
}

/// The holder `hash` of `kind` stands until picked on a lazy gate, and
/// its twin from the next map load on, on an eager one.
fn twinned(kind: &Kind, hash: u64) {
    gates(kind, hash, false);
}

/// [`twinned`], the twin's gate as lazy as `lazy` says.
fn gates(kind: &Kind, hash: u64, twin_lazy: bool) {
    let Some(romfs) = dev_dump() else { return };
    let pieces = kind.checks(&romfs).unwrap();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let piece = pieces.iter().find(|c| c.hash == hash).unwrap();
    let holder = holders.iter().find(|h| h.hash == hash).unwrap();
    let After::Twin(twin) = holder.after else {
        panic!("{hash} has no twin: {:?}", holder.after)
    };
    let mut doc = checks::load_banc(&romfs, &piece.file).unwrap();
    place(&mut doc.root, &holders).unwrap();
    let actors = checks::actors(&doc.root).unwrap();
    let gate = |hash: u64| {
        let a = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
        let p = presence_of(a).unwrap();
        let lazy = a.as_map().unwrap()["Presence"].as_map().unwrap()[field::IS_CHECK_LAZY.get()]
            .as_bool()
            .unwrap();
        (p.flag, p.negated, lazy)
    };
    assert_eq!(gate(hash), (got(hash), true, true), "{hash}");
    assert_eq!(gate(twin), (grown(hash), false, twin_lazy), "{hash}");
}

#[test]
fn a_skulltula_stands_until_picked_and_a_bean_one_until_planted_too() {
    let Some(romfs) = dev_dump() else { return };
    let pieces = pickups::SKULLTULAS.checks(&romfs).unwrap();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let bean = holders
        .iter()
        .find(|h| matches!(h.after, After::Killed(Some(_))))
        .unwrap();
    let After::Killed(Some(soil)) = &bean.after else {
        unreachable!()
    };
    let plain = holders
        .iter()
        .find(|h| h.after == After::Killed(None))
        .unwrap();
    for h in [bean, plain] {
        let piece = pieces.iter().find(|c| c.hash == h.hash).unwrap();
        let mut doc = checks::load_banc(&romfs, &piece.file).unwrap();
        let before = checks::actors(&doc.root).unwrap().len();
        assert!(place(&mut doc.root, &holders).unwrap() > 0);
        let actors = checks::actors(&doc.root).unwrap();
        assert_eq!(actors.len(), before, "no twins");
        let placed = actors.iter().find(|a| hash_of(a) == Some(h.hash)).unwrap();
        let gate = presence_of(placed).unwrap();
        match h.hash == plain.hash {
            true => assert_eq!((gate.flag, gate.negated), (got(h.hash), true)),
            false => assert_eq!((gate.flag, gate.negated), (shown(h.hash), false)),
        }
    }
    let stand_in = "Obj_FakeStandIn_001";
    let vanilla = GameData::load(&romfs).unwrap();
    let exps = exps(&holders, &[(bean.hash, stand_in.into())], &vanilla).unwrap();
    assert_eq!(exps.len(), holders.len() + 10);
    let exp = |name: &str| exps.iter().find(|(n, _)| *n == name).unwrap().clone();
    let taken = crate::pickups::taken::flag(stand_in);
    let (got, shown) = (exp(&got(bean.hash)), exp(&shown(bean.hash)));
    let gd = GameData::edited(&romfs, |root| {
        gamedata::add_bools(root, &[flag(bean.hash), taken.clone()])?;
        gamedata::add_exps(root, &[got.clone(), shown.clone()])
    })
    .unwrap();
    let name_of = |n: &str| gd.name(murmur3(n));
    let picked_or_taken = format!("{} || {}", name_of(&flag(bean.hash)), name_of(&taken));
    assert_eq!(gd.expr(&got.0).unwrap(), Some(picked_or_taken));
    let expr = format!("{} && !{}", name_of(&soil.flag), name_of(&got.0));
    assert_eq!(gd.expr(&shown.0).unwrap(), Some(expr));
}

/// The big Moblin of the meadow stands at one of two spots, by a flag. He
/// and his twin both keep it, and so do the Small enemies with a gate. One
/// the end of a story takes away stays till its item is taken.
#[test]
fn an_enemy_with_a_gate_shares_it_with_its_twin() {
    let Some(romfs) = dev_dump() else { return };
    let mut pieces = pickups::TOUGH.checks(&romfs).unwrap();
    pieces.extend(pickups::SMALL.checks(&romfs).unwrap());
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let gated: Vec<_> = holders.iter().filter(|h| h.gate.is_some()).collect();
    assert_eq!(gated.len(), 44);
    let gd = GameData::load(&romfs).unwrap();
    let exps = exps(&holders, &[], &gd).unwrap();
    let (mut stay, mut nested) = (0, 0);
    for h in gated {
        let gate = h.gate.as_ref().unwrap();
        let program = |name: String| &exps.iter().find(|(n, _)| *n == name).unwrap().1;
        let asks = |name: String| {
            let program = program(name);
            assert!(program.contains(&Op::Exp(murmur3(got(h.check)))));
            program.contains(&Op::read(&gd, &gate.flag).unwrap())
        };
        nested += usize::from(gd.expr(&gate.flag).unwrap().is_some());
        let ends = STORY_ENDS.iter().any(|end| gate.flag == end.get());
        stay += usize::from(ends);
        assert_eq!(asks(shown(h.hash)), !ends, "{}", gate.flag);
        assert!(asks(grown(h.hash)), "{}", gate.flag);
        assert_eq!(program(shown(h.hash)).last() == Some(&Op::And), !ends);
        match gate.negated {
            true => assert!(program(grown(h.hash)).ends_with(&[Op::Not, Op::And])),
            false => assert_eq!(program(grown(h.hash)).last(), Some(&Op::And)),
        }
        let file = &pieces.iter().find(|c| c.hash == h.hash).unwrap().file;
        let mut doc = checks::load_banc(&romfs, file).unwrap();
        place(&mut doc.root, &holders).unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        for (hash, by) in [(h.hash, shown(h.hash)), (h.twin().unwrap(), grown(h.hash))] {
            let placed = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
            let gate = presence_of(placed).unwrap();
            assert_eq!((gate.flag, gate.negated), (by, false));
        }
    }
    assert_eq!(stay, 32);
    assert!(nested > 0, "no gate is a BoolExp");
}

/// Whatever links a Tough or a Small enemy links its twin, and the twin's
/// own links start at it.
#[test]
fn a_twin_is_linked_as_its_enemy_is() {
    let Some(romfs) = dev_dump() else { return };
    let mut pieces = pickups::TOUGH.checks(&romfs).unwrap();
    pieces.extend(pickups::SMALL.checks(&romfs).unwrap());
    let drops = moved(&pieces);
    let holders = holders(&pieces, &drops, Links::apart());
    let twins: HashMap<u64, u64> = pairs(&holders).into_iter().collect();
    let files: BTreeSet<&str> = pieces.iter().map(|c| c.file.as_str()).collect();
    let mut shared = 0;
    for file in files {
        let mut root = checks::load_banc(&romfs, file).unwrap().root;
        place(&mut root, &holders).unwrap();
        for actor in checks::actors(&root).unwrap() {
            let hash = hash_of(actor).unwrap();
            let Some(Ok(links)) = actor.as_map().unwrap().get(LINKS).map(|l| l.as_array()) else {
                continue;
            };
            let to: Vec<u64> = links.iter().filter_map(|l| end(l, DST)).collect();
            for link in links {
                assert_eq!(end(link, SRC), Some(hash), "{file}");
            }
            for twin in to.iter().filter_map(|d| twins.get(d)) {
                assert!(to.contains(twin), "{file}: {hash} doesn't link {twin}");
                shared += 1;
            }
        }
    }
    assert!(shared > 60, "{shared}");
}

/// The Deku Tree's regrowing shrub in its push block room (keyless),
/// and the plain grass beside it (keyed).
const SHRUB: u64 = Check::DekuTreeB1PushBlockRoomGrass1.hash();
const PLAIN_GRASS: u64 = Check::DekuTreeB1PushBlockRoomGrass2.hash();

#[test]
fn every_holders_twin_waits_for_the_next_load_keyed_or_not() {
    let Some(_) = dev_dump() else { return };
    let (romfs, pieces) = pool();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let of = |hash| holders.iter().find(|h| h.hash == hash).unwrap();
    let flags = held_flags(&holders);
    assert_eq!(flags.len(), pairs(&holders).len());
    let exps = exps(&holders, &[], &GameData::load(&romfs).unwrap()).unwrap();
    for hash in [SHRUB, PLAIN_GRASS] {
        assert!(flags.contains(&held(hash)));
        let grown_exp = exps.iter().find(|(n, _)| *n == grown(hash)).unwrap();
        let program = vec![
            Op::Exp(murmur3(got(hash))),
            Op::Bool(murmur3(held(hash))),
            Op::Not,
            Op::And,
        ];
        assert_eq!(grown_exp.1, program);
        let file = &pieces.iter().find(|c| c.hash == hash).unwrap().file;
        let mut doc = checks::load_banc(&romfs, file).unwrap();
        place(&mut doc.root, &holders).unwrap();
        let After::Twin(twin) = of(hash).after else {
            panic!("{hash} has no twin")
        };
        let actors = checks::actors(&doc.root).unwrap();
        let placed = actors.iter().find(|a| hash_of(a) == Some(twin)).unwrap();
        let presence = presence_of(placed).unwrap();
        assert_eq!((presence.flag, presence.negated), (grown(hash), false));
        let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
        let spot = spots.iter().find(|s| s.placed == hash).unwrap();
        let held = murmur3(held(hash));
        assert_eq!((spot.twin, spot.held), (twin, held));
    }
}

#[test]
fn a_holder_stands_until_picked_and_its_vanilla_twin_after() {
    let Some(_) = dev_dump() else { return };
    let (romfs, pieces) = pool();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let rock = pieces.iter().find(|c| ROCKS.holds(c)).unwrap();
    let rock_hash = rock.hash;
    let mut doc = checks::load_banc(&romfs, &rock.file).unwrap();
    let before = checks::actors(&doc.root).unwrap().len();
    // A boulder stays as it is: its seat stands until picked (`seats`).
    let mine = pieces
        .iter()
        .filter(|c| c.file == rock.file && !seats::holds(c))
        .filter(|c| holders.iter().any(|h| h.hash == c.hash))
        .map(|c| c.hash)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert_eq!(place(&mut doc.root, &holders).unwrap(), mine);
    let actors = checks::actors(&doc.root).unwrap();
    let twins = (holders.iter())
        .filter(|h| matches!(h.after, After::Twin(_)))
        .filter(|h| {
            pieces
                .iter()
                .any(|c| c.hash == h.hash && c.file == rock.file)
        })
        .count();
    assert_eq!(actors.len(), before + twins);
    let After::Twin(twin) = holders.iter().find(|h| h.hash == rock_hash).unwrap().after else {
        panic!("the rock has no twin");
    };
    let find = |hash| actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
    let (held, copy) = (find(rock_hash), find(twin));
    let gate = |a| presence_of(a).unwrap();
    let (a, b) = (gate(held), gate(copy));
    let flag = got(rock_hash);
    assert_eq!((a.flag.as_str(), a.negated), (flag.as_str(), true));
    assert_eq!((b.flag, b.negated), (grown(rock_hash), false));
    // Its drop or its drop table, whichever it's placed with.
    let dynamic = |a: &Byml| a.as_map().unwrap()[crate::checks::DYNAMIC].clone();
    assert_eq!(dynamic(held), dynamic(copy));
    let id = |a: &Byml| a.as_map().unwrap()["Phive"].as_map().unwrap()["Placement"].clone();
    assert_eq!(id(copy).as_map().unwrap()["ID"], Byml::U64(twin));
}

#[test]
fn a_pot_gone_once_crushed_stands_until_picked_instead() {
    let Some(_) = dev_dump() else { return };
    let (romfs, pieces) = pool();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    let pot = pieces.iter().find(|c| c.hash == ICE_RED).unwrap();
    let mut doc = checks::load_banc(&romfs, &pot.file).unwrap();
    let before = checks::actors(&doc.root).unwrap().len();
    let twins = holders
        .iter()
        .filter(|h| matches!(h.after, After::Twin(_)))
        .filter(|h| {
            pieces
                .iter()
                .any(|c| c.hash == h.hash && c.file == pot.file)
        })
        .count();
    place(&mut doc.root, &holders).unwrap();
    let actors = checks::actors(&doc.root).unwrap();
    assert_eq!(actors.len(), before + twins);
    for hash in [ICE_RED, ICE_BLUE] {
        let pot = actors.iter().find(|a| hash_of(a) == Some(hash)).unwrap();
        let gate = presence_of(pot).unwrap();
        assert_eq!((gate.flag, gate.negated), (got(hash), true));
    }
}

#[test]
fn rutos_letter_goes_once_picked_not_once_link_has_the_letter() {
    let Some(romfs) = dev_dump() else { return };
    let pieces = RUTOS_LETTER.checks(&romfs).unwrap();
    let holders = holders(&pieces, &moved(&pieces), Links::apart());
    assert_eq!(holders.len(), 1);
    assert_eq!(
        (holders[0].hash, &holders[0].after),
        (LETTER, &After::Deleted)
    );
    let letter = at(item::OBJ_BOTTLE_LETTER.actor(), LETTER);
    assert_eq!(flag_at(&letter), Some(flag(LETTER)));
    assert!(pairs(&holders).is_empty());
    let mut rewrites = Rewrites::new(&romfs);
    delete_letter(&mut rewrites, &holders).unwrap();
    let rel = logic(module::HYRULE_FIELD_LAKE_HYLIA_CHILD_PREFAB_9E98);
    let graph = ounce_formats::ainb::Graph::parse(&rewrites[&rel]).unwrap();
    let reads = |name: &str| {
        let nodes = graph.nodes.iter();
        nodes
            .filter(|n| n.str(field::GAME_DATA_NAME_BOOL) == Some(name))
            .count()
    };
    assert_eq!(reads(&flag(LETTER)), 2);
    assert_eq!(reads(flag::GET_STONE_OF_WATER_GET_RUTO_LETTER), 0);
    // No twin, and it lists by what it is, as it drops nothing.
    let mut doc = checks::load_banc(&romfs, &pieces[0].file).unwrap();
    assert_eq!(place(&mut doc.root, &holders).unwrap(), 0);
    let field = format!("{LETTER}.{GYAML}=Obj_FakeStandIn_001");
    checks::set_fields(&mut doc.root, &[field]).unwrap();
    let spots = spots(&MapName::of("FakeHill_Child"), &doc.root, &holders, &[]).unwrap();
    assert_eq!(spots.len(), 1);
    assert_eq!(spots[0].name, Spot::name_hash(b"Obj_FakeStandIn_001"));
}

/// The Blue Rupee tree goes by its own module too, and leaves the
/// letter's alone.
#[test]
fn no_letter_no_rewrite() {
    let Some(romfs) = dev_dump() else { return };
    let trees = crate::pickups::TREES.checks(&romfs).unwrap();
    let tree: Vec<Holder> = (holders(&trees, &moved(&trees), Links::apart()).into_iter())
        .filter(|h| h.after == After::Deleted)
        .collect();
    assert_eq!(tree.len(), 1);
    for holders in [&[][..], &tree] {
        let mut rewrites = Rewrites::new(&romfs);
        delete_letter(&mut rewrites, holders).unwrap();
        assert!(rewrites.is_empty());
    }
}

#[test]
fn a_known_flag_names_its_check_and_is_not_the_picked_one() {
    assert_eq!(known_flag(123), "Rando_Known_123");
    assert_ne!(known_flag(123), flag(123));
}

#[test]
fn only_breakables_and_pickups_lying_in_the_open_are_known_able() {
    // Without the dump the names stay hashes.
    if dev_dump().is_none() {
        return;
    }
    // A breakable's break and a pickup lying in the open's reach mark a
    // check known.
    assert!(known_at(actor::OBJ_POT_A_01.get()));
    assert!(known_at(item::OBJ_HEART_PIECE.get()));
    assert!(known_at(item::OBJ_RUPEE_GREEN.get()));
    // Ruto's letter, a Gold Skulltula and a boulder's seat are not.
    assert!(!known_at(item::OBJ_BOTTLE_LETTER.get()));
    assert!(!known_at(actor::ENEMY_SKULLTULA_GOLD.get()));
    assert!(!known_at(actor::OBJ_BROKEN_ROCK_A_01.get()));
}

#[test]
fn every_known_able_check_gets_one_known_bool() {
    if dev_dump().is_none() {
        return;
    }
    let (_, pieces) = pool();
    let flags = known_flags(&pieces, Links::apart());
    // Once each by its hash, and every one a `Rando_Known_` Bool.
    let unique: BTreeSet<_> = flags.iter().cloned().collect();
    assert_eq!(flags.len(), unique.len());
    assert!(flags.iter().all(|f| f.starts_with("Rando_Known_")));
    // A dealt pot is in; the pool's Skulltulas are not.
    let pot = pieces.iter().find(|c| POTS.holds(c)).unwrap();
    assert!(flags.contains(&known_flag(pot.hash)));
    let skulltula = pieces.iter().find(|c| SKULLTULAS.holds(c)).unwrap();
    assert!(!flags.contains(&known_flag(skulltula.hash)));
}

/// The game finds an entry by its name's hash alone, and one of ours can
/// land on another's. Any check may be dealt, so all of them are asked.
#[test]
fn no_checks_entry_has_anothers_hash() {
    let Some(romfs) = dev_dump() else { return };
    let gd = GameData::load(&romfs).unwrap();
    let mut seen: HashMap<u32, String> = HashMap::new();
    let mut clash = Vec::new();
    for check in Check::ALL {
        for name in [flag, known_flag, held, grown, got, shown].map(|n| n(check.hash())) {
            let hash = murmur3(&name);
            if gd.entry(hash).is_some() {
                clash.push(format!("{name} is one of the game's"));
            }
            if let Some(other) = seen.insert(hash, name.clone()) {
                clash.push(format!("{name} is {other}"));
            }
        }
    }
    assert!(clash.is_empty(), "{clash:#?}");
}
