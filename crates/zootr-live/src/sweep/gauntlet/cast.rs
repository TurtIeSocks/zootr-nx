//! Which check stands for each holder kind. Every check the sweep can
//! trigger belongs to one of [`HOLDERS`], and a run takes another of each
//! kind by its seed, so the nights get round them all. What has no trigger
//! is on [`NO_TRIGGER`] with why.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};
use ounce_romfs::Romfs;

use super::grid::{self, Cell, HOLDERS};
use crate::dev::Place;
use crate::sweep::night;
use crate::sweep::plan::swapped::heaped;
use crate::sweep::plan::{Planned, Trigger};
use oot_api::Check;
use zootr_game::checks::{self, CHEST};
use zootr_game::known::{actor, flow, item};
use zootr_game::rng::Rng;
use zootr_ids::settings::{At, DungeonRewards, Setting, Settings};
use zootr_logic::holders::gifts::{self, Gift, How};
use zootr_logic::holders::pickups::{self, Kind, foes, seats, trees};
use zootr_logic::holders::{cows, fairies, fish, goron_pot, scrubs, shops, signs};
use zootr_logic::rules::Book;
use zootr_seed::generate::{Extras, Spot, bench};

/// The small rock with bugs under it, like the one at the Graveyard's way in.
pub(super) const BUG_ROCK: &str = "bug-rock";

/// The kinds whose holder's actor says which they are. A bug rock is one
/// of [`pickups::ROCKS`], so [`kind_of`] looks at it first.
const PLACED: [(&Kind, &str); 25] = [
    (&pickups::POTS, "pot"),
    (&pickups::CRATES, "crate"),
    (&pickups::GRASS, "grass"),
    (&pickups::TALL_GRASS, "grass"),
    (&pickups::FIELD_GRASS, "grass"),
    (&pickups::BUSHES, "bush"),
    (&pickups::ROCKS, "rock"),
    (&seats::BOULDERS, "boulder"),
    (&seats::RED_BOULDERS, "red-boulder"),
    (&seats::SILVER_ROCKS, "silver-rock"),
    (&seats::GOLD_ROCKS, "gold-rock"),
    (&trees::TREES, "tree"),
    (&pickups::HIVES, "beehive"),
    (&pickups::FREESTANDING, "freestanding"),
    (&pickups::LOOSE, "loose"),
    (&pickups::LOOSE_KEYS, "loose"),
    (&pickups::RUTOS_LETTER, "loose"),
    (&pickups::SILVER, "silver-rupee"),
    (&pickups::BOSS_HEARTS, "boss-heart"),
    (&pickups::SKULLTULAS, "skulltula"),
    (&foes::SMALL, "small-enemy"),
    (&foes::TOUGH, "tough-enemy"),
    (&foes::MINI_BOSSES, "mini-boss"),
    (&pickups::FLYING_POTS, "flying-pot"),
    (&pickups::BUTTERFLIES, "butterfly"),
];

/// The name in [`HOLDERS`] of the kind `spot` is, none for one no row
/// stands for.
pub fn kind_of(spot: &Spot) -> Option<&'static str> {
    let holder = spot.holder.as_str();
    if let Some(gift) = gifts::by_hash(spot.hash) {
        return Some(gift_kind(gift));
    }
    let named = [
        (gifts::PRIZE_CHESTS.contains(&spot.hash), "minigame"),
        (holder == **actor::OBJ_LIFT_ROCK_A_03, BUG_ROCK),
        (cows::is_holder(holder), "cow"),
        (shops::is_holder(holder), "shop"),
        (holder.starts_with(scrubs::HOLDER), "scrub"),
        (signs::is_holder(holder), "sign"),
        (fish::is_holder(holder), "fish"),
        (holder == **item::OBJ_FAIRY_SPIRIT, "song-fairy"),
        (fairies::is_holder(holder), "fairy"),
    ];
    if let Some((_, kind)) = named.into_iter().find(|(is, _)| *is) {
        return Some(kind);
    }
    if holder.starts_with(CHEST) {
        let big = checks::is_big(&checks::host(holder));
        return Some(if big { "big-chest" } else { "small-chest" });
    }
    (PLACED.iter())
        .find(|(kind, _)| kind.places(holder))
        .map(|(_, name)| *name)
}

/// The kind of a gift, by how it reaches Link.
fn gift_kind(gift: &Gift) -> &'static str {
    let dealt_by = |id: Setting| gift.setting == Some(At::On(id));
    if gift.setting == Some(DungeonRewards::Anywhere.at()) {
        return "dungeon-reward";
    }
    match gift.how {
        How::Pedestal => return "master-sword",
        How::Sale { .. } | How::Shop => return "merchant",
        _ => {}
    }
    if dealt_by(Setting::RunningRace) {
        "running-man"
    } else if dealt_by(Setting::Beggar) {
        "beggar"
    } else if gift.flow == flow::SUB_EVENT_FIND_RICHARD {
        "lost-dog"
    } else if dealt_by(Setting::TradeChain) {
        "trade"
    } else if gift.item.starts_with(item::MELODY_FIRE_BOLERO.stem()) {
        "song"
    } else if gift.giver.contains("Great Fairy") {
        "great-fairy"
    } else {
        "npc-gift"
    }
}

/// Checks the sweep can't try yet.
#[derive(Debug)]
pub struct Untried {
    /// What they are.
    pub name: &'static str,
    /// Whether a spot the sweep skips is one, by what it is and why it's
    /// skipped.
    pub is: fn(&Spot, &str) -> bool,
    /// How many there are, so one more is a choice.
    pub checks: usize,
    pub why: &'static str,
}

/// Whether the sweep skipped a gift for one of `kinds`.
fn out_of_scope(why: &str, kinds: &[&str]) -> bool {
    (why.strip_prefix("out of scope: ")).is_some_and(|kind| kinds.contains(&kind))
}

/// Every reason a check in play has no trigger, the first that fits a check
/// its own. One that gets a trigger comes off, and a new check goes on only
/// when nothing can take it.
pub const NO_TRIGGER: [Untried; 8] = [
    Untried {
        name: "maps no warp reaches",
        is: |_, why| why.starts_with("no arrival point"),
        checks: 46,
        why: "an event loads the map",
    },
    Untried {
        name: "games",
        is: |s, why| {
            const GAMES: [&str; 5] = ["archery", "bowling", "fishing", "minigame", "the dig"];
            out_of_scope(why, &GAMES) || gifts::PRIZE_CHESTS.contains(&s.hash)
        },
        checks: 24,
        why: "the prize is won by playing the game",
    },
    Untried {
        name: "scenes",
        is: |_, why| out_of_scope(why, &["cutscene"]),
        checks: 7,
        why: "a scene gives it, past quest steps of its own",
    },
    Untried {
        name: "the House of Skulltula",
        is: |_, why| out_of_scope(why, &["token reward"]),
        checks: 6,
        why: "given for the tokens Link holds: not built yet",
    },
    Untried {
        name: "gifts nobody hands over",
        is: |_, why| why.starts_with("no trigger"),
        checks: 7,
        why: "an event of its own gives it, and the sweep knows none of them yet",
    },
    Untried {
        name: "the thieves' keys",
        is: |s, _| s.holder == pickups::THIEF,
        checks: 4,
        why: "the carpenters' flow brings her key once she's beaten",
    },
    Untried {
        name: "cracked walls and floors",
        is: |s, _| pickups::WALLS.places(&s.holder),
        checks: 48,
        why: "a bomb or the hammer breaks one, and the sweep hasn't been taught where to stand",
    },
    Untried {
        name: "one of a kind",
        is: |s, _| pickups::FIRE_ARROWS.places(&s.holder) || goron_pot::is_holder(&s.holder),
        checks: 2,
        why: "the Fire Arrows come of a shot at the sun, and the big Goron pot's of a bomb in it",
    },
];

/// A cell of each of `items`' kinds at each check named, or of the one kind
/// its holder kind leads with when none is: what a run failed on, tried
/// again. `planned` is every check of the seed.
pub fn asked(checks: &[String], items: &[String], planned: &[Planned]) -> Result<Vec<Cell>> {
    let items = grid::item_kinds(items)?;
    let mut cells = vec![];
    for name in checks {
        let check = Check::from_name(name).with_context(|| format!("no check {name}"))?;
        let p = (planned.iter().find(|p| p.spot.hash == check))
            .with_context(|| format!("{name} isn't in play in a gauntlet seed"))?;
        if let Trigger::Skip(why) = &p.trigger {
            bail!("{name} has no trigger: {why}");
        }
        ensure!(!p.spot.impossible, "Link can't get {name}");
        let kind = kind_of(&p.spot).and_then(|k| HOLDERS.iter().position(|h| h.name == k));
        let holder_kind = kind.with_context(|| format!("{name} is of no holder kind"))?;
        let of = |item_kind| Cell {
            holder_kind,
            item_kind,
            holder: p.spot.hash,
        };
        match items.is_empty() {
            true => cells.push(of(grid::led(holder_kind))),
            false => cells.extend(items.iter().copied().map(of)),
        }
    }
    Ok(cells)
}

/// The check that stands for each of [`HOLDERS`] in a run.
#[derive(Debug)]
pub struct Cast([u64; HOLDERS.len()]);

impl Cast {
    /// Each kind's own check, the one its row names.
    pub fn named() -> Self {
        Self(HOLDERS.map(|k| k.holder.hash()))
    }

    /// One of each kind's checks in `planned` that the sweep can trigger and
    /// Link can get, picked by `seed`: the named one for a kind in `named`, or for one
    /// that has none.
    pub fn picked(planned: &[Planned], seed: u64, named: &[String]) -> Self {
        let mut of: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
        let tried = |p: &&Planned| {
            !p.spot.impossible && !heaped(p) && !matches!(p.trigger, Trigger::Skip(_))
        };
        for p in planned.iter().filter(tried) {
            if let Some(kind) = kind_of(&p.spot) {
                of.entry(kind).or_default().push(p.spot.hash);
            }
        }
        Self(HOLDERS.map(|k| {
            let rolled = (of.get_mut(k.name))
                .filter(|_| !named.iter().any(|n| n == k.name))
                .map(|checks| {
                    checks.sort_unstable();
                    let at = Rng::named(seed, k.name).below(checks.len() as u64);
                    checks[at as usize]
                });
            rolled.unwrap_or(k.holder.hash())
        }))
    }

    /// [`Cast::picked`] of a seed with `settings`.
    pub fn of(
        romfs: &Romfs,
        settings: &Settings,
        places: &BTreeSet<Place>,
        (seed, named): (u64, &[String]),
    ) -> Result<Self> {
        for n in named {
            ensure!(HOLDERS.iter().any(|k| k.name == n), "no holder kind {n}");
        }
        let planned = Self::choices(romfs, settings, places, seed)?;
        Ok(Self::picked(&planned, seed, named))
    }

    /// Every check of a `seed` with `settings`, planned.
    pub fn choices(
        romfs: &Romfs,
        settings: &Settings,
        places: &BTreeSet<Place>,
        seed: u64,
    ) -> Result<Vec<Planned>> {
        let dealt = bench(romfs, seed, settings, &Extras::default(), Book::built_in()?)?;
        night::planned(romfs, &dealt.spots, places)
    }

    /// `cells` with each kind's named check swapped for the one that stands
    /// for it. A cell with a holder of its own, as `items`' have, keeps it.
    pub fn deal(&self, cells: Vec<Cell>) -> Vec<Cell> {
        cells
            .into_iter()
            .map(|c| match c.is_named() {
                true => Cell {
                    holder: self.0[c.holder_kind],
                    ..c
                },
                false => c,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::grid::Run;
    use super::*;
    use zootr_game::known::map;

    /// A spot of `hash` held by `holder`, that the sweep opens.
    fn open(hash: u64, holder: &str) -> Planned {
        let mut p = Planned::open(map::KOKIRI_FOREST_CHILD);
        p.spot.hash = hash;
        p.spot.holder = holder.into();
        p
    }

    #[test]
    fn a_seed_picks_one_of_each_kinds_checks_the_sweep_can_trigger() {
        let pot = actor::OBJ_POT_A_01.get();
        let mut planned: Vec<_> = (1..=9).map(|h| open(h, pot)).collect();
        planned.push(Planned {
            trigger: Trigger::Skip("fake".into()),
            ..open(10, pot)
        });
        let mut shut = open(11, pot);
        shut.spot.impossible = true;
        planned.push(shut);
        let at = HOLDERS.iter().position(|k| k.name == "pot").unwrap();
        let seen: BTreeSet<u64> = (0..200)
            .map(|seed| Cast::picked(&planned, seed, &[]).0[at])
            .collect();
        assert_eq!(
            seen,
            (1..=9).collect(),
            "each in turn, never a skipped one or one Link can't get"
        );
        let same = |named: &[String]| Cast::picked(&planned, 7, named).0;
        assert_eq!(same(&[]), same(&[]), "a seed picks the same again");
        let named = Cast::named().0;
        assert_eq!(same(&["pot".into()])[at], named[at]);
        // A kind with nothing to try keeps its own.
        assert_eq!(same(&[])[0], named[0]);
    }

    #[test]
    fn a_check_asked_for_gets_its_kinds_own_item_or_those_named() {
        let pot = Check::DodongosCavern2FBladeRoomPot1;
        let planned = [open(pot.hash(), actor::OBJ_POT_A_01.get())];
        let named = |n: &str| vec![n.to_owned()];
        let cells = |items: &[String]| asked(&named(pot.name()), items, &planned);
        let own = cells(&[]).unwrap();
        assert!(own.len() == 1 && own[0].leads() && own[0].holder == pot.hash());
        let trap = cells(&named(grid::ICE_TRAP)).unwrap();
        assert_eq!(trap[0].name(), "pot × ice-trap");
        let why = |check: &str| asked(&named(check), &[], &planned).unwrap_err().to_string();
        assert_eq!(why("Fake Pot"), "no check Fake Pot");
        assert!(why(Check::GVCow.name()).contains("isn't in play"));
    }

    #[test]
    fn the_picked_checks_take_the_named_ones_cells_and_no_chest_of_its_own() {
        let mut cast = Cast::named();
        cast.0[0] = 1;
        let holders = cast.deal(Run::Holders.cells());
        assert_eq!(holders[0].holder, 1);
        assert!(!holders[0].is_named() && holders[1].is_named());
        let items = cast.deal(Run::Items.cells());
        assert_eq!(items[1], Run::Items.cells()[1]);
    }
}
