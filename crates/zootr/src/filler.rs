//! The checks whose item is our choice, since the game puts nothing there, or
//! nothing the pool can hold: what each source brings ([`Fillers`]), and the
//! rupees traded for ammo.
//!
//! The pool deals with each source's usual item. Its slots turn into the
//! row's pick last ([`Fillers::settle`]), once keys and added items have taken
//! theirs, so no pick can leave those without room.

use std::collections::HashMap;

use clap::ValueEnum;

use crate::checks::ItemCheck;
use crate::known::{Name, actor};
use crate::rng::Rng;
use crate::settings::StandInRupee;
use crate::{keys, packs, starting};

/// Salt for the ammo's roll, so it doesn't follow the deal's.
const SALT: u64 = 0x6669_6c6c_6572_7321;

/// What kind of check holds the filler, in the settings' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Filler {
    /// A fish in the pond.
    Fish,
    Signs,
    /// A bush, or a tree with no item of its own.
    Plants,
    /// A boulder or a silver rock.
    Rocks,
    /// A pot, crate, small rock, shrub or beehive with no set drop.
    Drops,
    /// The Beggar's and the pond owner's thanks, and each of the frogs' songs.
    Thanks,
    /// A shop's bottle refill, and a scrub that sells forever.
    Refills,
    /// A key's or a silver rupee's own check, once the seed deals those.
    Keys,
    /// The check of an item Link starts with, or of a bottle past his last.
    Started,
}

/// How many sources there are.
pub const SOURCES: usize = 9;

/// What a source's checks bring to the pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Pick {
    #[default]
    Green,
    Blue,
    Red,
    Purple,
    Gold,
    RecoveryHeart,
    /// A pack of any ammo.
    Ammo,
}

impl Pick {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::RecoveryHeart => "Recovery Heart",
            Self::Ammo => "Ammo",
            Self::Green => "Green Rupee",
            Self::Blue => "Blue Rupee",
            Self::Red => "Red Rupee",
            Self::Purple => "Purple Rupee",
            Self::Gold => "Gold Rupee",
        }
    }

    /// The item, or `None` for ammo, which is rolled for each check.
    fn item(self) -> Option<&'static Name> {
        let rupee = match self {
            Self::Green => StandInRupee::Green,
            Self::Blue => StandInRupee::Blue,
            Self::Red => StandInRupee::Red,
            Self::Purple => StandInRupee::Purple,
            Self::Gold => StandInRupee::Gold,
            Self::RecoveryHeart => return Some(actor::OBJ_HEART),
            Self::Ammo => return None,
        };
        Some(rupee.actor())
    }
}

/// What every source brings when nothing picks another, by [`Filler`].
pub(crate) const USUAL: [Pick; SOURCES] = [
    Pick::Blue,
    Pick::Green,
    Pick::Green,
    Pick::Green,
    Pick::RecoveryHeart,
    Pick::Purple,
    Pick::Red,
    Pick::Red,
    Pick::Blue,
];

/// The rupees a trade takes, cheapest first: a chest's and a loose one of
/// each color. A Purple or Gold Rupee is never worth a pack.
const TRADED: [[&Name; 2]; 3] = [
    [actor::T_BOX_RUPEE_GREEN, actor::OBJ_RUPEE_GREEN],
    [actor::T_BOX_RUPEE_BLUE, actor::OBJ_RUPEE_BLUE],
    [actor::T_BOX_RUPEE_RED, actor::OBJ_RUPEE_RED],
];

/// What a seed's filler is.
#[derive(Clone, Debug, PartialEq)]
pub struct Fillers {
    /// By [`Filler`].
    pub picks: [Pick; SOURCES],
    /// The share of the pool's Green, Blue and Red Rupees that become ammo,
    /// in percent.
    pub traded: usize,
}

impl Default for Fillers {
    fn default() -> Self {
        Self {
            picks: USUAL,
            traded: 0,
        }
    }
}

impl Fillers {
    /// Turn each slot of `items` its source filled into the source's pick,
    /// then trade the cheapest rupees for ammo.
    pub(crate) fn settle(&self, items: &mut [&str], sources: &[Option<Filler>], seed: u64) {
        let mut rng = Rng::new(seed ^ SALT);
        let mut ammo = || {
            packs::AMMO[rng.below(packs::KINDS as u64) as usize]
                .pack
                .get()
        };
        for (item, source) in items.iter_mut().zip(sources) {
            let Some(at) = source.map(|s| s as usize) else {
                continue;
            };
            if self.picks[at] != USUAL[at] {
                *item = self.picks[at].item().map_or_else(&mut ammo, |n| n.get());
            }
        }
        let mut rupees = Vec::new();
        for color in &TRADED {
            let is = |at: &usize| color.iter().any(|r| **r == *items[*at]);
            rupees.extend((0..items.len()).filter(is));
        }
        for &at in &rupees[..(rupees.len() * self.traded + 50) / 100] {
            items[at] = ammo();
        }
    }
}

/// What filled `check`'s slot, now holding `item`.
fn source(check: &ItemCheck, item: &str) -> Option<Filler> {
    match check.filler {
        Some(filler) if check.item == item => Some(filler),
        _ if check.item == item => None,
        _ if *keys::INSTEAD == *item => Some(Filler::Keys),
        _ if *starting::FILLER == *item => Some(Filler::Started),
        _ => None,
    }
}

/// What filled each of `items`, one per check of `from`, before the keys
/// went in: `dealt` is the same slots after. A key takes any Red Rupee, but
/// it's a key chest's the pool is short of then, not a chest's own.
pub(crate) fn sources(
    checks: &[ItemCheck],
    from: &[u64],
    items: &[&str],
    dealt: &[&str],
) -> Vec<Option<Filler>> {
    let by_hash: HashMap<u64, &ItemCheck> = checks.iter().map(|c| (c.hash, c)).collect();
    let mut out: Vec<_> = (from.iter().zip(items))
        .map(|(hash, item)| source(by_hash.get(hash)?, item))
        .collect();
    let taken = |at: usize| items[at] != dealt[at];
    for at in (0..items.len()).filter(|&at| taken(at)) {
        let filler = out[at].take();
        if filler == Some(Filler::Keys) {
            continue;
        }
        let spare = (0..out.len()).find(|&i| out[i] == Some(Filler::Keys) && !taken(i));
        if let Some(spare) = spare {
            out[spare] = filler;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::checks;
    use crate::narrowing::tests::chest;
    use crate::settings::{NewGame, Settings};
    use crate::shuffle::{Fixed, deal};

    /// Everything the pool's filler comes from, shuffled, and `more`.
    fn everything(more: &[(&str, serde_json::Value)]) -> NewGame {
        let on = [
            "chests",
            "freestanding",
            "loose-items",
            "fairies",
            "trees",
            "signs",
            "rocks",
            "hives",
            "fishsanity",
            "butterfly-fairies",
            "shopsanity",
            "merchants",
            "cows",
            "npc-gifts",
            "songs",
            "bushes",
            "boss-hearts",
            "crates",
            "beggar",
            "grass",
            "pots",
            "gold-skulltulas",
            "running-race",
            "fishermans-hat",
        ];
        let mut settings: Settings = on.map(|id| (id.to_owned(), true.into())).into();
        settings.insert("frogs".into(), "all".into());
        settings.insert("scrubs".into(), "all".into());
        settings.extend(more.iter().map(|(id, v)| ((*id).to_owned(), v.clone())));
        NewGame::from_settings(&settings, &[]).unwrap()
    }

    fn count(items: &[&str], of: &[&Name]) -> usize {
        let is = |i: &&&str| of.iter().any(|n| **n == ***i);
        items.iter().filter(is).count()
    }

    /// How many checks each source fills with everything shuffled.
    #[test]
    fn every_source_fills_its_checks() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut fillers = HashMap::new();
        let mut counts: BTreeMap<_, usize> = BTreeMap::new();
        for c in checks::dealt(&romfs, &everything(&[])).unwrap() {
            // A check in two maps is one source's in both.
            match fillers.insert(c.hash, c.filler) {
                Some(other) => assert_eq!(other, c.filler, "{}", c.hash),
                None => {
                    if let Some(f) = c.filler {
                        *counts.entry((f, c.item)).or_default() += 1;
                    }
                }
            }
        }
        let want = [
            (Filler::Fish, actor::T_BOX_RUPEE_BLUE, 38),
            (Filler::Signs, actor::OBJ_RUPEE_GREEN, 114),
            (Filler::Plants, actor::OBJ_RUPEE_GREEN, 210),
            (Filler::Rocks, actor::OBJ_RUPEE_GREEN, 104),
            (Filler::Drops, actor::OBJ_HEART, 575),
            (Filler::Thanks, actor::OBJ_RUPEE_PURPLE, 7),
            (Filler::Refills, actor::T_BOX_RUPEE_RED, 20),
        ];
        let want = want.map(|(f, item, n)| ((f, item.get().to_owned()), n));
        assert_eq!(counts, want.into());
    }

    /// A real pool: each row's checks turn gold and nothing else moves, and
    /// a full trade leaves no rupee it may take.
    #[test]
    fn a_pool_deals_what_the_rows_pick() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gold = [actor::T_BOX_RUPEE_GOLD, actor::OBJ_RUPEE_GOLD];
        let rich = [
            gold[0],
            gold[1],
            actor::T_BOX_RUPEE_PURPLE,
            actor::OBJ_RUPEE_PURPLE,
        ];
        let usual = everything(&[]);
        let checks = checks::dealt(&romfs, &usual).unwrap();
        let none = Fixed::new();
        let pool = |g: &NewGame| -> Vec<String> {
            let items = deal(&checks, &none, g).unwrap().items;
            items.into_iter().map(str::to_owned).collect()
        };
        let texts = |p: &[String], of: &[&Name]| {
            count(&p.iter().map(String::as_str).collect::<Vec<_>>(), of)
        };
        let before = pool(&usual);
        for (row, n) in [
            (crate::settings::FILLERS[1], 114),
            (crate::settings::FILLERS[2], 210),
            (crate::settings::FILLERS[3], 104),
            (crate::settings::FILLERS[4], 575),
        ] {
            let after = pool(&everything(&[(row, "gold".into())]));
            assert_eq!(after.len(), before.len());
            let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
            assert_eq!(moved, n, "{row}");
            assert_eq!(texts(&after, &gold), texts(&before, &gold) + n, "{row}");
        }
        let traded = pool(&everything(&[(
            crate::settings::RUPEES_FOR_AMMO,
            100.into(),
        )]));
        let left = |p: &[String]| p.iter().filter(|i| i.contains("Rupee")).count();
        assert_eq!(left(&traded), texts(&traded, &rich));
        assert_eq!(texts(&traded, &rich), texts(&before, &rich));
    }

    #[test]
    fn a_trade_takes_the_cheapest_and_never_purple_or_gold() {
        needs_names!();
        let [green, blue, red] = TRADED.map(|c| c[0].get());
        let rich = [actor::T_BOX_RUPEE_PURPLE, actor::T_BOX_RUPEE_GOLD].map(|n| n.get());
        let pool = [red, rich[0], blue, green, rich[1], green];
        let after = |traded| {
            let mut items = pool;
            let fillers = Fillers {
                traded,
                ..Fillers::default()
            };
            fillers.settle(&mut items, &[None; 6], 7);
            let ammo = |i: &&str| crate::packs::is_ammo(i);
            for (was, is) in pool.iter().zip(&items) {
                assert!(was == is || ammo(is), "{was} became {is}");
            }
            (0..6).filter(|&i| ammo(&items[i])).collect::<Vec<_>>()
        };
        assert!(after(0).is_empty());
        assert_eq!(after(50), [3, 5]);
        assert_eq!(after(75), [2, 3, 5]);
        assert_eq!(after(100), [0, 2, 3, 5]);
    }

    /// A key takes the first Red Rupee, a chest's own here. The pool is then
    /// a key chest's filler short, not the chest's rupee.
    #[test]
    fn a_dealt_key_uses_up_a_key_chests_filler() {
        needs_names!();
        let red = keys::INSTEAD.get();
        let checks = [
            chest(1, red),
            chest(2, keys::SMALL),
            chest(3, keys::SMALL),
            chest(4, "Item_A"),
        ];
        let before = [red, red, red, starting::FILLER.get()];
        let mut dealt = before;
        dealt[0] = "Item_FakeKey";
        let found = sources(&checks, &[1, 2, 3, 4], &before, &dealt);
        assert_eq!(
            found,
            [None, None, Some(Filler::Keys), Some(Filler::Started)]
        );
    }

    #[test]
    fn a_seed_says_what_its_filler_is_only_in_a_randomizer() {
        let read = |random: bool| {
            let settings = Settings::from([
                ("filler-fish".to_owned(), "recovery-heart".into()),
                (crate::settings::RUPEES_FOR_AMMO.to_owned(), 50.into()),
                ("chests".to_owned(), random.into()),
            ]);
            NewGame::from_settings(&settings, &[]).unwrap().fillers
        };
        assert_eq!(read(false), Fillers::default());
        let mut picks = USUAL;
        picks[Filler::Fish as usize] = Pick::RecoveryHeart;
        assert_eq!(read(true), Fillers { picks, traded: 50 });
        assert_eq!(Filler::Started as usize + 1, SOURCES);
    }
}
