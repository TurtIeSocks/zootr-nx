use std::collections::{HashMap, HashSet};

use oot_api::SubEventGetSwordBigGoron;
use ounce_formats::BymlDoc;

use super::*;
use crate::game::dev_dump;
use crate::gamedata::got_flag;
use crate::known::ours::name::SOUL_BUSINESS_SCRUBS;
use crate::settings::Words;

fn shuffled() -> NewGame {
    NewGame {
        on: Words::of(living::settings()),
        ..Default::default()
    }
}

#[test]
fn a_setting_off_moves_and_mutes_nobody() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let off = NewGame::default();
    let gd = GameData::load(&romfs).unwrap();
    assert!(find(&romfs, &off, &[]).unwrap().is_empty());
    assert!(mute::exps(&romfs, &gd, &off).unwrap().is_empty());
    assert!(scenes::fields(&off).is_empty());
    assert!(scenes::exps(&off, &gd).unwrap().is_empty());
    assert!(serenade::exps(&off, &gd).unwrap().is_empty());
    assert!(!locked::on(&off));
    let mut rewrites = crate::flows::Rewrites::new(&romfs);
    mute::talk(&mut rewrites, &off).unwrap();
    scenes::flows(&mut rewrites, &off).unwrap();
    serenade::split(&mut rewrites, &off).unwrap();
    thieves::stay_away(&mut rewrites, &off).unwrap();
    assert!(rewrites.is_empty());
}

#[test]
fn each_person_has_one_way_to_be_gone_and_each_soul_someone() {
    use known::ours::name::SOUL_GREAT_FAIRIES;
    let placed: Vec<u64> = standing().map(|s| s.placement.hash()).collect();
    let once: HashSet<_> = placed.iter().collect();
    assert_eq!(once.len(), placed.len());
    let new_game = shuffled();
    let scenes = scenes::fields(&new_game);
    let fairies = Placement::HCGreatFairyMark.hash().to_string();
    let dogs = crate::dogs::Dogs::of(vec![], &new_game).people(&new_game);
    let people = |s: &&living::Soul| !crate::foes::FOES.iter().any(|f| f.soul.item == s.item);
    for soul in living::waiting(&new_game).filter(people) {
        let gone = match soul.actor {
            // The Great Fairies are only ever called up.
            a if a == SOUL_GREAT_FAIRIES => scenes.iter().any(|f| f.starts_with(&fairies)),
            // The scrubs are found by kind.
            a if a == SOUL_BUSINESS_SCRUBS => scrubs::wait(&new_game),
            // The dogs' are placed as the seed places them.
            _ if soul.setting == Setting::DogSouls => dogs.iter().any(|d| d.soul == soul.actor),
            _ => standing()
                .map(|s| s.soul)
                .chain(people::muted().map(|m| m.1))
                .any(|s| s == soul.actor),
        };
        assert!(gone, "{}", soul.english);
    }
    for soul in standing()
        .map(|s| s.soul)
        .chain(people::muted().map(|m| m.1))
    {
        assert!(waits(&new_game, soul), "{soul}");
    }
}

/// Each map's actors before and after, with everyone away.
#[test]
fn a_statue_stands_where_its_person_would_only_without_the_soul() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let gd = GameData::load(&romfs).unwrap();
    let game = shuffled();
    let people = find(&romfs, &game, &[]).unwrap();
    let by_kind =
        |p: &&Person| crate::foes::soul_of(&p.actor).is_some() || p.soul == SOUL_BUSINESS_SCRUBS;
    let stand = standing().filter(|s| !moat::stays_away(&game, s.placement));
    assert_eq!(
        people.len(),
        stand.count() + people.iter().filter(by_kind).count()
    );
    let programs: HashMap<_, _> = exps(&people, &gd, &shuffled())
        .unwrap()
        .into_iter()
        .collect();
    let mut left: HashSet<u64> = people.iter().map(|p| p.hash).collect();
    for (rel, doc) in checks::bancs(&romfs).unwrap() {
        let mut doc = BymlDoc::clone(&doc.unwrap());
        let before = checks::actors(&doc.root).unwrap().len();
        if !place(&mut doc.root, &people).unwrap() {
            continue;
        }
        let actors = checks::actors(&doc.root).unwrap();
        let mut by_hash: HashMap<u64, Vec<&Byml>> = HashMap::new();
        for a in actors {
            by_hash.entry(hash_of(a).unwrap()).or_default().push(a);
        }
        let with = |hash: u64| by_hash.get(&hash).map_or(&[][..], Vec::as_slice);
        let on = |a: &Byml| presence_of(a).map(|p| (p.flag, p.negated));
        let (mut stones, mut partners) = (0, 0);
        for p in &people {
            let Some(real) = with(p.hash).first() else {
                continue;
            };
            left.remove(&p.hash);
            assert_eq!(on(real), Some((p.gate(), false)), "{rel}");
            assert_eq!(str_field(real, checks::GYAML), Some(&*p.actor));
            for (n, (at, turn)) in p.spots.iter().flatten().enumerate() {
                let [stone] = with(known::hash(&p.stone_gate(n))) else {
                    panic!("{rel}: {} at spot {n}", p.actor);
                };
                assert_eq!(on(stone), Some((p.stone_gate(n), false)));
                assert_eq!(stone.look(checks::TRANSLATE), Some(at));
                assert_eq!(stone.look(checks::ROTATE), turn.as_ref());
                assert!(stone.look("Links").is_none());
                stones += 1;
                let Some(partner) = p.partner() else {
                    continue;
                };
                let hers = with(known::hash(&p.partner_stone(n)))[0];
                assert_eq!(on(hers), on(stone));
                assert_eq!(hers.look(checks::TRANSLATE), Some(at));
                assert_eq!(
                    str_field(hers, checks::GYAML),
                    Some(&*look::statue(partner.get(), true))
                );
                partners += 1;
            }
        }
        assert_eq!(actors.len(), before + stones + partners, "{rel}");
    }
    assert!(left.is_empty(), "{left:?}");
    for p in &people {
        let soul = shows::owned(p.soul.get());
        let real = &programs[&p.gate()];
        assert!(real.windows(soul.len()).any(|w| w == soul), "{}", p.actor);
        for n in 0..p.spots.len() {
            let missing = shows::not(soul.clone());
            let stone = &programs[&p.stone_gate(n)];
            let asks = stone.windows(missing.len()).any(|w| w == missing);
            assert!(asks, "{} at spot {n}", p.actor);
        }
    }
}

/// Each spot has one gray leaf without the soul, and the scrub neither pops up
/// there nor comes back once he has sold out.
#[test]
fn a_scrub_with_no_soul_leaves_a_stone_leaf() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let gd = GameData::load(&romfs).unwrap();
    let game = NewGame {
        on: Words::of([Setting::NpcSoulsMerchants]),
        ..Default::default()
    };
    let stacked = Placement::LWDekuScrubNearDekuTheaterRightChild.hash();
    let sold = [(stacked, "Rando_FakeSold".to_owned())];
    let mut people = find(&romfs, &game, &sold).unwrap();
    people.retain(|p| p.soul == SOUL_BUSINESS_SCRUBS);
    let leaf = |p: &&Person| p.actor == actor::ENEMY_SCRUB_BUSINESS_LEAF.get();
    let (leaves, scrubs): (Vec<_>, Vec<_>) = people.iter().partition(leaf);
    assert_eq!(scrubs.len(), leaves.len());
    assert!(scrubs.iter().all(|p| p.spots.is_empty()));
    // Two take turns on one spot.
    let stones = leaves.iter().filter(|p| !p.spots.is_empty()).count();
    assert_eq!(stones, leaves.len() - 1);

    let programs: HashMap<_, _> = exps(&people, &gd, &game).unwrap().into_iter().collect();
    let owned = shows::owned(SOUL_BUSINESS_SCRUBS.get());
    let unsold = shows::not(shows::by_name("Rando_FakeSold", Op::Bool));
    let once = shows::and(owned.clone(), unsold);
    let gated = |program: &Vec<Op>| {
        people
            .iter()
            .filter(|p| programs[&p.gate()] == *program)
            .count()
    };
    // The one sold and the leaves at his spot, his own and the other's.
    assert!(programs[&people.iter().find(|p| p.is(stacked)).unwrap().gate()] == once);
    assert_eq!(gated(&once) + gated(&owned), people.len());
    assert!(gated(&once) > 1);
}

/// Grog and Fado take turns at the adult Skull Kid's stump.
#[test]
fn the_stumps_skull_kid_has_no_statue_while_grog_and_fado_keep_it() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let gd = GameData::load(&romfs).unwrap();
    let hash = Placement::LWSkullKidOnStumpAdult.hash();
    let stump = |new_game: &NewGame| {
        let people = find(&romfs, new_game, &[]).unwrap();
        people.into_iter().find(|p| p.hash == hash).unwrap()
    };
    let quests = |more: &[Setting]| NewGame {
        on: Words::of([Setting::NpcSoulsQuests].iter().chain(more).copied()),
        ..Default::default()
    };
    let kept = stump(&quests(&[Setting::TradeChain]));
    assert!(kept.spots.is_empty());
    let vanilla = quests(&[]);
    let alone = stump(&vanilla);
    let gate = alone.stone_gate(0);
    let exps = exps(&[alone], &gd, &vanilla).unwrap();
    let (_, program) = exps.iter().find(|(name, _)| *name == gate).unwrap();
    let past = |step| vec![Op::read(&gd, &steps::past(step)).unwrap()];
    let grog_came = past(SubEventGetSwordBigGoron::Step02);
    let fado_left = past(SubEventGetSwordBigGoron::Step06);
    let turns = shows::or(shows::not(grog_came), fado_left);
    let missing = shows::not(shows::owned(known::ours::name::SOUL_STUMP_SKULL_KID.get()));
    assert_eq!(*program, shows::and(missing, turns));
}

/// Talon links an anchor to walk to as well, over the moat.
#[test]
fn a_sleeper_is_a_statue_where_he_sleeps() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let people = find(&romfs, &shuffled(), &[]).unwrap();
    let mut talon = None;
    let mut bed = None;
    for (_, doc) in checks::bancs(&romfs).unwrap() {
        let doc = doc.unwrap();
        let actors = checks::actors(&doc.root).unwrap();
        let hash = Placement::HCTalonAsleep.hash();
        let Some(him) = actors.iter().find(|a| hash_of(a) == Some(hash)) else {
            continue;
        };
        let ends: Vec<_> = checks::links(him).iter().filter_map(checks::dst).collect();
        let linked = actors
            .iter()
            .filter(|a| hash_of(a).is_some_and(|h| ends.contains(&h)));
        bed = linked
            .filter(|a| str_field(a, checks::GYAML) == Some(actor::ANCHOR_SLEEP.get()))
            .find_map(|a| a.look(checks::TRANSLATE).cloned());
        talon = people.iter().find(|p| p.hash == hash);
    }
    let [Some((at, _))] = &talon.unwrap().spots[..] else {
        panic!("one spot");
    };
    assert_eq!(Some(at), bed.as_ref());
}

/// A field replaces a placement's flag and keeps its negation, so each start
/// has to know the gate the game gave it.
#[test]
fn each_scenes_start_has_the_gate_it_says() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let mut own = scenes::owns();
    let mut wrong = Vec::new();
    for (rel, doc) in checks::bancs(&romfs).unwrap() {
        let doc = doc.unwrap();
        for a in checks::actors(&doc.root).unwrap() {
            let Some(says) = hash_of(a).and_then(|h| own.remove(&h)) else {
                continue;
            };
            let has = presence_of(a).map(|p| p.flag);
            if has.as_deref() != says.map(|f| f.get()) {
                wrong.push(format!("{rel}: {:?} has {has:?}", hash_of(a)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(own.is_empty(), "nowhere: {own:?}");
}

#[test]
fn two_people_in_one_scene_are_both_asked_for() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let gd = GameData::load(&romfs).unwrap();
    let box_ = Placement::KFMidoAndSariaBox.hash();
    let fields = scenes::fields(&shuffled());
    let gate = fields
        .iter()
        .find_map(|f| f.strip_prefix(&box_.to_string()));
    let gate = gate.unwrap().rsplit_once('=').unwrap().1;
    let exps = scenes::exps(&shuffled(), &gd).unwrap();
    let (_, program) = exps.iter().find(|(name, _)| name == gate).unwrap();
    use crate::known::ours::name::{SOUL_MIDO, SOUL_SARIA};
    let both = shows::and(
        shows::owned(SOUL_MIDO.get()),
        shows::owned(SOUL_SARIA.get()),
    );
    assert_eq!(*program, both);
}

/// The Bool each question `flow` gained asks.
fn new_questions(romfs: &Romfs, edit: impl Fn(&mut crate::flows::Rewrites)) -> Vec<String> {
    use crate::flows::{self, GAME_DATA, IS_BOOL, param};
    let mut rewrites = crate::flows::Rewrites::new(romfs);
    edit(&mut rewrites);
    let names = [
        known::scene::SY_OCARINA,
        known::flow::GET_STONE_OF_FIRE,
        known::flow::SAGE_OF_WATER,
        known::flow::MINI_GAME_HORSE_RACE,
        actor::NPC_PIERRE.flow(),
        actor::NPC_HYLIA_049_ADULT.flow(),
        actor::NPC_ZORA_002.flow(),
        actor::ANIMAL_COW.flow(),
        known::flow::MINI_GAME_HIT_TARGET,
        known::flow::MINI_GAME_SEQUENTIAL_CHOICE_TREASURE,
        actor::NPC_HYLIA_021_SHOP_CHILD.flow(),
        actor::NPC_HYLIA_020_SHOP_CHILD.flow(),
        actor::NPC_HYLIA_020_SHOP_ADULT.flow(),
        actor::NPC_HYLIA_018_SHOP_CHILD.flow(),
        actor::NPC_HYLIA_018_SHOP_ADULT.flow(),
        known::flow::FIELD_PLANT_MAGIC_BEAN,
        actor::NPC_HYLIA_009_CHILD.flow(),
        known::scene::SY_BANC_CHANGE_ARRIVE,
        actor::NPC_HYLIA_046_BOTTLE_SHOP_CHILD.flow(),
        known::flow::MINI_GAME_DIVING,
        actor::NPC_KOKIRI_001_SHOP_CHILD.flow(),
        actor::NPC_KOKIRI_001_SHOP_ADULT.flow(),
        known::flow::SAGE_OF_SPIRIT_RESCUE_CARPENTER,
    ];
    let mut out = Vec::new();
    for name in names {
        let was = flows::load(romfs, name).unwrap().unwrap().events.len();
        let now = rewrites.flow(name.get()).unwrap();
        let asked = flows::events(&now, IS_BOOL).into_iter();
        let new = asked.filter(|&(at, _)| usize::from(at) >= was);
        out.extend(new.map(|(_, p)| param(p, GAME_DATA).unwrap().to_owned()));
    }
    out
}

#[test]
fn the_scenes_a_flow_starts_ask_the_soul() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    use crate::known::ours::name::{
        SOUL_ANJU, SOUL_ARCHERY_GERUDO, SOUL_BAZAAR_SHOPKEEPER, SOUL_BEAN_SELLER, SOUL_BEARDED_GUY,
        SOUL_BOMBCHU_SHOPKEEPER, SOUL_BONOORU, SOUL_CHEST_GAME_MAN, SOUL_DARUNIA, SOUL_DIVING_ZORA,
        SOUL_IMPAS_HOUSEMATE, SOUL_INGO, SOUL_KAKARIKO_GREETER, SOUL_OLD_STORYTELLER,
        SOUL_POTION_SHOPKEEPER, SOUL_SHEIK, SOUL_SHIELD_FAN, SOUL_SHIRO, SOUL_SHOOTING_GALLERY_MAN,
        SOUL_SHOP_ROOF_KOKIRI, SOUL_WINDOW_SHOPPER, SOUL_ZELDA, SOUL_ZORAS,
    };
    let asked = new_questions(&romfs, |r| scenes::flows(r, &shuffled()).unwrap());
    let by_flow = [
        (SOUL_ZELDA, 1),
        (SOUL_DARUNIA, 2),
        (SOUL_INGO, 1),
        (SOUL_BONOORU, 1),
        (SOUL_OLD_STORYTELLER, 5),
        (SOUL_ANJU, 4),
        (SOUL_DIVING_ZORA, 3),
        (SOUL_ARCHERY_GERUDO, 1),
        (SOUL_SHOOTING_GALLERY_MAN, 3),
        (SOUL_CHEST_GAME_MAN, 3),
        (SOUL_BOMBCHU_SHOPKEEPER, 3),
        (SOUL_WINDOW_SHOPPER, 4),
        (SOUL_POTION_SHOPKEEPER, 7),
        (SOUL_BAZAAR_SHOPKEEPER, 6),
        (SOUL_BEAN_SELLER, 2),
        (SOUL_IMPAS_HOUSEMATE, 2),
        (SOUL_KAKARIKO_GREETER, 2),
        (SOUL_BEARDED_GUY, 2),
        (SOUL_IMPAS_HOUSEMATE, 2),
        (SOUL_KAKARIKO_GREETER, 2),
        (SOUL_ZORAS, 3),
        (SOUL_SHIELD_FAN, 3),
        (SOUL_SHOP_ROOF_KOKIRI, 1),
        (SOUL_SHIRO, 21),
    ];
    let each = |(soul, n)| std::iter::repeat_n(got_flag(soul), n);
    assert_eq!(
        asked,
        by_flow.into_iter().flat_map(each).collect::<Vec<_>>()
    );
    let asked = new_questions(&romfs, |r| serenade::split(r, &shuffled()).unwrap());
    assert_eq!(asked, [got_flag(SOUL_SHEIK)]);
}

#[test]
fn the_serenades_spot_is_wired_as_the_maps_own_doors_are() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let rel = crate::placed::static_file(known::area::ICE_CAVERN, known::map::ICE_CAVERN);
    let mut doc = BymlDoc::parse(&romfs.read(&rel).unwrap()).unwrap();
    assert!(serenade::place(&rel, &mut doc.root, &shuffled()).unwrap());
    let groups = doc.root.as_map().unwrap().get(field::AI_GROUPS.get());
    let Some(Byml::Array(groups)) = groups else {
        panic!("no logic groups");
    };
    // A module the game lacks loads without a word and joins nothing.
    let logic = |group| checks::str_field(group, "Logic").unwrap();
    let (spot, own) = groups.split_last().unwrap();
    assert!(
        own.iter().any(|g| logic(g) == logic(spot)),
        "{}",
        logic(spot)
    );
}

/// Whoever stands as a statue has every part they play in a townsperson's
/// talk asked for: with a friend of stone, the one Link speaks to goes on
/// alone.
#[test]
fn a_talk_asks_the_soul_of_each_friend_who_joins_in() {
    let Some(romfs) = dev_dump() else {
        return;
    };
    let gone = stone_actors(&romfs);
    let mut rewrites = crate::flows::Rewrites::new(&romfs);
    scenes::flows(&mut rewrites, &shuffled()).unwrap();
    let ours: HashSet<&str> = townsfolk::TOWNSFOLK.iter().map(|c| c.0.get()).collect();
    let mut wrong = Vec::new();
    let mut talks = 0;
    let stay = people::muted().map(|(who, soul)| (who.to_string(), soul));
    let hosts: Vec<_> = gone.iter().cloned().chain(stay).collect();
    for (host, soul) in &hosts {
        let Ok(Some(was)) = crate::flows::load(&romfs, host) else {
            continue;
        };
        let now = rewrites.flow(host).unwrap();
        let theirs =
            |s: &ItemName| s != *soul && (ours.contains(s.get()) || ours.contains(soul.get()));
        for (friend, of) in gone.iter().filter(|(_, s)| theirs(s)) {
            let parts: Vec<u16> = (0..was.events.len() as u16)
                .filter(|&at| talks::involves(&was, at, friend))
                .collect();
            talks += usize::from(!parts.is_empty());
            // Only its own question leads to a part of theirs.
            let owned = got_flag(of);
            let open = parts.into_iter().filter(|&at| {
                now.links_to(at).into_iter().any(|link| {
                    let ounce_formats::Link::Branch(ask, _) = link else {
                        return true;
                    };
                    let asked = crate::flows::params_of(&now.events[ask as usize].kind)
                        .and_then(|p| crate::flows::param(p, crate::flows::GAME_DATA));
                    asked != Some(&*owned) && !asks_a_soul(asked)
                })
            });
            wrong.extend(open.map(|at| format!("{host} #{at}: {friend}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Counted from the game's talks: a new one needs a look.
    assert_eq!(talks, 42);
}

/// A trio's greeting asks for one friend, then the other.
fn asks_a_soul(flag: Option<&str>) -> bool {
    flag.is_some_and(|f| living::ACTORS.iter().any(|a| got_flag(a) == f))
}

/// Everyone who's a statue or away without their soul, with it.
fn stone_actors(romfs: &Romfs) -> Vec<(String, &'static ItemName)> {
    let mut souls: HashMap<u64, &'static ItemName> =
        standing().map(|s| (s.placement.hash(), s.soul)).collect();
    let mut out: Vec<(String, &'static ItemName)> = Vec::new();
    for (_, doc) in checks::bancs(romfs).unwrap() {
        for a in checks::actors(&doc.unwrap().root).unwrap() {
            let Some(soul) = hash_of(a).and_then(|h| souls.remove(&h)) else {
                continue;
            };
            let who = checks::str_field(a, "Gyaml").unwrap().to_owned();
            if !out.iter().any(|(w, _)| *w == who) {
                out.push((who, soul));
            }
        }
    }
    out
}

/// An enemy's statue has the Triforce piece over it, while the enemy holds
/// a check: the Forest Temple's Poe sisters.
#[test]
fn a_piece_floats_over_the_statue_of_an_enemy_with_a_check() {
    let Some(romfs) = dev_dump() else { return };
    let new_game = NewGame {
        on: Words::of([Setting::EnemySoulsMiniBosses]),
        ..Default::default()
    };
    let enemies = foes::Foes::of(&romfs, &new_game).unwrap();
    let mut files = checks::banc_files(&romfs).unwrap();
    files.retain(|rel| {
        rel.split('/')
            .any(|dir| *dir == **known::area::FOREST_TEMPLE)
    });
    let maps: Vec<_> = checks::load_bancs(&romfs, files)
        .map(|(rel, doc)| (rel, doc.unwrap()))
        .collect();
    let mut people = Vec::new();
    for (rel, doc) in &maps {
        let actors = checks::actors(&doc.root).unwrap();
        people.extend(actors.iter().filter_map(|a| enemies.find(rel, a).unwrap()));
    }
    let held = |p: &Person| ItemCheck {
        holder: p.actor.clone(),
        ..checks::chest(p.hash, item::BOMB)
    };
    let pieces: Vec<_> = people.iter().map(held).collect();
    mark(&romfs, &mut people, &pieces).unwrap();
    let marked: HashMap<u64, &Person> = (people.iter())
        .filter(|p| p.mark.is_some() && !p.spots.is_empty())
        .map(|p| (p.hash, p))
        .collect();
    assert!(!marked.is_empty());
    let mut over = 0;
    for (_, doc) in &maps {
        let mut root = doc.root.clone();
        if !place(&mut root, &people).unwrap() {
            continue;
        }
        let actors = checks::actors(&root).unwrap();
        let at = |hash: u64| {
            let found = actors.iter().find(|a| hash_of(a) == Some(hash));
            found.and_then(|a| vec3(a, checks::TRANSLATE))
        };
        for p in actors.iter().filter_map(|a| marked.get(&hash_of(a)?)) {
            let stone = at(known::hash(&p.stone_gate(0))).unwrap();
            let piece = at(known::hash(&format!("{}_Mark", p.stone_gate(0)))).unwrap();
            assert_eq!([piece[0], piece[2]], [stone[0], stone[2]]);
            assert!(piece[1] > stone[1] + p.mark.unwrap().0, "{}", p.actor);
            over += 1;
        }
    }
    assert_eq!(over, marked.len());

    let dir = scratch::dir("zootr-stone-mark");
    let mut builder = ounce_romfs::ModBuilder::new(&romfs, &dir).unwrap();
    let mut tables = crate::actors::Tables::load(&romfs).unwrap();
    look::write(&romfs, &mut builder, &mut tables, &people).unwrap();
}

/// Whether `program` holds with the entries `on` set, reading each of `exps`
/// it names.
fn holds(program: &[Op], on: &HashSet<u32>, exps: &HashMap<u32, Vec<Op>>) -> bool {
    let mut stack: Vec<bool> = Vec::new();
    for op in program {
        let term = match op {
            Op::Exp(h) if exps.contains_key(h) => holds(&exps[h], on, exps),
            Op::Bool(h) | Op::Exp(h) => on.contains(h),
            Op::Not => !stack.pop().unwrap(),
            Op::And => stack.pop().unwrap() & stack.pop().unwrap(),
            Op::Or => stack.pop().unwrap() | stack.pop().unwrap(),
            // No tier of the item dealt here is in Link's bags.
            Op::IntIs(..) | Op::IntAbove(..) => false,
        };
        stack.push(term);
    }
    stack.pop().unwrap()
}

/// An enemy with a check, his vanilla twin and his statue share one spot, and
/// one of them stands there: the statue until his soul is found, then he with
/// the item, then his twin. The same for an item shown a step at a time. A
/// Peahat stood over its own statue, and a taken item's enemy beside his twin
/// (played, 2026-12-29).
#[test]
fn one_of_an_enemy_his_twin_and_his_statue_stands() {
    use crate::checks::Dropped;
    use crate::holders::links::Links;
    use crate::pickups::steps::Steps;
    use crate::pickups::{SKULLTULAS, SMALL, TOUGH};
    use crate::{picked, progressive::Lines};

    let Some(romfs) = dev_dump() else { return };
    let gd = GameData::load(&romfs).unwrap();
    let new_game = NewGame {
        on: Words::of(crate::foes::SETTINGS),
        ..Default::default()
    };
    let areas = [known::area::HYRULE_FIELD, known::area::SPIRIT_TEMPLE];
    let near = |rel: &str| rel.split('/').any(|d| areas.iter().any(|a| *d == **a));
    let mut pieces = Vec::new();
    for kind in [&SMALL, &TOUGH, &SKULLTULAS] {
        pieces.extend(kind.checks(&romfs).unwrap());
    }
    pieces.retain(|c| near(&c.file));
    let mut files = checks::banc_files(&romfs).unwrap();
    files.retain(|rel| near(rel));
    let maps: Vec<_> = checks::load_bancs(&romfs, files)
        .map(|(rel, doc)| (rel, doc.unwrap()))
        .collect();
    let enemies = foes::Foes::of(&romfs, &new_game).unwrap();
    let (lines, links) = (Lines::climbing(), Links::apart());
    for item in [item::OBJ_RUPEE_PURPLE, item::HOOKSHOT] {
        let stepped = item == item::HOOKSHOT;
        let drops: HashMap<u64, Dropped> = (pieces.iter())
            .map(|c| (c.hash, Dropped::from(item)))
            .collect();
        let mut people = Vec::new();
        for (rel, doc) in &maps {
            let actors = checks::actors(&doc.root).unwrap();
            people.extend(actors.iter().filter_map(|a| enemies.find(rel, a).unwrap()));
        }
        // Both ages' maps place some Gold Skulltulas, as `find` knows.
        people.sort_by_key(|p| p.hash);
        people.dedup_by_key(|p| p.hash);
        let mut holders = picked::holders(&pieces, &drops, links);
        hold(&mut people, &mut holders);
        let none = HashMap::new();
        let steps = Steps::new(&pieces, &drops, lines, &holders, &gd, &none, links).unwrap();
        let mut all = picked::exps(&holders, &[], &gd).unwrap();
        all.extend(exps(&people, &gd, &new_game).unwrap());
        all.extend(steps.exps.iter().cloned());
        let all: HashMap<u32, Vec<Op>> = all.into_iter().map(|(n, p)| (murmur3(n), p)).collect();
        let by_hash: HashMap<u64, &Person> = people.iter().map(|p| (p.hash, p)).collect();
        let (mut twins, mut stones, mut wrong) = (0, 0, Vec::new());
        for (rel, doc) in &maps {
            let mut root = doc.root.clone();
            picked::place(&mut root, &holders).unwrap();
            place(&mut root, &people).unwrap();
            steps.place(&mut root).unwrap();
            let actors = checks::actors(&root).unwrap();
            let gates: HashMap<u64, Presence> = (actors.iter())
                .filter_map(|a| Some((hash_of(a)?, presence_of(a)?)))
                .collect();
            for h in &holders {
                let Some(p) = by_hash.get(&h.hash) else {
                    continue;
                };
                let Some(own) = gates.get(&h.hash) else {
                    continue;
                };
                let stone = (!p.spots.is_empty()).then(|| known::hash(&p.stone_gate(0)));
                for (soul, got) in [(false, false), (true, false), (true, true)] {
                    let mut on = HashSet::new();
                    // Their own gate is open.
                    on.extend((p.own.iter().filter(|o| !o.negated)).map(|o| murmur3(&*o.flag)));
                    on.extend(soul.then(|| murmur3(got_flag(p.soul.get()))));
                    on.extend(got.then(|| murmur3(picked::flag(h.check))));
                    let stands = |gate: &Presence| {
                        holds(&[Op::Exp(murmur3(&*gate.flag))], &on, &all) != gate.negated
                    };
                    let up = [
                        stone.map(|s| stands(&gates[&s])),
                        Some(stands(own)),
                        h.twin().map(|t| stands(&gates[&t])),
                    ];
                    let want = [
                        stone.map(|_| !soul),
                        Some(soul && !got),
                        h.twin().map(|_| soul && got),
                    ];
                    if up != want {
                        wrong.push(format!("{rel} {} soul {soul} got {got}: {up:?}", p.actor));
                    }
                }
                twins += usize::from(h.twin().is_some());
                stones += usize::from(stone.is_some());
            }
        }
        assert!(wrong.is_empty(), "stepped {stepped}: {wrong:#?}");
        assert!(twins > 0 && stones > 0);
        assert_eq!(steps.exps.is_empty(), !stepped);
    }
}
