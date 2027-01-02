//! How every item looks where a shop or the app shows it. How one is fitted
//! or painted is tested beside the code that does it.

use std::collections::{BTreeSet, HashMap};

use ounce_formats::vec3::bounds;
use ounce_formats::{
    Base, Byml, BymlDoc, Fields, fska, par_map, posed_vertices, shapes_of, skeleton, triangles,
};
use ounce_romfs::ActorPack;
use zootr_content::heights::{self, Role};
use zootr_content::held::fixture::{held_up, turns};
use zootr_content::marks::foes::{floats, worn};
use zootr_content::souls::SOULS;
use zootr_content::standins::fit::{MIN_SCALE, SHELF_BOX, TILTED_HEIGHT, fit, wide};
use zootr_edits::{inventory, masks, shops, sprites};
use zootr_game::actors::{
    ACTOR_INFO, ANIMATIONS, COMPONENTS, MODEL, PHYSICS, Tables, path_of, resolved,
};
use zootr_game::copies::chest_drop;
use zootr_game::game::dev_dump;
use zootr_game::known::{ItemName, actor, field, item};
use zootr_game::paths::{anim_file, icon_path, model_path};
use zootr_ids::living;
use zootr_logic::holders::{pickups::foes, roster};

use crate::written;

/// Every pool item spins on every shelf slot inside the box (a [`wide`] one
/// inside its width, a tilted one up to [`TILTED_HEIGHT`]), under the shelf above, and never below the floor. A key
/// copy measures as its key (`key_tints`' tests).
#[test]
fn every_shelf_item_spins_in_the_box_under_the_shelf_above() {
    let Some(romfs) = dev_dump() else { return };
    let checks = roster::all(&romfs).unwrap();
    let mut items: Vec<_> = checks.into_iter().map(|c| c.item).collect();
    items.extend(masks::ALL.map(|m| *m));
    items.sort();
    items.dedup();
    let packs = (items.iter()).map(|i| (i, ActorPack::load(&romfs, i).unwrap()));
    let packs: Vec<_> = packs.collect();
    let tables = Tables::load(&romfs).unwrap();
    let slots = shops::slots(&romfs).unwrap();
    let gaps = shops::gaps(&romfs, &tables, &slots).unwrap();
    let mut wrong = Vec::new();
    for slot in &slots {
        let goods = ActorPack::load(&romfs, &slot.goods).unwrap();
        let turn = slot.rotate.unwrap_or_default();
        let gap = gaps.get(&slot.hash()).copied();
        let plank = heights::plank(slot.hash());
        for (item, pack) in &packs {
            let fit = fit(&tables, &goods, pack, turn, gap, plank).unwrap();
            let shown = heights::shown(&goods, pack, Role::Shelf, Some(&fit.pose)).unwrap();
            let hull = shown.hull(&tables.actor, &pack.name).unwrap();
            let hull = hull.scaled(fit.scale);
            let (h, w) = hull.size();
            let tall = wide(&tables.actor, item).unwrap() || h <= TILTED_HEIGHT + 0.01;
            let boxed = tall && w <= SHELF_BOX[1] + 0.01;
            let under = gap.is_none_or(|g| heights::fits(&hull, &heights::euler(turn), g));
            if !(under && boxed && fit.scale >= MIN_SCALE) {
                let (shop, number) = (&slot.shop, slot.number);
                wrong.push(format!("{shop} {number} {item}: {h:.3}x{w:.3} {fit:?}"));
            }
        }
    }
    assert!(!slots.is_empty() && !packs.is_empty());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a check may give that isn't held up to turn: the Scarecrow's Song
/// never reaches the pool (#1402), and bugs (a bush's drop) are a critter
/// that flies off.
const NOT_TURNED: [&ItemName; 2] = [item::MELODY_SCARECROW_SONG, item::ANIMAL_INSECT];

/// The item a check holds binds to Link's hand in its get, and what a chest
/// dealt it drops, the item's own actor or its get copy, turns there (#912,
/// #1692).
#[test]
fn every_item_a_check_holds_is_held_up_and_turns_in_its_get() {
    let Some(every) = written::every() else {
        return;
    };
    let read = |rel: &str| (every.wrote(rel) || every.romfs.has(rel)).then(|| every.read(rel));
    let actors = every.byml(ACTOR_INFO);
    let checks = roster::every(&every.romfs).unwrap().into_iter();
    let items: BTreeSet<ItemName> = checks.map(|c| c.item).collect();
    let (mut empty, mut still) = (vec![], vec![]);
    for item in &items {
        if !held_up(&read, &actors, &every.pack(item)) {
            empty.push(item);
        }
        if !NOT_TURNED.contains(&item) && !turns(&read, &every.pack(&chest_drop(item))) {
            still.push(item);
        }
    }
    assert!(items.len() > 100, "{}", items.len());
    assert!(empty.is_empty(), "held up empty-handed: {empty:?}");
    assert!(still.is_empty(), "held up still: {still:?}");
}

/// Each soul shows its boss, or its owner's face, at a pickup's size,
/// standing on its origin and centered over it, so its spin turns it about
/// its middle.
#[test]
fn every_soul_stands_on_its_origin_at_its_size() {
    let Some(ways) = written::ways() else {
        return;
    };
    let bosses = SOULS.iter().map(|s| *s.name);
    for soul in bosses.chain(living::ACTORS.map(|a| *a)) {
        let pack = ways.pack(&soul);
        let info = resolved(&pack, &path_of(&pack, MODEL).unwrap()).unwrap();
        let data = ways.read(&model_path(info.text(field::FMDB_NAME).unwrap()));
        let skel = skeleton(&data).unwrap();
        let world = skel.placed(&skel.parts);
        let shapes = shapes_of(&data).unwrap().into_iter();
        let (lo, hi) = bounds(shapes.flat_map(|s| {
            let at = posed_vertices(&data, &skel, &s.name, &world).unwrap();
            let drawn = triangles(&data, &s.name).unwrap();
            drawn.into_iter().map(move |i| at[i]).collect::<Vec<_>>()
        }));
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let stands = near(longest, 0.6) && near(lo[1], 0.0);
        let centered = near(lo[0], -hi[0]) && near(lo[2], -hi[2]);
        assert!(stands && centered, "{soul}: {lo:?}..{hi:?}");
        assert!(ways.wrote(&icon_path(soul)), "{soul}");
    }
}

/// A statue plays none of its person's effects or sounds (the windmill man's
/// notes swirled round his). All have a body but those in the air, on a
/// wall or in water, and the partner on another's spot.
#[test]
fn every_statue_is_silent_and_solid() {
    let Some(ways) = written::ways() else {
        return;
    };
    let parts = |pack: ActorPack| pack.param().unwrap()[COMPONENTS].as_map().unwrap().clone();
    let stone = parts(ways.pack(actor::NPC_ZORA_004_FROZEN.get()));
    let packs = ways.paths().filter_map(|p| p.strip_prefix("Pack/Actor/"));
    let names = packs.filter_map(|p| p.strip_suffix("_RandoStatue.pack.zs"));
    let mut bodiless = Vec::new();
    let mut statues = 0;
    for person in names {
        let own = parts(ways.pack(&format!("{person}_RandoStatue")));
        for key in [field::E_LINK_REF, field::S_LINK_REF] {
            assert_eq!(own.get(&**key), stone.get(&**key), "{person}'s {key}");
        }
        if !own.contains_key(&**PHYSICS) {
            bodiless.push(person);
        }
        statues += 1;
    }
    assert!(statues > 10, "{statues}");
    let none = [
        actor::ENEMY_BIRI,
        actor::ENEMY_BUBBLE_BLUE,
        actor::ENEMY_BUBBLE_GREEN,
        actor::ENEMY_BUBBLE_RED,
        actor::ENEMY_GOHMA_EGG,
        actor::ENEMY_KEESE_FIRE,
        actor::ENEMY_KEESE,
        actor::ENEMY_KEESE_TRUTH,
        actor::ENEMY_MIDDLE_BOSS_FLARE_DANCER_FIRE_BODY,
        actor::ENEMY_MIDDLE_BOSS_POE_MEG,
        actor::ENEMY_OCTOROK,
        actor::ENEMY_POE_AMY,
        actor::ENEMY_POE_BETH,
        actor::ENEMY_POE_JOELLE,
        actor::ENEMY_SHABOM_ALWAYS_RESPAWN,
        actor::ENEMY_SHABOM,
        actor::ENEMY_SKULLTULA_GOLD,
        actor::ENEMY_SKULLWALLTULA,
        actor::ENEMY_STINGER_UNDER_WATER,
        actor::ENEMY_TEKTITE_BLUE,
        actor::NPC_HYLIA_050_ADULT,
        actor::NPC_HYLIA_050_CHILD,
        actor::NPC_ZORA_RUTO_ADULT_001,
    ];
    assert_eq!(bodiless, none.map(|a| a.get()));
}

#[test]
fn every_grid_icon_is_built() {
    let Some(romfs) = dev_dump() else { return };
    let out = scratch::dir("suite-icons");
    sprites::build(&romfs, &out).unwrap();
    let missing: Vec<_> = inventory::icons()
        .filter(|i| !out.join(format!("{i}.png")).exists())
        .collect();
    assert!(missing.is_empty(), "no icon for {missing:?}");
}

/// The Triforce piece clears whatever of its enemy is under it, at rest and
/// as each clip it stands, walks or turns by begins. A hanging one's sticks
/// out round it.
#[test]
fn a_piece_floats_over_its_enemy() {
    const UPRIGHT: [&str; 4] = ["Wait", "Walk", "Run", "Turn"];
    let Some(romfs) = dev_dump() else { return };
    let rows = BymlDoc::parse(&romfs.read(ACTOR_INFO).unwrap()).unwrap();
    let rows = rows.root.as_array().unwrap();
    let mut models = BTreeSet::new();
    let mut shown = Vec::new();
    for foe in foes::all().flat_map(|kind| kind.actors) {
        let seen = worn(foe).unwrap_or(foe);
        let pack = ActorPack::load(&romfs, seen).unwrap();
        let info = resolved(&pack, &path_of(&pack, MODEL).unwrap()).unwrap();
        let model = info.text(field::FMDB_NAME).unwrap().to_owned();
        if models.insert(model.clone()) {
            shown.push((foe, model));
        }
    }
    par_map(&shown, |(foe, name)| {
        let (foot, height) = floats(&romfs, foe).unwrap();
        let model = romfs.read(&model_path(name)).unwrap();
        let bones = skeleton(&model).unwrap();
        let shapes = shapes_of(&model).unwrap();
        if foot < 0.0 {
            // Round one that hangs, wider than it.
            let pose = bones.posed(|_| None);
            let points = (shapes.iter())
                .flat_map(|s| posed_vertices(&model, &bones, &s.name, &pose).unwrap());
            let round = points.filter(|p| (foot..foot + height / 2.0).contains(&p[1]));
            let wide = round.map(|p| p[0].abs()).fold(0.0, f32::max);
            assert!(height / 2.0 > wide + 0.2, "{name} is {wide} wide");
            return;
        }
        let gap = |moved: &HashMap<String, Base>| {
            let pose = bones.posed(|bone| moved.get(bone).copied());
            let points = (shapes.iter())
                .flat_map(|s| posed_vertices(&model, &bones, &s.name, &pose).unwrap());
            let under = points.filter(|p| p[0].abs().max(p[2].abs()) < height / 2.0);
            foot - under.map(|p| p[1]).fold(0.0, f32::max)
        };
        let mut gaps = vec![gap(&HashMap::new())];
        // As the first actor that shows it has them. Dark Link plays Link's.
        if name != field::PLAYER_ADULT_DARK.get() {
            let shows = |r: &&Byml| r.text(field::FMDB_NAME) == Some(name);
            let row = rows.iter().find(shows).unwrap().as_map().unwrap();
            let Some(Byml::Array(archives)) = row.get(ANIMATIONS.get()) else {
                panic!("{name} has no clips")
            };
            let first = archives[0].as_map().unwrap();
            let archive = first.text(field::MODEL_PROJECT_NAME).unwrap();
            let clips = romfs.read(&anim_file(archive)).unwrap();
            for clip in fska::names(&clips) {
                if UPRIGHT.iter().any(|kind| clip.starts_with(kind)) {
                    let moved = fska::bases(&clips, &clip).unwrap();
                    gaps.push(gap(&moved.unwrap().into_iter().collect()));
                }
            }
        }
        let least = gaps.iter().copied().fold(f32::MAX, f32::min);
        assert!((0.05..=0.9).contains(&least), "{name} by {least}");
    });
}
