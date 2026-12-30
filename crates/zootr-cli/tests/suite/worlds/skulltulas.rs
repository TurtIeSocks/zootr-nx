//! What a Gold Skulltula leaves hangs where it died. Each rule against how
//! high that is over the floor.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_4;

use oot_api::Check;
use ounce_formats::par_map;
use zootr_derive::map::ground::Ground;
use zootr_derive::nav::Level;
use zootr_game::game::after_merge;
use zootr_game::known::{MapName, actor};
use zootr_game::placed::{self, Map};
use zootr_ids::settings::Setting;
use zootr_ids::vocab::Item;

use super::*;

/// How high over his floor Link may still walk into what hangs. Played: a
/// child took ones up to the Spirit Temple statue hall's, here 1.00 m, and
/// passed under Kakariko's by the gate guard, 1.03 m. An adult took the
/// Haunted Wasteland's, 1.16 m, and passed under the Fire Temple's by the
/// Like Like, 1.50 m.
fn walked_into(era: Era) -> f32 {
    match era {
        Era::Child => 1.01,
        Era::Adult => 1.2,
    }
}

/// How far from under a spider its floor is looked for, in m: on a wall it
/// can be just past the floor's edge.
const BESIDE: f32 = 0.2;

/// Those over the line that Link takes on foot after all.
const REACHED: [(Check, &str); 2] = [
    (
        Check::DekuTree3FGSCompassRoom,
        "the floor beside it is 0.4 m higher (played 2026-12-30)",
    ),
    (
        Check::DodongosCavern2FGSVinesAboveStairs,
        "he climbs the vines to it",
    ),
];

/// How high `at` is over the nearest floor under it.
fn up(ground: &Ground, [x, y, z]: [f32; 3]) -> Option<f32> {
    let round = (0..8).map(|i| {
        let (s, c) = (i as f32 * FRAC_PI_4).sin_cos();
        [x + BESIDE * c, z + BESIDE * s]
    });
    (round.chain([[x, z]]))
        .flat_map(|[x, z]| ground.floors(x, z))
        .map(|f| y - f.y)
        .filter(|up| *up > 0.0)
        .min_by(f32::total_cmp)
}

/// How high each Gold Skulltula hangs that neither drops to the floor nor
/// sits on what Link climbs, by map and hash.
fn hanging(romfs: &Romfs) -> BTreeMap<(String, u64), f32> {
    let gold = actor::ENEMY_SKULLTULA_GOLD.get();
    let maps: Vec<MapName> = (placed::placements(romfs, gold).unwrap())
        .into_keys()
        .collect();
    let found = par_map(&maps, |map| {
        let opened = Map::open(romfs, map).unwrap();
        let drops = opened.pops_out();
        let climbs = Level::read(romfs, &opened).unwrap().climbs;
        let ground = Ground::of(romfs, map, None).unwrap();
        (opened.placements().into_iter())
            .filter(|p| p.name == gold)
            .filter_map(|p| Some((p.hash?, p.pose.at)))
            .filter(|(hash, at)| !drops.contains(hash) && !climbs.iter().any(|c| c.holds(*at)))
            .filter_map(|(hash, at)| Some(((map.to_string(), hash), up(&ground, at)?)))
            .collect::<Vec<_>>()
    });
    found.into_iter().flatten().collect()
}

/// What a Gold Skulltula leaves over Link's head takes a hop, a climb or
/// something that fetches it, and its rule asks for one.
#[test]
fn a_rule_asks_for_what_reaches_a_high_gold_skulltula_s_drop() {
    if no_names() || !after_merge() {
        return;
    }
    let hanging = hanging(dump());
    let on = [
        Setting::GoldSkulltulas,
        Setting::DaySkulltulas,
        Setting::ShuffleJump,
    ];
    let new_game = NewGame {
        on: Words::of(on.map(At::On)),
        ..Default::default()
    };
    let checks = dealt(&new_game);
    let world = built(&Ctx::unrolled(&new_game), &checks);
    let mut grounded = all_of(&new_game, &checks);
    let lift = [
        Item::KokirisFeather,
        Item::RocsFeather,
        Item::Boomerang,
        Item::Hookshot,
        Item::Longshot,
    ];
    for item in lift {
        grounded.items.remove(item.held().unwrap().get());
    }
    let mut low = Vec::new();
    for l in &world.locations {
        let (place, era) = &world.places[l.place];
        let map = place.split(['#', '~']).next().unwrap();
        let up = hanging.get(&(map.to_owned(), l.hash));
        let Some(up) = up.filter(|up| **up > walked_into(*era)) else {
            continue;
        };
        let reached = REACHED.iter().any(|(check, _)| l.hash == *check);
        if !reached && l.need.met(&grounded, *era) {
            low.push(format!("{} at {place}, {era:?}: {up:.2} m up", l.hash));
        }
    }
    assert!(low.is_empty(), "{low:#?}");
}
