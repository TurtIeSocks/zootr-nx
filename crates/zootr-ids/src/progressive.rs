//! Upgrade lines. A chest holding any level of a line gives the next level
//! Link doesn't have, decided in the game by the hook (see `patch/mod.rs`).
//! A gift asks the pouch in its own flow instead (`gifts/levels.rs`).
//!
//! Some levels stay out: the first wallet is never an item. The smallest
//! stick and nut bags come with the first stick or nut unless their
//! setting shuffles them, so a seed's own [`Lines`] drops them then. The
//! quiver and bullet bag lines start at the bow and slingshot, since the
//! Small levels have no get text and a chest giving one hangs the game.
//! The magic line starts at our Magic Meter, which seeds where magic
//! doesn't come with the first magic item have, and every seed with
//! progressive items, so a progressive seed never gives the double before
//! the meter.
//!
//! Each bag chain the grid's cells, the save editor and the pouch read is
//! here too, beside the line it is.
use crate::known::ours::name as ours;
use crate::known::{ItemName, item};
use crate::settings::{Bombchus, NewGame, Setting, Sizes, StandInRupee, UnusableAmmo};

/// Each line lowest level first: the actor a chest drops, then the pouch
/// name Link owns it as, under the name every surface calls the line by.
/// Every level any seed has: [`Lines`] says which one seed has. The labels
/// are the Archipelago names the world released (`ap/names.rs`).
pub const NAMED: [Line; 13] = [
    Line {
        label: "Progressive Hookshot",
        levels: &[same(item::HOOKSHOT), same(item::LONGSHOT)],
    },
    Line {
        label: "Progressive Strength Upgrade",
        levels: &[
            same(ours::POWER_BRACELET),
            (item::GAUNTLET_GORON, item::ARMOR_CHILD_GAUNTLET_GORON),
            (item::GAUNTLET_SILVER, item::ARMOR_ADULT_GAUNTLET_SILVER),
            (item::GAUNTLET_GOLD, item::ARMOR_ADULT_GAUNTLET_GOLD),
        ],
    },
    Line {
        label: "Progressive Ocarina",
        levels: &[same(item::OCARINA_FAIRY), same(item::OCARINA_TIME)],
    },
    Line {
        label: "Progressive Scale",
        levels: &[
            same(ours::BRONZE_SCALE),
            same(item::SCALE_SILVER),
            same(item::SCALE_GOLD),
        ],
    },
    Line {
        label: "Progressive Wallet",
        levels: &[
            same(ours::KOKIRI_WALLET),
            same(item::WALLET_MEDIUM),
            same(item::WALLET_LARGE),
        ],
    },
    Line {
        label: "Progressive Bomb Bag",
        levels: &[
            same(item::BOMB_BAG_SMALL),
            same(item::BOMB_BAG_MEDIUM),
            same(item::BOMB_BAG_LARGE),
        ],
    },
    Line {
        label: "Progressive Bow",
        levels: &[
            (item::RANGE_BOW, item::WEAPON_RANGE_BOW),
            same(item::QUIVER_MEDIUM),
            same(item::QUIVER_LARGE),
        ],
    },
    Line {
        label: "Progressive Slingshot",
        levels: &[
            (item::RANGE_SLING_SHOT, item::WEAPON_RANGE_SLING_SHOT),
            same(item::BULLET_BAG_MEDIUM),
            same(item::BULLET_BAG_LARGE),
        ],
    },
    Line {
        label: "Progressive Deku Stick Bag",
        levels: &[
            same(item::STICK_BAG_SMALL),
            same(item::STICK_BAG_MEDIUM),
            same(item::STICK_BAG_LARGE),
        ],
    },
    Line {
        label: "Progressive Deku Nut Bag",
        levels: &[
            same(item::NUT_BAG_SMALL),
            same(item::NUT_BAG_MEDIUM),
            same(item::NUT_BAG_LARGE),
        ],
    },
    Line {
        label: "Progressive Bombchu Bag",
        levels: &[
            same(ours::BOMBCHU_BAG_SMALL),
            same(ours::BOMBCHU_BAG_MEDIUM),
            same(ours::BOMBCHU_BAG_LARGE),
        ],
    },
    Line {
        label: "Progressive Magic Meter",
        levels: &[same(ours::MAGIC_METER), same(item::FAIRY_BLESS_MP_DOUBLE)],
    },
    Line {
        label: "Progressive Feather",
        levels: &[same(ours::KOKIRIS_FEATHER), same(ours::ROCS_FEATHER)],
    },
];

/// Each line's levels, as [`NAMED`] lists them.
pub const LINES: [&[Level]; 13] = {
    let mut out: [&[Level]; 13] = [&[]; 13];
    let mut i = 0;
    while i < out.len() {
        out[i] = NAMED[i].levels;
        i += 1;
    }
    out
};

/// Each bag of an upgrade, smallest first: what the grid's cell, the save
/// and the pouch read. Each is its line's levels' drops, which the test
/// below checks so the two can't drift.
pub const STICK_BAGS: [&ItemName; 3] = [
    item::STICK_BAG_SMALL,
    item::STICK_BAG_MEDIUM,
    item::STICK_BAG_LARGE,
];
pub const NUT_BAGS: [&ItemName; 3] = [
    item::NUT_BAG_SMALL,
    item::NUT_BAG_MEDIUM,
    item::NUT_BAG_LARGE,
];
pub const BOMB_BAGS: [&ItemName; 3] = [
    item::BOMB_BAG_SMALL,
    item::BOMB_BAG_MEDIUM,
    item::BOMB_BAG_LARGE,
];

/// Each Bombchu Bag, smallest first. The hook's refill reads a bag's size
/// from the end of its name, as it does the game's bags.
pub const BOMBCHU_BAGS: [&ItemName; 3] = [
    ours::BOMBCHU_BAG_SMALL,
    ours::BOMBCHU_BAG_MEDIUM,
    ours::BOMBCHU_BAG_LARGE,
];

/// An upgrade line: what every surface calls it, and its levels.
#[derive(Debug, PartialEq)]
pub struct Line {
    /// `Progressive Hookshot`.
    pub label: &'static str,
    pub levels: &'static [Level],
}

const ID: &str = "Rando_Progressive_";
const WORD: &str = "progressive-";

impl Line {
    /// The label without its `Progressive `: `Bombchu Bag`.
    pub fn name(&self) -> &'static str {
        &self.label["Progressive ".len()..]
    }

    /// The id that stands for the line where an item id goes:
    /// `Rando_Progressive_BombchuBag`. It isn't an actor: a line is dealt
    /// as its first level.
    pub fn id(&self) -> String {
        format!("{ID}{}", self.name().replace(' ', ""))
    }

    /// The word that stands for it where `--start` takes words:
    /// `progressive-bombchu-bag`.
    pub fn word(&self) -> String {
        format!("{WORD}{}", self.name().to_lowercase().replace(' ', "-"))
    }

    /// Its highest level's drop, which every seed's line keeps.
    pub fn top(&self) -> &'static ItemName {
        self.levels[self.levels.len() - 1].0
    }
}

/// The line `actor` is any level of, its drop or its pouch name.
pub fn named<A: ?Sized>(actor: &A) -> Option<&'static Line>
where
    ItemName: PartialEq<A>,
{
    let holds = |l: &&Line| l.levels.iter().any(|&(d, p)| *d == *actor || *p == *actor);
    NAMED.iter().find(holds)
}

/// Every line's [`Line::id`], for the lists that offer item ids.
pub fn ids() -> impl Iterator<Item = String> {
    NAMED.iter().map(Line::id)
}

/// `items` with each line's id as a level of the line: its first the
/// first time, the next each time it repeats, its top past the end.
pub fn leveled(items: &[String]) -> Vec<String> {
    let mut seen: Vec<&Line> = vec![];
    let level = |item: &String, seen: &mut Vec<&'static Line>| {
        let Some(line) = by_id(item) else {
            return item.clone();
        };
        let at = seen.iter().filter(|&&l| l == line).count();
        seen.push(line);
        line.levels[at.min(line.levels.len() - 1)]
            .0
            .get()
            .to_owned()
    };
    items.iter().map(|i| level(i, &mut seen)).collect()
}

/// The line [`Line::id`] names.
pub fn by_id(id: &str) -> Option<&'static Line> {
    id.starts_with(ID)
        .then(|| NAMED.iter().find(|l| l.id() == id))
        .flatten()
}

/// The line [`Line::word`] names.
pub fn by_word(word: &str) -> Option<&'static Line> {
    (word.starts_with(WORD))
        .then(|| NAMED.iter().find(|l| l.word() == word))
        .flatten()
}

/// One level of a line: the actor a chest drops, then its pouch name.
pub type Level = (&'static ItemName, &'static ItemName);

/// The levels a seed's lines hold: [`LINES`] less the small nut or stick
/// bag the first nut or stick brings, less the Kokiri Wallet a new game
/// holds, less the Power Bracelet where Link lifts from the start, less
/// the Bronze Scale where he swims from the start, less the feathers where
/// he jumps from the start, less the Bombchu Bags in a seed without them,
/// and less the Magic Meter where magic comes with the first
/// magic item and progressive items are off. With `progressive` on, a
/// holder of any level gives the next one Link doesn't have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    pub nut_bag: bool,
    pub stick_bag: bool,
    pub kokiri_wallet: bool,
    pub power_bracelet: bool,
    pub bronze_scale: bool,
    pub feather: bool,
    /// What caps Bombchus: Bombchu Bags make a line of their own, and
    /// whatever caps them holds Bombchus back (`ammo::caps_bombchus`).
    pub bombchus: Bombchus,
    pub magic_meter: bool,
    /// Magic comes with a Magic Meter or Doubled Magic alone, not the
    /// first magic item ([`crate::ammo::givers`]).
    pub magic_apart: bool,
    pub progressive: bool,
    /// Ammo Link can't fire yet gives the supply he's lowest on, not
    /// always [`Self::rupee`] ([`crate::low`]): any randomized seed's,
    /// unless its player asks for rupees.
    pub stand_ins: bool,
    /// What it gives when no supply does ([`crate::ammo::without`]).
    pub rupee: StandInRupee,
    /// Which packs the pool's ammo comes in ([`crate::packs::given`]).
    pub packs: Sizes,
}

impl Default for Lines {
    /// The game's own: no bag shuffled, and magic with the first magic
    /// item, so no Magic Meter.
    fn default() -> Self {
        Self::of(&NewGame::default())
    }
}

impl Lines {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            nut_bag: new_game.on.has(Setting::ShuffleNutBag),
            stick_bag: new_game.on.has(Setting::ShuffleStickBag),
            kokiri_wallet: new_game.on.has(Setting::ShuffleKokiriWallet),
            power_bracelet: new_game.on.has(Setting::ShuffleLift),
            bronze_scale: new_game.on.has(Setting::ShuffleSwim),
            feather: new_game.on.has(Setting::ShuffleJump),
            bombchus: new_game.bombchus,
            magic_meter: new_game.on.has(Setting::ShuffleMagicMeter)
                || new_game.on.has(Setting::ProgressiveItems),
            magic_apart: new_game.on.has(Setting::ShuffleMagicMeter),
            progressive: new_game.on.has(Setting::ProgressiveItems),
            stand_ins: new_game.randomized && new_game.unusable_ammo == UnusableAmmo::AsNeeded,
            rupee: new_game.stand_in_rupee,
            packs: new_game.packs.sizes,
        }
    }

    /// Every bag shuffled, and progressive items as `progressive` says:
    /// whatever any seed might ask.
    pub fn widest(progressive: bool) -> Self {
        Self {
            nut_bag: true,
            stick_bag: true,
            kokiri_wallet: true,
            power_bracelet: true,
            bronze_scale: true,
            feather: true,
            bombchus: Bombchus::Bag,
            magic_meter: true,
            // More items turn magic on with the first magic item.
            magic_apart: false,
            progressive,
            stand_ins: true,
            // The longest name, for what has to fit.
            rupee: StandInRupee::Purple,
            packs: Sizes::Plentiful,
        }
    }

    /// The game's lines climbed by progressive items, for tests.
    #[cfg(any(test, feature = "fixture"))]
    pub fn climbing() -> Self {
        Self {
            progressive: true,
            ..Self::default()
        }
    }

    /// Every line as this seed has it, lowest level first.
    pub fn all(self) -> impl Iterator<Item = &'static [Level]> {
        LINES.into_iter().filter_map(move |l| self.trim(l))
    }

    /// Whether a new game holds `actor`: the Kokiri Wallet, the Power
    /// Bracelet (lifting), the Bronze Scale (swimming) or Kokiri's Feather
    /// (jumping), unshuffled.
    pub fn held_from_start(self, actor: &ItemName) -> bool {
        (actor == ours::KOKIRI_WALLET && !self.kokiri_wallet)
            || (actor == ours::POWER_BRACELET && !self.power_bracelet)
            || (actor == ours::BRONZE_SCALE && !self.bronze_scale)
            || (actor == ours::KOKIRIS_FEATHER && !self.feather)
    }

    /// `line` as this seed has it, or none.
    fn trim(self, line: &'static [Level]) -> Option<&'static [Level]> {
        let first = line[0].0;
        let unshuffled = self.held_from_start(first)
            || (first == item::NUT_BAG_SMALL && !self.nut_bag)
            || (first == item::STICK_BAG_SMALL && !self.stick_bag)
            || (first == ours::MAGIC_METER && !self.magic_meter);
        // Roc's Feather does nothing in a seed that doesn't shuffle jumping.
        let gone = (first == ours::BOMBCHU_BAG_SMALL && self.bombchus != Bombchus::Bag)
            || (first == ours::KOKIRIS_FEATHER && !self.feather);
        (!gone).then_some(&line[usize::from(unshuffled)..])
    }

    /// `actor`'s line as this seed has it, each level's drop then its pouch
    /// name, lowest first.
    pub fn line(self, actor: &ItemName) -> Option<&'static [Level]> {
        self.all()
            .find(|l| l.iter().any(|&(drop, _)| drop == actor))
    }

    /// The first level of `actor`'s line, or `actor` outside every line.
    pub fn first(self, actor: &ItemName) -> &ItemName {
        self.line(actor).map_or(actor, |l| l[0].0)
    }

    /// Whether `actor` is a level of some line.
    pub fn in_line(self, actor: &ItemName) -> bool {
        self.line(actor).is_some()
    }

    /// `actor`'s line as [`line`](Self::line) gives it, if progressive
    /// items climb it. A line left with one level (Double Magic without the Magic
    /// Meter) isn't climbed: its holder always gives that level.
    pub fn climbs(self, actor: &ItemName) -> Option<&'static [Level]> {
        let line = self.progressive.then(|| self.line(actor)).flatten()?;
        (line.len() > 1).then_some(line)
    }

    /// The label `actor` is named by when progressive items climb its line
    /// (`Progressive Strength Upgrade`): its holder gives whichever level
    /// Link lacks, so the level's own name may be one he already owns.
    pub fn label(self, actor: &ItemName) -> Option<&'static str> {
        self.climbs(actor)?;
        named(actor).map(|l| l.label)
    }

    /// Whether this seed has `actor`: a level its lines keep, or an item
    /// outside every line.
    pub fn has(self, actor: &ItemName) -> bool {
        self.in_line(actor) || line(actor).is_none()
    }
}

const fn same(actor: &ItemName) -> (&ItemName, &ItemName) {
    (actor, actor)
}

/// The line `actor` is a level's drop of, each level's drop then its pouch
/// name, lowest first. [`named`] takes a pouch name too.
pub fn line(actor: &ItemName) -> Option<&'static [Level]> {
    LINES
        .into_iter()
        .find(|l| l.iter().any(|&(drop, _)| drop == actor))
}

/// Every name of `actor`'s line, each level's drop then its pouch name,
/// lowest first: none outside every line.
pub fn levels(item: &ItemName) -> Vec<ItemName> {
    let levels = line(item).into_iter().flatten();
    levels.flat_map(|&(drop, pouch)| [*drop, *pouch]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Words;

    /// The chains the grid, the save and the pouch read are the levels of the
    /// line each bag belongs to, in order.
    #[test]
    fn each_bag_chain_is_its_line() {
        let drops = |bags: &[&ItemName; 3]| {
            named(bags[0])
                .unwrap()
                .levels
                .iter()
                .map(|&(drop, _)| drop)
                .collect::<Vec<_>>()
        };
        for bags in [&STICK_BAGS, &NUT_BAGS, &BOMB_BAGS, &BOMBCHU_BAGS] {
            assert_eq!(bags.to_vec(), drops(bags), "{}", bags[0]);
        }
    }

    #[test]
    fn a_climbed_level_is_named_by_its_line() {
        needs_names!();
        let strength = Some("Progressive Strength Upgrade");
        let bracelet = ours::POWER_BRACELET;
        let lines = Lines {
            power_bracelet: true,
            ..Lines::climbing()
        };
        assert_eq!(lines.label(bracelet), strength);
        assert_eq!(lines.label(item::GAUNTLET_SILVER), strength);
        // Without progressive items each level is its own item.
        let apart = Lines {
            progressive: false,
            ..lines
        };
        assert_eq!(apart.label(bracelet), None);
        assert_eq!(lines.label(item::HAMMER), None, "no line");
    }

    #[test]
    fn a_line_left_with_one_level_is_not_climbed() {
        needs_names!();
        let double = item::FAIRY_BLESS_MP_DOUBLE;
        // With magic from the first magic item, the Magic Meter is no level,
        // so Double Magic stands alone and always gives itself.
        let unshuffled = Lines {
            magic_meter: false,
            ..Lines::climbing()
        };
        assert_eq!(unshuffled.climbs(double), None);
        let shuffled = Lines {
            magic_meter: true,
            ..Lines::climbing()
        };
        assert_eq!(shuffled.climbs(double).map(<[_]>::len), Some(2));
    }

    #[test]
    fn progressive_items_keep_the_magic_line_full_even_with_magic_from_the_first_item() {
        needs_names!();
        let double = item::FAIRY_BLESS_MP_DOUBLE;
        let game = NewGame {
            on: Words::of([Setting::ProgressiveItems]),
            ..Default::default()
        };
        // The meter stays in the line, so the hook gives it before the
        // double at any holder.
        assert!(Lines::of(&game).magic_meter);
        assert_eq!(Lines::of(&game).climbs(double).map(<[_]>::len), Some(2));
        // Without progressive items the line stays a lone Doubled Magic.
        let off = NewGame::default();
        assert!(!Lines::of(&off).magic_meter);
        assert_eq!(Lines::of(&off).climbs(double), None);
    }

    #[test]
    fn every_strength_level_names_the_strength_upgrade_line() {
        needs_names!();
        for strength in [
            ours::POWER_BRACELET,
            item::GAUNTLET_GORON,
            item::ARMOR_ADULT_GAUNTLET_SILVER,
            item::GAUNTLET_GOLD,
        ] {
            let line = named(strength.get()).unwrap();
            assert_eq!(line.label, "Progressive Strength Upgrade");
        }
        assert_eq!(
            named(item::HOOKSHOT.get()).unwrap().label,
            "Progressive Hookshot"
        );
        assert_eq!(named("Item_FakeSword"), None);
    }

    #[test]
    fn every_line_is_found_by_its_id_and_its_word() {
        let chu = &NAMED[10];
        assert_eq!(chu.id(), "Rando_Progressive_BombchuBag");
        assert_eq!(chu.word(), "progressive-bombchu-bag");
        for line in &NAMED {
            assert!(line.label.starts_with("Progressive "), "{}", line.label);
            assert_eq!(by_id(&line.id()), Some(line));
            assert_eq!(by_word(&line.word()), Some(line));
        }
        assert_eq!(by_id("Rando_Progressive_FakeThing"), None);
        assert_eq!(by_word("bombchu-bag"), None);
    }

    #[test]
    fn a_repeated_line_id_hands_its_next_level() {
        needs_names!();
        let hook = named(item::HOOKSHOT.get()).unwrap().id();
        let items = [hook.clone(), "Item_FakeSword".into(), hook.clone(), hook];
        let got = leveled(&items);
        let (shot, long) = (item::HOOKSHOT.get(), item::LONGSHOT.get());
        assert_eq!(got, [shot, "Item_FakeSword", long, long]);
    }

    #[test]
    fn the_scale_line_starts_at_the_bronze_scale_only_with_swimming_shuffled() {
        needs_names!();
        let (bronze, silver) = (crate::known::ours::name::BRONZE_SCALE, item::SCALE_SILVER);
        let off = Lines::default();
        assert_eq!(off.first(silver), silver);
        assert!(off.held_from_start(bronze));
        let on = Lines::of(&NewGame {
            on: Words::of([Setting::ShuffleSwim]),
            ..Default::default()
        });
        assert_eq!(on.first(silver), bronze);
        assert!(!on.held_from_start(bronze));
        assert_eq!(on.line(silver).map(<[_]>::len), Some(3));
    }

    #[test]
    fn the_feather_line_is_there_only_with_jumping_shuffled() {
        needs_names!();
        let (kokiris, rocs) = (ours::KOKIRIS_FEATHER, ours::ROCS_FEATHER);
        let off = Lines::default();
        assert!(off.held_from_start(kokiris));
        assert!(!off.has(rocs));
        let on = Lines::of(&NewGame {
            on: Words::of([Setting::ShuffleJump, Setting::ProgressiveItems]),
            ..Default::default()
        });
        assert!(!on.held_from_start(kokiris));
        assert_eq!(on.first(rocs), kokiris);
        assert_eq!(on.label(rocs), Some("Progressive Feather"));
    }

    #[test]
    fn every_level_starts_its_line() {
        needs_names!();
        let all = Lines::widest(true);
        for line in LINES {
            for &(drop, _) in line {
                assert_eq!(all.first(drop), line[0].0);
                assert!(all.in_line(drop));
            }
        }
        let other = ItemName::of("Item_A");
        assert_eq!(all.first(&other), &other);
        assert!(!all.in_line(&other));
    }

    #[test]
    fn every_drop_is_an_item_the_dump_has() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let levels = LINES.iter().flat_map(|l| l.iter());
        for &(drop, _) in levels.filter(|(d, _)| !crate::known::is_ours(d)) {
            assert!(romfs.read(&ounce_romfs::pack_file(drop)).is_ok(), "{drop}");
        }
    }
}
