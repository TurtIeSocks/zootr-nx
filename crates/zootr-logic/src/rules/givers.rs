//! The shipped rules for what people give: the tunics and bags, the masks,
//! the frogs' songs, the minigames' prizes, the wallets and the trade chain.

use oot_api::{Ability, Check};

use super::rooms::Via;
use super::tests::{NO_SOULS, ctx, gift_of, grounded, have, way_in};
use super::{Book, Ctx};
use crate::buildings::BUILDINGS;
use crate::holders::gifts;
use crate::known::{item, map};
use crate::settings::{AdultStory, At, Bombchus, Setting};
use crate::vocab::{Beat, Event};
use crate::world::Era;

/// The flag for the broken lid over the Ice Cavern's font, where the
/// bottle that thaws King Zora is filled.
const FONT_LID: &str = "#db47af35";

#[test]
fn the_tunic_and_bag_givers_need_what_stops_or_thaws_them() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[]);
    let gift = |giver: &str| {
        let gift = gift_of(giver);
        let needs = &book.check(gift.hash()).unwrap().needs;
        book.need(needs, &c).unwrap()
    };
    let cases: [(&str, Era, &[&str]); 3] = [
        ("Link the Goron", Era::Adult, &[item::BOMB_BAG_SMALL]),
        ("King Zora", Era::Adult, &[item::BOTTLE]),
        ("Rolling Goron", Era::Child, &[item::BOMB_BAG_SMALL]),
    ];
    for (giver, era, items) in cases {
        let needs = gift(giver);
        assert!(!needs.met(&have(&[]), era), "{giver} with nothing");
        let mut held = have(items);
        if giver == "King Zora" {
            assert!(!needs.met(&held, era), "a bottle and no fire to fill it");
            held.set(FONT_LID);
        }
        assert!(needs.met(&held, era), "{giver} with {items:?}");
    }
    let sheik = book.check(Check::DMCSheikInCrater.hash()).unwrap();
    let sheik = book.need(&sheik.needs, &c).unwrap();
    let given = have(&[item::OBJ_ARMOR_GORON, item::HOOKSHOT]);
    assert!(sheik.met(&given, Era::Adult), "the given tunic counts");
}

#[test]
fn shuffled_masks_come_only_from_the_pool() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[At::On(Setting::ShuffleMasks)]);
    let (letter, saria) = (item::ZELDA_LETTER, item::MELODY_SARIA_SONG);
    let skull = book.resolve(Ability::SkullMask, &c).unwrap();
    assert!(!skull.met(&have(&[letter]), Era::Child));
    assert!(skull.met(&have(&[item::MASK_SKULL]), Era::Child));
    let truth = book.resolve(Ability::MaskOfTruth, &c).unwrap();
    assert!(!truth.met(&have(&[letter, item::OCARINA_FAIRY, saria]), Era::Child));
    assert!(truth.met(&have(&[item::MASK_TRUTH]), Era::Adult));
}

/// The frogs give their heart piece for the Song of Storms alone, the
/// first time they hear it; their bug game opens once they've heard
/// all six songs.
#[test]
fn the_frogs_heart_piece_needs_only_the_song_of_storms() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[]);
    let need = |giver: &str| {
        let gift = gift_of(giver);
        book.need(&book.check(gift.hash()).unwrap().needs, &c)
            .unwrap()
    };
    let storms: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_STORM_SONG];
    let songs = need("Frogs' Songs");
    assert!(songs.met(&have(storms), Era::Child));
    assert!(!songs.met(&have(&[item::OCARINA_FAIRY]), Era::Child));
    assert!(!need("Frogs' Ocarina Game").met(&have(storms), Era::Child));
}

/// Each of the frogs' other five songs earns its own check, with that
/// song alone.
#[test]
fn each_frog_song_needs_only_itself() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[]);
    let songs = [
        ("Frogs: Zelda's Lullaby", item::MELODY_ZELDA_LULLABY),
        ("Frogs: Saria's Song", item::MELODY_SARIA_SONG),
        ("Frogs: Epona's Song", item::MELODY_EPONA_SONG),
        ("Frogs: Sun's Song", item::MELODY_SUN_SONG),
        ("Frogs: Song of Time", item::MELODY_TIME_SONG),
    ];
    for (giver, own) in songs {
        let gift = gift_of(giver);
        let needs = &book.check(gift.hash()).unwrap().needs;
        let need = book.need(needs, &c).unwrap();
        for (_, song) in songs {
            let met = need.met(&have(&[item::OCARINA_FAIRY, song]), Era::Child);
            assert_eq!(met, song == own, "{giver} with {song}");
        }
        assert!(!need.met(&have(&[own]), Era::Child), "{giver}, no ocarina");
    }
}

#[test]
fn each_minigame_prize_needs_what_its_game_does() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let on = [
        Bombchus::BombBag.at(),
        At::Off(Setting::ShuffleMasks),
        At::Off(Setting::LockOverworldDoors),
    ];
    let c = ctx(true, &[&on[..], &NO_SOULS].concat());
    let bow = item::RANGE_BOW;
    let (sling, gerudo) = (item::RANGE_SLING_SHOT, item::TOKEN_GERUDO);
    let (letter, saria) = (item::ZELDA_LETTER, item::MELODY_SARIA_SONG);
    let ocarina = item::OCARINA_FAIRY;
    let epona = item::MELODY_EPONA_SONG;
    // The alley opens with the Goron's Ruby and lends its own Bombchus.
    let ruby = Beat::KingDodongo.id();
    let cases: Vec<(&str, Era, Vec<&str>)> = vec![
        ("Bombchu bowling: first prize", Era::Child, vec![&ruby]),
        ("Bombchu bowling: second prize", Era::Child, vec![&ruby]),
        ("Bombchu bowling: third prize", Era::Child, vec![&ruby]),
        (
            "Horseback archery: quiver",
            Era::Adult,
            vec![bow, ocarina, epona, gerudo],
        ),
        ("Market shooting gallery", Era::Child, vec![]),
        ("Kakariko shooting gallery", Era::Adult, vec![bow]),
        ("Lost Woods target", Era::Child, vec![sling]),
        ("Talon's cuccos", Era::Child, vec![item::ALARM_CUCCO]),
        ("Deku Theater: Skull Mask", Era::Child, vec![letter]),
        (
            "Deku Theater: Mask of Truth",
            Era::Child,
            vec![letter, ocarina, saria],
        ),
    ];
    for (giver, era, items) in cases {
        let gift = gift_of(giver);
        let needs = &book.check(gift.hash()).unwrap().needs;
        let needs = book.need(needs, &c).unwrap();
        assert!(needs.met(&have(&items), era), "{giver} with {items:?}");
        for gone in 0..items.len() {
            let mut fewer = items.clone();
            fewer.remove(gone);
            assert!(
                !needs.met(&have(&fewer), era),
                "{giver} without {}",
                items[gone]
            );
        }
    }
}

#[test]
fn with_the_kokiri_wallet_shuffled_every_paid_check_needs_a_wallet() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let gift = |c: &Ctx, giver: &str| {
        let gift = gift_of(giver);
        book.need(&book.check(gift.hash()).unwrap().needs, c)
            .unwrap()
    };
    let kept = ctx(true, &[]);
    let shuffled = Ctx {
        lines: crate::progressive::Lines {
            kokiri_wallet: true,
            ..Default::default()
        },
        ..ctx(true, &[At::On(Setting::ShuffleKokiriWallet)])
    };
    let none = have(&[]);
    for giver in ["Market shooting gallery", "Diving game", "Dampe's dig"] {
        assert!(gift(&kept, giver).met(&none, Era::Child), "{giver}");
        let needs = gift(&shuffled, giver);
        assert!(!needs.met(&none, Era::Child), "{giver}");
        for wallet in [
            crate::known::ours::name::KOKIRI_WALLET,
            item::WALLET_MEDIUM,
            item::WALLET_LARGE,
        ] {
            assert!(needs.met(&have(&[wallet]), Era::Child), "{giver} {wallet}");
        }
    }
}

/// The races' chests ask for Dampe, who opens the way, and for no tool.
#[test]
fn the_minigame_chests_need_the_lens_and_the_races_only_dampe() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[]);
    let chest = |hash| book.need(&book.check(hash).unwrap().needs, &c).unwrap();
    let [treasure, hookshot, heart] = gifts::PRIZE_CHESTS.map(chest);
    let lens: [&str; 2] = [crate::known::ours::MAGIC_METER, item::GLASS_TRUTH];
    assert!(treasure.met(&have(&lens), Era::Child));
    assert!(!treasure.met(&have(&lens[..1]), Era::Child));
    assert!(!treasure.met(&have(&[]), Era::Child));
    for race in [hookshot, heart] {
        assert!(!race.met(&have(&[]), Era::Adult));
        assert!(race.met(&have(&[crate::known::ours::SOUL_DAMPE]), Era::Adult));
    }
    let kept = ctx(true, &NO_SOULS);
    for hash in &gifts::PRIZE_CHESTS[1..] {
        let race = book.need(&book.check(*hash).unwrap().needs, &kept);
        assert!(race.unwrap().met(&have(&[]), Era::Adult));
    }
}

#[test]
fn the_new_givers_need_their_rules_and_nothing_less() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let story = |needs: AdultStory| {
        let on = [&NO_SOULS[..], &[needs.into()]].concat();
        grounded(ctx(true, &on))
    };
    let c = story(AdultStory::Bosses);
    // Placed pickups have no giver, so these are by hash.
    let pickups = [
        ("Fire Arrows", Check::LHSun.hash()),
        ("Ruto's letter", Check::LHUnderwaterItem.hash()),
    ];
    let gift = |giver: &str| {
        let hash = match pickups.iter().find(|p| p.0 == giver) {
            Some(p) => p.1,
            None => {
                let gift = gift_of(giver);
                gift.hash()
            }
        };
        let needs = &book.check(hash).unwrap().needs;
        book.need(needs, &c).unwrap()
    };
    let poes: [&str; 4] = [
        item::BOTTLE,
        item::RANGE_BOW,
        item::OCARINA_FAIRY,
        item::MELODY_EPONA_SONG,
    ];
    let (bongo, twinrova, morpha) = (
        Beat::BongoBongo.id(),
        Beat::Twinrova.id(),
        Beat::Morpha.id(),
    );
    // The child records the melody for Pierre; only the adult gets it (#1402).
    let recorded = Event::RecordedScarecrowsSong.id();
    let cases: [(&str, Era, &[&str]); 7] = [
        (
            "Light Arrows",
            Era::Adult,
            &[bongo.as_str(), twinrova.as_str()][..],
        ),
        ("Poe collector", Era::Adult, &poes[..]),
        (
            "Fire Arrows",
            Era::Adult,
            &[item::RANGE_BOW, morpha.as_str()][..],
        ),
        ("Ruto's letter", Era::Child, &[item::SCALE_SILVER.get()][..]),
        ("Weird Egg", Era::Child, &[][..]),
        ("Potion shop bottle", Era::Child, &[][..]),
        (
            "Bonooru",
            Era::Adult,
            &[item::OCARINA_FAIRY, recorded.as_str()][..],
        ),
    ];
    for (giver, era, items) in cases {
        let needs = gift(giver);
        assert!(needs.met(&have(items), era), "{giver} with {items:?}");
        for (i, left) in items.iter().enumerate() {
            let mut rest = items.to_vec();
            rest.remove(i);
            assert!(!needs.met(&have(&rest), era), "{giver} without {left}");
        }
    }
    // By Medallions the Light Arrows' scene waits on two of them, and no boss.
    let arrows = &book.check(gift_of("Light Arrows").hash()).unwrap().needs;
    let needs = book.need(arrows, &story(AdultStory::Medallions)).unwrap();
    let medals = [item::MEDAL_SHADOW.get(), item::MEDAL_SPIRIT.get()];
    assert!(needs.met(&have(&medals), Era::Adult));
    for lacking in [&medals[..1], &medals[1..], &[&*bongo, &*twinrova]] {
        assert!(!needs.met(&have(lacking), Era::Adult), "{lacking:?}");
    }
    assert!(!gift("Poe collector").met(&have(&poes), Era::Child));
    // Bonooru's check stands in the adult lake's map, so a child can't take it.
    let song = gift_of("Bonooru");
    let song = book.check(song.hash()).unwrap();
    assert!(matches!(song.places[..], [(_, Era::Adult)]));
    // The House of Skulltula stands in every copy of Kakariko.
    for n in [10, 20, 30, 40, 50, 100] {
        let reward = gift_of(&format!("House of Skulltula: {n}"));
        let reward = book.check(reward.hash()).unwrap();
        for era in Era::BOTH {
            assert!(reward.places.iter().any(|p| p.1 == era), "{n} as {era}");
        }
    }
    // The cracked walls before Medigoron are on the room link into his
    // room, so his sale doesn't ask for a blast.
    let room = "goron-city-medigoron";
    let sale = book.check(gift_of("Medigoron").hash()).unwrap();
    assert_eq!(sale.region.as_deref(), Some(room));
    assert!(gift("Medigoron").met(&have(&[]), Era::Adult));
    let node = map::GORON_CITY_ADULT.get();
    let city = "a".parse().unwrap();
    let knife = way_in(book, node, room, city, Via::Walk);
    let knife = book.need(knife, &c).unwrap();
    for blast in [item::BOMB_BAG_SMALL, item::HAMMER] {
        assert!(knife.met(&have(&[blast]), Era::Adult), "{blast}");
    }
    assert!(!knife.met(&have(&[]), Era::Adult));
    assert!(!knife.met(&have(&[item::HAMMER]), Era::Child));
    // The bean seller sits upriver: the boulders at Zora River's mouth
    // are on the room link up, so his rule doesn't ask for them.
    let upriver = "zora-river-upriver";
    let seller = gift_of("Bean seller");
    let seller = book.check(seller.hash()).unwrap();
    assert_eq!(seller.region.as_deref(), Some(upriver));
    let node = map::ZORA_RIVER_CHILD.get();
    let mouth = "ac".parse().unwrap();
    let way = way_in(book, node, upriver, mouth, Via::Walk);
    let past = book.need(way, &c).unwrap();
    assert!(!past.met(&have(&[]), Era::Child));
    assert!(past.met(&have(&[item::BOMB_BAG_SMALL]), Era::Child));
    assert!(gift("Bean seller").met(&have(&[]), Era::Child));
    let with = |bottle: &str| {
        let song = item::MELODY_EPONA_SONG.get();
        let held = poes[1..3].iter().copied().chain([bottle, song]);
        gift("Poe collector").met(&have(&held.collect::<Vec<_>>()), Era::Adult)
    };
    assert!(
        !with(item::BOTTLE_LETTER.get()),
        "the letter fills its bottle"
    );
    assert!(with(&Event::LetterRead.id()), "King Zora leaves it empty");
    // Talon sleeps by the courtyard's crates until the cucco wakes him,
    // and only a jump crosses from his crates into the drain (the
    // maintainer's play, 2026-12-14).
    let feather = crate::known::ours::name::KOKIRIS_FEATHER.get();
    for giver in ["Zelda's letter", "Impa"] {
        assert!(!gift(giver).met(&have(&[]), Era::Child), "{giver}");
        let woken = have(&[item::ALARM_CUCCO]);
        assert!(!gift(giver).met(&woken, Era::Child), "{giver}");
        let crossed = have(&[item::ALARM_CUCCO, feather]);
        assert!(gift(giver).met(&crossed, Era::Child), "{giver}");
    }
}

#[test]
fn the_sword_wants_the_claim_check_which_the_chain_gives() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(false, &[At::Off(Setting::LockOverworldDoors)]);
    let biggoron = gift_of("Biggoron");
    let sword = &book.check(biggoron.hash()).unwrap().needs;
    let sword = book.need(sword, &c).unwrap();
    assert!(sword.met(&have(&[item::CLAIM_CHECK]), Era::Adult));
    assert!(!sword.met(&have(&[]), Era::Adult));
    // Both stand at the summit, whose boulder is a link.
    let summit = Some("death-mountain-trail-summit");
    assert_eq!(
        book.check(biggoron.hash()).unwrap().region.as_deref(),
        summit
    );
    let chain = book
        .sources
        .iter()
        .find(|s| s.name == "Claim Check")
        .unwrap();
    assert_eq!(chain.region.as_deref(), summit);
    let expr = &chain.expr;
    let chain = book.need(expr, &c).unwrap();
    let all: [&str; 4] = [
        item::OCARINA_FAIRY,
        item::MELODY_ZELDA_LULLABY,
        item::BOTTLE,
        item::LONGSHOT,
    ];
    let filled = |items: &[&str]| {
        let mut held = have(items);
        held.set(FONT_LID);
        held
    };
    assert!(chain.met(&filled(&all), Era::Adult));
    assert!(!chain.met(&have(&all), Era::Adult), "the font's lid is on");
    for (i, left) in all.iter().enumerate() {
        let mut rest = all.to_vec();
        rest.remove(i);
        assert!(!chain.met(&filled(&rest), Era::Adult), "without {left}");
    }
    // The lake's tunnel into the domain, and Morpha thawing the King.
    let morpha = Beat::Morpha.id();
    let other: [&str; 3] = [item::SCALE_SILVER, &morpha, item::LONGSHOT];
    assert!(chain.met(&have(&other), Era::Adult));
    // Talon, Granny and the scientist trade indoors: with the doors
    // locked, each one's own key.
    let locked = ctx(false, &[At::On(Setting::LockOverworldDoors)]);
    let chain = book.need(expr, &locked).unwrap();
    let keys: Vec<&str> = (BUILDINGS.iter())
        .filter(|b| {
            let doors = ["boss-house", "grannys-potion-shop", "hylia-lab"];
            doors.iter().any(|d| b.word() == format!("door-{d}"))
        })
        .map(|b| b.actor.get())
        .collect();
    assert_eq!(keys.len(), 3);
    let all = [&all[..], &keys].concat();
    assert!(chain.met(&filled(&all), Era::Adult));
    for key in &keys {
        let rest: Vec<&str> = all.iter().filter(|i| *i != key).copied().collect();
        assert!(!chain.met(&filled(&rest), Era::Adult), "without {key}");
    }
}

#[test]
fn talon_takes_the_pocket_cucco_or_the_egg_it_hatches_from() {
    needs_names!();
    let book = Book::built_in().unwrap();
    let c = ctx(true, &[]);
    let talon = gift_of("Talon: Pocket Cucco");
    let needs = &book.check(talon.hash()).unwrap().needs;
    let needs = book.need(needs, &c).unwrap();
    for held in [item::POCKET_EGG, item::POCKET_CUCCO] {
        assert!(needs.met(&have(&[held]), Era::Adult), "{held}");
    }
    assert!(!needs.met(&have(&[]), Era::Adult));
}
