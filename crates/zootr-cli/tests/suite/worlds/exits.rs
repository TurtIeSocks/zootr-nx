use std::collections::{BTreeSet, HashMap};

use zootr_edits::pool::added;
use zootr_game::known::{MapName, Name, area, item, map};
use zootr_game::rng::Rng;
use zootr_game::world::Era;
use zootr_ids::dungeon::Dungeon;
use zootr_ids::settings::{
    AdultJabu, At, Bombchus, BossEntrances, Bridge, DoorOfTime, DungeonEntrances, NewGame, Setting,
    Words, every_shuffle,
};
use zootr_ids::vocab::{Beat, Item};
use zootr_logic::entrances::{Entrances, Shuffle, fixture};
use zootr_logic::logic::regions::map_of;
use zootr_logic::rules::{self, Have};

use super::*;

/// A world whose dungeon doors shuffle, with `doors` rolled.
pub fn shuffled(doors: Entrances, on: &[Setting]) -> World {
    let new_game = NewGame {
        dungeon_entrances: DungeonEntrances::On,
        on: on.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    };
    world_led(&new_game, &doors)
}

/// Each need on an edge from `from` to `to`, written out.
fn needs(
    world: &World,
    (from, from_era): (impl ToString, Era),
    (to, to_era): (impl ToString, Era),
) -> Vec<String> {
    let (from, to) = ((from.to_string(), from_era), (to.to_string(), to_era));
    (world.edges.iter())
        .filter(|e| e.from.is_some_and(|f| world.places[f] == from))
        .filter(|e| world.places[e.to] == to)
        .map(|e| e.need.to_string())
        .collect()
}

/// The tunnel between the lake and Zora's Domain is shut at both ends for
/// an adult: the lake's by its ice until it fills, and the Domain's until
/// it thaws. Morpha's fall does both, and a setting does each.
#[test]
fn adult_dives_the_lakes_tunnel_only_with_both_ends_open() {
    if no_names() {
        return;
    }
    let (lake, frozen) = (map::HYRULE_FIELD_ADULT, map::ZORA_DOMAIN_ADULT);
    let thawed = map::ZORA_DOMAIN_ADULT_ALTERNATIVE;
    let morpha = Beat::Morpha.id();
    let opens = |on: &[Setting], beat: &[&str], from: &MapName, to: &MapName| {
        let world = shuffled(Entrances::default(), on);
        let mut have = Have::default();
        have.add(item::SCALE_SILVER);
        beat.iter().for_each(|b| have.add(b));
        let at = |p: usize, map: &MapName| {
            let (node, era) = &world.places[p];
            *era == Era::Adult && map_of(node) == map.get()
        };
        (world.edges.iter())
            .filter(|e| e.from.is_some_and(|f| at(f, from)) && at(e.to, to))
            .any(|e| e.need.met(&have, Era::Adult))
    };
    let (full, melted) = (Setting::LakeRefilled, Setting::ZorasDomainThawed);
    for (from, to) in [(lake, thawed), (thawed, lake)] {
        let opens = |on: &[Setting], beat: &[&str]| opens(on, beat, from, to);
        assert!(!opens(&[], &[]), "{from} to {to} as the game starts");
        assert!(opens(&[], &[&morpha]), "{from} to {to} past Morpha");
        // Link stands in the thawed map only once it's thawed, so the way
        // out of it asks for the lake alone.
        let inside = from == thawed;
        assert_eq!(
            opens(&[full], &[]),
            inside,
            "{from} to {to}, the lake alone"
        );
        assert!(!opens(&[melted], &[]), "{from} to {to}, the Domain alone");
        assert!(opens(&[full, melted], &[]), "{from} to {to}, both");
    }
    for (from, to) in [(lake, frozen), (frozen, lake)] {
        assert!(
            !opens(&[full, melted], &[&morpha], from, to),
            "through the ice"
        );
    }
}

#[test]
fn a_moved_door_keeps_its_rule_adds_the_inside_and_leads_back_out() {
    if no_names() {
        return;
    }
    let vanilla = shuffled(Entrances::default(), &[]);
    let moved = shuffled(
        Entrances::swapped(table(), Dungeon::DekuTree, Dungeon::FireTemple),
        &[],
    );
    let deku = (map::INSIDE_THE_DEKU_TREE, Era::Child);
    let fire = (map::FIRE_TEMPLE, Era::Child);
    // The forest's part the door stands in, not where Link lands.
    let forest = |n: &str| map_of(n) == map::KOKIRI_FOREST_CHILD.get();
    let door = (vanilla.edges.iter())
        .filter(|e| vanilla.places[e.to] == (deku.0.to_string(), Era::Child))
        .filter_map(|e| e.from.map(|f| &vanilla.places[f].0))
        .find(|n| forest(n))
        .expect("a forest part leads into the Deku Tree");
    let kokiri = (door.as_str(), Era::Child);
    let rule = needs(&vanilla, kokiri, deku);
    assert_eq!(rule.len(), 1);
    // The Deku Tree's door rule, and no heat: the Fire Temple's
    // entrance room is cool, its hot rooms ask the tunic on the way in.
    let [fire_door] = &needs(&moved, kokiri, fire)[..] else {
        panic!("one door into the Fire Temple");
    };
    assert!(fire_door.starts_with(&rule[0]), "{fire_door}");
    assert!(
        !fire_door.contains(item::ARMOR_ADULT_GORON.get()),
        "{fire_door}"
    );
    assert!(needs(&moved, kokiri, deku).is_empty());
    let fire_place = (fire.0.to_string(), Era::Child);
    assert!((moved.edges.iter()).any(|e| {
        e.from.is_some_and(|f| moved.places[f] == fire_place)
            && forest(&moved.places[e.to].0)
            && moved.places[e.to].1 == Era::Child
    }));
    // The temple's door stands on the crater's floor, one of its parts.
    let crater = |n: &str| map_of(n) == map::DEATH_MOUNTAIN_CRATER_ADULT.get();
    let adult_deku = (map::INSIDE_THE_DEKU_TREE, Era::Adult);
    let floor = (moved.edges.iter())
        .filter(|e| moved.places[e.to] == (adult_deku.0.to_string(), Era::Adult))
        .filter_map(|e| e.from.map(|f| &moved.places[f].0))
        .find(|n| crater(n))
        .expect("a crater part leads into the Deku Tree");
    assert!(!needs(&moved, (floor, Era::Adult), adult_deku).is_empty());
    assert!(!needs(&moved, adult_deku, (floor, Era::Adult)).is_empty());
}

/// Jabu-Jabu's mouth and the Door of Time open (so the Zora's Sapphire inside
/// never holds adult back), and `adult_jabu`. The bridge is the game's own,
/// and Bombchus have their default cap, for the Spirit trial.
fn jabu_open(adult_jabu: AdultJabu) -> NewGame {
    NewGame {
        adult_jabu,
        on: Words::of([
            At::On(Setting::JabuOpen),
            DoorOfTime::Open.at(),
            Bridge::Vanilla.at(),
            Bombchus::Free.at(),
        ]),
        ..Default::default()
    }
}

/// Whether logic beats `new_game`'s seed with every item its checks hold and
/// its settings add, as fill gets them: the rewards stay with their bosses.
fn beaten(new_game: &NewGame, doors: &Entrances) -> bool {
    let mut all = all_of(new_game, &dealt(new_game));
    added(new_game).iter().for_each(|i| all.add(i.get()));
    let world = world_led(new_game, doors);
    world.beaten(&world.play(&all, &HashMap::new()).have)
}

#[test]
fn the_water_temple_behind_jabu_jabus_door_needs_adult_jabu_jabu() {
    if no_names() {
        return;
    }
    let seed = |adult_jabu| NewGame {
        dungeon_entrances: DungeonEntrances::On,
        ..jabu_open(adult_jabu)
    };
    // Jabu-Jabu stays child Link's, behind Dodongo's Cavern's door, so his
    // Barinade still gives the Song of Time its third stone.
    let moved = [
        Dungeon::JabuJabu,
        Dungeon::WaterTemple,
        Dungeon::DodongosCavern,
    ];
    let water = Entrances::cycled(table(), &moved);
    assert!(beaten(&seed(AdultJabu::Off), &Entrances::default()));
    assert!(!beaten(&seed(AdultJabu::Off), &water));
    assert!(beaten(&seed(AdultJabu::Always), &water));
    // Morpha waits in the Water Temple, behind the door he'd open.
    assert!(!beaten(&seed(AdultJabu::AfterMorpha), &water));
}

#[test]
fn adult_jabu_jabu_keeps_jabus_own_checks_childs() {
    if no_names() {
        return;
    }
    let world = world_of(&jabu_open(AdultJabu::Always));
    let jabu = (map::INSIDE_JABU_JABU_BELLY, Era::Adult);
    // The fountain's part the door stands in.
    let in_fountain = |n: &str| map_of(n) == map::ZORA_FOUNTAIN_ADULT.get();
    let fountain = (world.edges.iter())
        .filter(|e| world.places[e.to] == (jabu.0.to_string(), Era::Adult))
        .filter_map(|e| e.from.map(|f| &world.places[f]))
        .find(|(n, era)| in_fountain(n) && *era == Era::Adult)
        .expect("a fountain part leads into Jabu-Jabu");
    let [door] = &needs(&world, (&fountain.0, Era::Adult), jabu)[..] else {
        panic!("one adult door into Jabu-Jabu");
    };
    // Its tentacles take child Link's Boomerang.
    assert!(door.contains("child"), "{door}");
}

#[test]
fn a_dungeon_behind_a_moved_door_needs_what_it_needs_inside() {
    if no_names() {
        return;
    }
    let doors = Entrances::swapped(table(), Dungeon::DekuTree, Dungeon::WaterTemple);
    let world = shuffled(doors, &[Setting::AdultDekuTree]);
    let place =
        |node: &Name, era| (world.places.iter()).position(|p| *p == (node.to_string(), era));
    let into = |era| {
        let (from, to) = (
            place(map::KOKIRI_FOREST_CHILD, era),
            place(map::WATER_TEMPLE, era),
        );
        let from = from.or(place(map::KOKIRI_FOREST_ADULT, era));
        (world.edges.iter())
            .filter(move |e| e.from == from && Some(e.to) == to)
            .collect::<Vec<_>>()
    };
    let have = rules::holding(&[Item::Hookshot, Item::ZoraTunic]);
    let open = |have: &Have, era| into(era).iter().any(|e| e.need.met(have, era));
    assert!(!open(&have, Era::Adult), "no Iron Boots");
    let have = rules::holding(&[Item::Hookshot, Item::ZoraTunic, Item::IronBoots]);
    assert!(open(&have, Era::Adult));
    assert!(!open(&have, Era::Child), "a child wears neither");
}

/// A shuffled exit into a region lands in it and takes the region's
/// links: Hyrule Field's way into Gerudo Valley, led where the
/// fortress's way out goes, lands on the valley's fortress side, which
/// reaches the fortress but not the field side without the crossing.
#[test]
fn a_shuffled_exit_into_a_region_takes_its_links() {
    if no_names() {
        return;
    }
    let table = table();
    // Any of the field's ways into the valley.
    let way_in = (table.exits().iter())
        .find(|e| e.id.starts_with("hyrule-field>gerudo-valley"))
        .unwrap();
    let led = [(way_in.id.as_str(), "gerudo-fortress>gerudo-valley")];
    let world = shuffled(Entrances::led(table, &led), &[]);
    let place = |node: &str| {
        let at = world
            .places
            .iter()
            .position(|p| p.0 == node && p.1 == Era::Adult);
        at.unwrap_or_else(|| panic!("no place {node}"))
    };
    let vanilla = shuffled(Entrances::led(table, &[]), &[]);
    let side = place(&valley_landing(
        &vanilla,
        map::GERUDO_FORTRESS_ADULT,
        Era::Adult,
    ));
    let field = place(map::HYRULE_FIELD_ADULT.get());
    let valley = place(&valley_landing(
        &vanilla,
        map::HYRULE_FIELD_ADULT,
        Era::Adult,
    ));
    let fortress = place(map::GERUDO_FORTRESS_ADULT.get());
    assert!(
        !needs(
            &world,
            (map::HYRULE_FIELD_ADULT, Era::Adult),
            (&world.places[side].0, Era::Adult)
        )
        .is_empty(),
        "the field's way in lands on the fortress side"
    );
    let have = Have::default();
    // Return to Start aside: it lands in the market, a walk from the field.
    let walking = |p: usize| !world.places[p].0.starts_with(map::MARKET_ADULT.get());
    let seen = world.seen_in(&[side], &walking, &have);
    assert!(seen[fortress], "the fortress's door stands on its side");
    assert!(!seen[valley] && !seen[field], "the bridge stands between");
    let have = rules::holding(&[Item::Longshot]);
    let seen = world.seen_in(&[side], &walking, &have);
    assert!(seen[valley] && seen[field], "the Longshot crosses");
}

/// An exit led to an adult-only door's arrival leads adult there and
/// child nowhere: the Gerudo Valley gate's block names a child map, the
/// field, which has no such arrival.
#[test]
fn an_arrival_only_one_era_has_lands_the_other_at_its_counterpart() {
    if no_names() {
        return;
    }
    let table = table();
    let exits = table.exits();
    let gate = (exits.iter())
        .find(|e| {
            let back = e.pair.map(|p| exits[p].from);
            e.from == area::GERUDO_VALLEY && back.is_some_and(|b| b == area::GERUDO_FORTRESS)
        })
        .unwrap();
    let way = (exits.iter())
        .find(|e| e.id.starts_with("kakariko-village>hyrule-field"))
        .unwrap();
    let led = [(way.id.as_str(), gate.id.as_str())];
    let world = shuffled(Entrances::led(table, &led), &[]);
    let kakariko = |era| match era {
        Era::Child => map::KAKARIKO_VILLAGE_CHILD,
        Era::Adult => map::KAKARIKO_VILLAGE_ADULT,
    };
    let adult = needs(
        &world,
        (kakariko(Era::Adult), Era::Adult),
        (map::GERUDO_FORTRESS_ADULT, Era::Adult),
    );
    assert!(!adult.is_empty(), "adult reaches the fortress");
    let child = needs(
        &world,
        (kakariko(Era::Child), Era::Child),
        (map::GERUDO_VALLEY_CHILD, Era::Child),
    );
    assert!(!child.is_empty(), "child lands in the valley");
    let field = needs(
        &world,
        (kakariko(Era::Child), Era::Child),
        (map::HYRULE_FIELD_CHILD, Era::Child),
    );
    assert!(field.is_empty(), "the field's way moved: {field:?}");
}

/// The maps each edge from a place in map `from`, for `era`, lands in,
/// with the place's region.
fn lands_from(world: &World, from: &str, era: Era) -> Vec<String> {
    (world.edges.iter())
        .filter_map(|e| Some((&world.places[e.from?], &world.places[e.to])))
        .filter(|(f, t)| map_of(&f.0) == from && f.1 == era && t.1 == era)
        .map(|(_, t)| t.0.clone())
        .collect()
}

/// Where a map's way into Gerudo Valley lands Link of an age.
fn valley_landing(world: &World, from: &Name, era: Era) -> String {
    let valley = match era {
        Era::Adult => map::GERUDO_VALLEY_ADULT.get(),
        Era::Child => map::GERUDO_VALLEY_CHILD.get(),
    };
    (lands_from(world, from.get(), era).into_iter())
        .find(|t| map_of(t) == valley)
        .unwrap_or_else(|| panic!("{from} leads {era:?} into no part of {valley}"))
}

/// A door in a map with no era boots a marker for a target landing by
/// age, and the hook lands Link's age: adult out of the Bottom of the
/// Well, led to the fortress's way into the valley, lands on the
/// valley's fortress side, and child at the valley's field side.
#[test]
fn a_door_with_no_era_lands_each_age_at_its_own_landing() {
    if no_names() {
        return;
    }
    let table = table();
    let led = [(
        "bottom-of-the-well>kakariko-village",
        "gerudo-fortress>gerudo-valley",
    )];
    let world = shuffled(Entrances::led(table, &led), &[]);
    let vanilla = shuffled(Entrances::led(table, &[]), &[]);
    let well = map::BOTTOM_OF_THE_WELL.get();
    let side = valley_landing(&vanilla, map::GERUDO_FORTRESS_ADULT, Era::Adult);
    let adult = lands_from(&world, well, Era::Adult);
    assert!(adult.contains(&side), "adult: {adult:?}");
    let child = lands_from(&world, well, Era::Child);
    let field_side = valley_landing(&vanilla, map::HYRULE_FIELD_CHILD, Era::Child);
    assert!(child.contains(&field_side), "child: {child:?}");
}

/// The Ice Cavern's way out lands at a spot only the adult's Zora's
/// Fountain has, so child borrows the arrival from Zora's Domain: led
/// there, the Deku Tree's way out lands adult in the adult fountain,
/// and it and Jabu-Jabu's way out, whose own map is the child
/// fountain, land child where Zora's Domain's way in does. Every door
/// lands an age at a target alike, which the exported world relies on.
#[test]
fn the_ice_caverns_way_out_lands_child_at_the_arrival_from_zoras_domain() {
    if no_names() {
        return;
    }
    let table = table();
    let ice = "ice-cavern>zora-fountain@zora-fountain-from-ice-cavern";
    let (deku, jabu) = (map::INSIDE_THE_DEKU_TREE, map::INSIDE_JABU_JABU_BELLY);
    let led = [
        ("inside-the-deku-tree>kokiri-forest", ice),
        ("inside-jabu-jabu-belly>zora-fountain", ice),
    ];
    let world = shuffled(Entrances::led(table, &led), &[]);
    let vanilla = shuffled(Entrances::led(table, &[]), &[]);
    let in_map = |t: &String, map: &MapName| map_of(t) == map.get();
    let adult = lands_from(&world, deku.get(), Era::Adult);
    assert!(adult.iter().any(|t| in_map(t, map::ZORA_FOUNTAIN_ADULT)));
    let domain = (lands_from(&vanilla, map::ZORA_DOMAIN_CHILD.get(), Era::Child).into_iter())
        .find(|t| in_map(t, map::ZORA_FOUNTAIN_CHILD))
        .expect("Zora's Domain leads child into the fountain");
    for from in [deku, jabu] {
        let child = lands_from(&world, from.get(), Era::Child);
        assert!(child.contains(&domain), "{from}: {child:?}");
    }
}

/// Child Link in Ganon's Castle grounds (a dungeon door into the
/// castle) leaves through the gate to the child Market, not the adult
/// one the gate's adult copy names.
#[test]
fn child_leaves_ganons_castle_grounds_for_the_child_market() {
    if no_names() {
        return;
    }
    let table = table();
    let world = shuffled(Entrances::led(table, &[]), &[]);
    let child = lands_from(&world, map::GANON_CASTLE.get(), Era::Child);
    let market = |m: &MapName| child.iter().any(|c| map_of(c) == m.get());
    assert!(market(map::MARKET_CHILD), "child: {child:?}");
    assert!(!market(map::MARKET_ADULT), "child: {child:?}");
}

/// Rolled overworld layouts, grottos among them, build a world in
/// every mix: a rule whose exit leads nowhere for an era is still the
/// data's own.
#[test]
fn rolled_overworld_layouts_build() {
    if no_names() {
        return;
    }
    let table = table();
    let mut rng = Rng::new(1);
    for (mixed, decoupled) in [(false, false), (true, false), (false, true), (true, true)] {
        let shuffle = Shuffle {
            dungeons: DungeonEntrances::On,
            overworld: true,
            bosses: true,
            interiors: false,
            grottos: true,
            mixed,
            decoupled,
            spawns: false,
            songs: false,
            owls: false,
            water_apart: false,
        };
        for _ in 0..3 {
            let rolled = Entrances::roll(table, shuffle, &[], &mut rng).unwrap();
            shuffled(rolled, &[]);
        }
    }
}

/// A world led from one layout to the next, as a seed that rolls its doors
/// again does, is the world read afresh: doors still to place, every kind of
/// door rolled, and a start that moves with the check Link gets there.
#[test]
fn a_world_led_to_a_layout_is_the_one_read_for_it() {
    if no_names() {
        return;
    }
    let (table, book) = (table(), Book::built_in().unwrap());
    let mut new_game = NewGame::from_settings(&every_shuffle()).unwrap();
    new_game.dungeon_entrances = DungeonEntrances::On;
    new_game.boss_entrances = BossEntrances::On;
    for door in [
        Setting::ShuffleOverworldEntrances,
        Setting::ShuffleInteriorEntrances,
        Setting::ShuffleGrottoEntrances,
        Setting::MixedEntrancePools,
        Setting::DecoupledEntrances,
    ] {
        new_game.on.insert(door);
    }
    let shuffle = Shuffle::of(&new_game);
    let mut rng = Rng::new(1);
    let mut roll = || Entrances::roll(table, shuffle, &[], &mut rng).unwrap();
    let unplaced = Entrances::known(table, &shuffle, &[]).unwrap();
    let mut layouts = [roll(), unplaced, roll(), roll()];
    layouts[3].spawns = fixture::pool(dump()).roll(&mut Rng::new(1), &|_| true);
    assert_ne!(layouts[3].spawns, layouts[2].spawns);

    let checks = dealt(&new_game);
    let mut data = data(&checks);
    let mut led: Option<World> = None;
    for (i, doors) in layouts.iter().enumerate() {
        let ctx = Ctx::new(&new_game, doors);
        let read = World::from_data(&mut data, book, &ctx, &checks).unwrap();
        let world = match led.take() {
            Some(was) => was.led(&mut data, book, &ctx, &checks).unwrap(),
            None => World::from_data(&mut data, book, &ctx, &checks).unwrap(),
        };
        assert!(world.graph == read.graph, "layout {i}'s graph");
        assert_eq!(world.vias, read.vias, "layout {i}");
        assert_eq!(world.moved, read.moved, "layout {i}");
        assert_eq!(world.warps, read.warps, "layout {i}");
        led = Some(world);
    }
}

/// Dampé's race ends at the windmill's back door, in its own part of
/// the village, burning or not: not where the field's way in lands.
#[test]
fn burning_kakariko_is_entered_where_its_exit_lands() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let world = world_of(&new_game);
    let (alt, graveyard) = (
        map::KAKARIKO_VILLAGE_ADULT_ALTERNATIVE.get(),
        map::GRAVEYARD_ADULT.get(),
    );
    let name = |i: usize| world.places[i].0.as_str();
    let lands: BTreeSet<&str> = (world.edges.iter())
        .filter(|e| e.from.is_some_and(|f| name(f).starts_with(graveyard)))
        .map(|e| name(e.to))
        .filter(|to| to.starts_with(alt))
        .collect();
    assert!(lands.contains(alt), "{lands:?}");
    assert!(lands.iter().any(|to| *to != alt), "{lands:?}");
}

/// The Door of Time's exits, which the rule files add, leave from the
/// Master Sword's pedestal once the Market is live: child Link reaches
/// the adult Market from the child one.
#[test]
fn the_master_sword_takes_link_between_the_markets() {
    if no_names() {
        return;
    }
    let new_game = NewGame::default();
    let world = world_of(&new_game);
    let (child, adult) = (map::MARKET_CHILD.get(), map::MARKET_ADULT.get());
    let name = |i: usize| world.places[i].0.as_str();
    let crosses = |from: &str, to: &str| {
        (world.edges.iter())
            .any(|e| e.from.is_some_and(|f| name(f).starts_with(from)) && name(e.to) == to)
    };
    assert!(crosses(child, adult));
    assert!(crosses(adult, child));
}
