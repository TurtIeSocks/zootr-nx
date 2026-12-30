//! The lists of checks kept in the logic data, against what logic reaches:
//! the reviewed ones no age can get and logic's gaps (`impossible`) holding
//! every item, and the always list holding nothing. The spots both ages
//! have, against the game's maps. And what `oot-api` says each
//! check holds, against the game.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use oot_api::Check;
use ounce_romfs::Romfs;
use zootr_edits::start_edits;
use zootr_game::checks::ItemCheck;
use zootr_game::game::{Release, dev_dump, dev_dump_of, no_names};
use zootr_ids::settings::{Setting, favorites};
use zootr_logic::holders::links::table as spots;
use zootr_logic::holders::{roster, vanilla};
use zootr_logic::impossible::{Mark, every_kind, listed, marks};
use zootr_logic::logic::{World, held};
use zootr_logic::rules::{Book, Ctx, LOGIC_DIR, data, tricks};
use zootr_seed::bare::always;
use zootr_seed::fill::provable;
use zootr_seed::shuffle::{Fixed, deal};

/// Both lists, by check.
fn lists() -> BTreeMap<u64, Mark> {
    marks(data::tree()).unwrap()
}

/// What a seed with every kind on deals, and what logic makes of it.
struct Reached {
    checks: Vec<ItemCheck>,
    /// The checks the shuffle deals, by hash.
    free: Vec<u64>,
    /// Those of them logic reaches holding every item.
    provable: HashSet<u64>,
}

/// Every kind on, and the toggles `on` too.
fn reached(romfs: &Romfs, on: &[Setting]) -> Reached {
    let mut settings = every_kind();
    settings.extend(on.iter().map(|&t| (t, true.into())));
    let new_game = start_edits::new_game(&favorites::randomizer_and(settings)).unwrap();
    let checks = roster::dealt(romfs, &new_game).unwrap();
    let book = Book::built_in().unwrap();
    let world = World::build(romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
    let fixed = Fixed::new();
    let deal = deal(&checks, &fixed, &new_game).unwrap();
    let provable = provable(&world, &checks, &deal, &held::start(&new_game));
    let free = deal.free.iter().map(|c| c.hash).collect();
    Reached {
        checks,
        free,
        provable,
    }
}

/// Listed for a child without a tool of the adult's: the Crater's red
/// boulders (the Hammer), its pots by the Goron City door (the Hover Boots
/// or the Hookshot, with Darunia's chamber shut), and the silver rocks only
/// the child's Goron City and Zora's Fountain have, with the pots under one
/// and the small enemies past them (the Silver or Golden Gauntlets).
#[test]
fn a_both_ages_toggle_brings_the_checks_listed_for_it_back() {
    let Some(romfs) = dev_dump() else { return };
    let boulders = [
        Check::DMCNearFireTempleRedBoulder1,
        Check::DMCNearFireTempleRedBoulder3,
        Check::DMCNearFireTempleRedBoulder2,
        Check::DMCNearDekuScrubRedBoulder3,
    ]
    .map(|p| p.hash());
    let pots = [Check::DMCNearGCChildPot1, Check::DMCNearGCChildPot2].map(|p| p.hash());
    let rocks: Vec<u64> = (lists().into_iter())
        .filter(|(_, m)| m.impossible && m.why.contains("Silver or Golden Gauntlets on"))
        .map(|(h, _)| h)
        .collect();
    assert_eq!(rocks.len(), 34);
    let kinds = [&boulders[..], &pots, &rocks];
    assert!(kinds.iter().all(|k| k.iter().all(|&h| listed(h))));
    let back = |on: &[Setting]| {
        let provable = reached(&romfs, on).provable;
        kinds.map(|k| k.iter().filter(|h| provable.contains(h)).count())
    };
    let hammer = [
        Setting::BothAgesHammer,
        Setting::BothAgesHoverBoots,
        Setting::BothAgesSilverGauntlets,
    ];
    assert_eq!(back(&hammer), [4, 2, 34]);
    let hookshot = [Setting::BothAgesHookshot, Setting::BothAgesGoldenGauntlets];
    assert_eq!(back(&hookshot), [0, 2, 34], "no Hammer, no boulders");
}

#[test]
fn the_list_is_every_check_logic_reaches_no_copy_of() {
    let Some(romfs) = dev_dump() else { return };
    let Reached {
        checks,
        free,
        provable,
    } = reached(&romfs, &[]);
    let name = |h: u64| {
        let c = checks.iter().find(|c| c.hash == h);
        let named = Book::name(h).map(str::to_owned);
        let what = c.map(|c| format!("{} {}", c.area, c.holder));
        format!("{} ({h})", named.or(what).unwrap_or_default())
    };
    let marks = lists();
    let unreached: BTreeSet<String> = (free.iter().copied())
        .filter(|&h| !provable.contains(&h) && !marks.contains_key(&h))
        .map(name)
        .collect();
    // The checks of the list of `impossible` ones, or of gaps, it reaches.
    let found = |impossible: bool| -> BTreeSet<String> {
        (marks.iter())
            .filter(|(h, m)| m.impossible == impossible && provable.contains(h))
            .map(|(h, _)| name(*h))
            .collect()
    };
    let closed: BTreeSet<String> = found(false);
    let reached: BTreeSet<String> = found(true);
    assert!(
        unreached.is_empty(),
        "logic reaches no copy of these, in neither list: a new gap to fix, or a check to list after review:\n{}",
        unreached.into_iter().collect::<Vec<_>>().join("\n")
    );
    assert!(
        reached.is_empty(),
        "listed, but logic reaches them:\n{}",
        reached.into_iter().collect::<Vec<_>>().join("\n")
    );
    assert!(
        closed.is_empty(),
        "listed gaps logic now reaches: take their `gap` out:\n{}",
        closed.into_iter().collect::<Vec<_>>().join("\n")
    );
}

/// Fails when the committed list isn't what logic reaches now. Rewrite it
/// with `ZOOTR_ALWAYS=update`.
#[test]
fn the_always_list_is_fresh() {
    let Some(romfs) = dev_dump() else { return };
    let fresh = always::text(&always::rows(&romfs, Book::built_in().unwrap()).unwrap());
    is_fresh(always::FILE, &fresh, "always");
}

/// Fails when the committed list isn't the spots both ages have now. Rewrite
/// it with `ZOOTR_SHARED_SPOTS=update`.
#[test]
fn the_shared_spots_list_is_fresh() {
    let Some(romfs) = dev_dump() else { return };
    is_fresh(spots::FILE, &spots::text(&romfs).unwrap(), "shared-spots");
}

/// Fails when a rule joined or left one of the toggles for the Lens or a
/// tunic: read what the toggle says it covers, then rewrite the list with
/// `ZOOTR_TRICKS=update`.
#[test]
fn the_tricks_list_is_fresh() {
    if no_names() {
        return;
    }
    let fresh = tricks::text(Book::built_in().unwrap());
    is_fresh(tricks::FILE, &fresh, "tricks");
}

/// Hold `file` in the logic data to `fresh`, writing it first when the make
/// target `make` runs this.
fn is_fresh(file: &str, fresh: &str, make: &str) {
    let path = Path::new(LOGIC_DIR).join(file);
    let ask = format!("ZOOTR_{}", make.replace('-', "_").to_uppercase());
    if std::env::var(ask).as_deref() == Ok("update") {
        std::fs::write(&path, fresh).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    let lines = |t: &str| t.lines().map(str::to_owned).collect::<BTreeSet<_>>();
    let (old, new) = (lines(&committed), lines(fresh));
    let gone: Vec<&String> = old.difference(&new).collect();
    let came: Vec<&String> = new.difference(&old).collect();
    assert!(
        committed == fresh,
        "{file} is stale: {} lines gone, {} new\n- {}\n+ {}\nRewrite it: make {make}",
        gone.len(),
        came.len(),
        (gone.iter().map(|s| s.as_str()).collect::<Vec<_>>()).join("\n- "),
        (came.iter().map(|s| s.as_str()).collect::<Vec<_>>()).join("\n+ "),
    );
}

/// `oot-api` answers from a table we commit, the same for both releases.
#[test]
fn each_check_holds_what_the_game_has_there() {
    for release in [Release::V111, Release::V100] {
        let Some(romfs) = dev_dump_of(release) else {
            return;
        };
        let game = vanilla::all(&romfs, Book::built_in().unwrap()).unwrap();
        let stale = |check: &&Check| {
            game.get(check).is_none_or(|held| {
                held.item.as_ref() != check.item()
                    || !held.maps.iter().eq(check.maps().iter().copied())
            })
        };
        let stale: Vec<_> = Check::ALL.iter().filter(stale).collect();
        assert!(
            stale.is_empty(),
            "{release:?}: run `zootr api lock` for {stale:?}"
        );
    }
}
