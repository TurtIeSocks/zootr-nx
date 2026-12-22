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
use crate::bombchu_bags;
use crate::known::{Name, actor, item};
use crate::magic::meter;
use crate::settings::{Bombchus, NewGame, Sizes, StandInRupee, UnusableAmmo};

/// Each line lowest level first: the actor a chest drops, then the pouch
/// name Link owns it as, under the name every surface calls the line by.
/// Every level any seed has: [`Lines`] says which one seed has. The labels
/// are the Archipelago names the world released (`ap/names.rs`).
pub const NAMED: [Line; 12] = [
    Line {
        label: "Progressive Hookshot",
        levels: &[same(item::HOOKSHOT), same(item::LONGSHOT)],
    },
    Line {
        label: "Progressive Strength Upgrade",
        levels: &[
            same(crate::power_bracelet::BRACELET),
            (item::GAUNTLET_GORON, actor::ARMOR_CHILD_GAUNTLET_GORON),
            (item::GAUNTLET_SILVER, actor::ARMOR_ADULT_GAUNTLET_SILVER),
            (item::GAUNTLET_GOLD, actor::ARMOR_ADULT_GAUNTLET_GOLD),
        ],
    },
    Line {
        label: "Progressive Ocarina",
        levels: &[same(item::OCARINA_FAIRY), same(item::OCARINA_TIME)],
    },
    Line {
        label: "Progressive Scale",
        levels: &[
            same(crate::bronze_scale::SCALE),
            same(item::SCALE_SILVER),
            same(item::SCALE_GOLD),
        ],
    },
    Line {
        label: "Progressive Wallet",
        levels: &[
            same(crate::starter_bags::WALLET),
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
            (item::RANGE_BOW, actor::WEAPON_RANGE_BOW),
            same(item::QUIVER_MEDIUM),
            same(item::QUIVER_LARGE),
        ],
    },
    Line {
        label: "Progressive Slingshot",
        levels: &[
            (item::RANGE_SLING_SHOT, actor::WEAPON_RANGE_SLING_SHOT),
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
            same(bombchu_bags::SMALL),
            same(bombchu_bags::MEDIUM),
            same(bombchu_bags::LARGE),
        ],
    },
    Line {
        label: "Progressive Magic Meter",
        levels: &[same(meter::METER), same(item::FAIRY_BLESS_MP_DOUBLE)],
    },
];

/// Each line's levels, as [`NAMED`] lists them.
pub const LINES: [&[Level]; 12] = {
    let mut out: [&[Level]; 12] = [&[]; 12];
    let mut i = 0;
    while i < out.len() {
        out[i] = NAMED[i].levels;
        i += 1;
    }
    out
};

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
    pub fn top(&self) -> &'static str {
        self.levels[self.levels.len() - 1].0.get()
    }
}

/// The line `actor` is any level of, its drop or its pouch name.
pub fn named<A: ?Sized>(actor: &A) -> Option<&'static Line>
where
    Name: PartialEq<A>,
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
pub type Level = (&'static Name, &'static Name);

/// The game actor a level of our own wears: the model and the pose it shows
/// are that one's, so a holder showing it measures against it. `None` for a
/// level the game ships.
pub fn worn(level: &str) -> Option<&'static Name> {
    (bombchu_bags::copies().into_iter())
        .find(|(bag, _)| *bag == level)
        .map(|(_, bag)| bag)
        .or(match level == meter::NAME {
            true => Some(meter::LIKE),
            false => None,
        })
}

/// The levels a seed's lines hold: [`LINES`] less the small nut or stick
/// bag the first nut or stick brings, less the Kokiri Wallet a new game
/// holds, less the Power Bracelet where Link lifts from the start, less
/// the Bronze Scale where he swims from the start, less the Bombchu Bags
/// in a seed
/// without them, and less the Magic Meter where magic comes with the first
/// magic item and progressive items are off. With `progressive` on, a
/// holder of any level gives the next one Link doesn't have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    pub nut_bag: bool,
    pub stick_bag: bool,
    pub kokiri_wallet: bool,
    pub power_bracelet: bool,
    pub bronze_scale: bool,
    /// What caps Bombchus: Bombchu Bags make a line of their own, and
    /// whatever caps them holds Bombchus back ([`crate::bombchus::fires`]).
    pub bombchus: Bombchus,
    pub magic_meter: bool,
    /// Magic comes with a Magic Meter or Doubled Magic alone, not the
    /// first magic item ([`crate::magic::givers`]).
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
        Self::of(&NewGame {
            shuffle_magic_meter: false,
            ..Default::default()
        })
    }
}

impl Lines {
    pub fn of(new_game: &NewGame) -> Self {
        Self {
            nut_bag: new_game.shuffle_nut_bag,
            stick_bag: new_game.shuffle_stick_bag,
            kokiri_wallet: new_game.shuffle_kokiri_wallet,
            power_bracelet: new_game.shuffle_lift,
            bronze_scale: new_game.shuffle_swim,
            bombchus: new_game.bombchus,
            magic_meter: new_game.shuffle_magic_meter || new_game.progressive,
            magic_apart: new_game.shuffle_magic_meter,
            progressive: new_game.progressive,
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
    #[cfg(test)]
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
    /// Bracelet (lifting) or the Bronze Scale (swimming), unshuffled.
    pub fn held_from_start(self, actor: &str) -> bool {
        (actor == crate::starter_bags::WALLET.get() && !self.kokiri_wallet)
            || (actor == crate::power_bracelet::BRACELET.get() && !self.power_bracelet)
            || (actor == crate::bronze_scale::SCALE.get() && !self.bronze_scale)
    }

    /// `line` as this seed has it, or none.
    fn trim(self, line: &'static [Level]) -> Option<&'static [Level]> {
        let first = line[0].0;
        let unshuffled = (first == item::NUT_BAG_SMALL && !self.nut_bag)
            || (first == item::STICK_BAG_SMALL && !self.stick_bag)
            || (first == crate::starter_bags::WALLET && !self.kokiri_wallet)
            || (first == crate::power_bracelet::BRACELET && !self.power_bracelet)
            || (first == crate::bronze_scale::SCALE && !self.bronze_scale)
            || (first == meter::METER && !self.magic_meter);
        let gone = first == bombchu_bags::SMALL && self.bombchus != Bombchus::Bag;
        (!gone).then_some(&line[usize::from(unshuffled)..])
    }

    /// `actor`'s line as this seed has it, each level's drop then its pouch
    /// name, lowest first.
    pub fn line(self, actor: &str) -> Option<&'static [Level]> {
        self.all()
            .find(|l| l.iter().any(|&(drop, _)| drop == actor))
    }

    /// The first level of `actor`'s line, or `actor` outside every line.
    pub fn first(self, actor: &str) -> &str {
        self.line(actor).map_or(actor, |l| l[0].0.get())
    }

    /// Whether `actor` is a level of some line.
    pub fn in_line(self, actor: &str) -> bool {
        self.line(actor).is_some()
    }

    /// `actor`'s line as [`line`](Self::line) gives it, if progressive
    /// items climb it. A line left with one level (Double Magic without the Magic
    /// Meter) isn't climbed: its holder always gives that level.
    pub fn climbs(self, actor: &str) -> Option<&'static [Level]> {
        let line = self.progressive.then(|| self.line(actor)).flatten()?;
        (line.len() > 1).then_some(line)
    }

    /// The label `actor` is named by when progressive items climb its line
    /// (`Progressive Strength Upgrade`): its holder gives whichever level
    /// Link lacks, so the level's own name may be one he already owns.
    pub fn label(self, actor: &str) -> Option<&'static str> {
        self.climbs(actor)?;
        named(actor).map(|l| l.label)
    }

    /// Whether this seed has `actor`: a level its lines keep, or an item
    /// outside every line.
    pub fn has(self, actor: &str) -> bool {
        self.in_line(actor) || line(actor).is_none()
    }
}

const fn same(actor: &Name) -> (&Name, &Name) {
    (actor, actor)
}

/// `actor`'s line, each level's drop then its pouch name, lowest first.
pub fn line(actor: &str) -> Option<&'static [(&'static Name, &'static Name)]> {
    LINES
        .into_iter()
        .find(|l| l.iter().any(|&(drop, _)| drop == actor))
}

/// The first level of `actor`'s line, or `actor` outside every line.
#[cfg(test)]
pub fn first(actor: &str) -> &str {
    line(actor).map_or(actor, |l| l[0].0.get())
}

/// Every name of `actor`'s line, each level's drop then its pouch name,
/// lowest first: none outside every line.
pub fn levels(actor: &str) -> Vec<&'static str> {
    let levels = line(actor).into_iter().flatten();
    levels
        .flat_map(|&(drop, pouch)| [drop.get(), pouch.get()])
        .collect()
}

/// Whether `actor` is a level of some line.
#[cfg(test)]
pub fn in_line(actor: &str) -> bool {
    line(actor).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_of_our_own_wears_the_actor_it_copies() {
        needs_names!();
        assert_eq!(worn(bombchu_bags::LARGE.get()), Some(item::BOMB_BAG_LARGE));
        assert_eq!(worn(meter::NAME), Some(meter::LIKE));
        // A level the game ships.
        assert_eq!(worn(item::OCARINA_TIME.get()), None);
    }

    #[test]
    fn a_climbed_level_is_named_by_its_line() {
        needs_names!();
        let strength = Some("Progressive Strength Upgrade");
        let bracelet = crate::power_bracelet::NAME;
        let lines = Lines {
            power_bracelet: true,
            ..Lines::climbing()
        };
        assert_eq!(lines.label(bracelet), strength);
        assert_eq!(lines.label(item::GAUNTLET_SILVER.get()), strength);
        // Without progressive items each level is its own item.
        let apart = Lines {
            progressive: false,
            ..lines
        };
        assert_eq!(apart.label(bracelet), None);
        assert_eq!(lines.label(item::HAMMER.get()), None, "no line");
    }

    #[test]
    fn a_line_left_with_one_level_is_not_climbed() {
        needs_names!();
        let double = item::FAIRY_BLESS_MP_DOUBLE.get();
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
        let double = item::FAIRY_BLESS_MP_DOUBLE.get();
        let game = NewGame {
            shuffle_magic_meter: false,
            progressive: true,
            ..Default::default()
        };
        // The meter stays in the line, so the hook gives it before the
        // double at any holder.
        assert!(Lines::of(&game).magic_meter);
        assert_eq!(Lines::of(&game).climbs(double).map(<[_]>::len), Some(2));
        // Without progressive items the line stays a lone Doubled Magic.
        let off = NewGame {
            progressive: false,
            ..game
        };
        assert!(!Lines::of(&off).magic_meter);
        assert_eq!(Lines::of(&off).climbs(double), None);
    }

    #[test]
    fn every_strength_level_names_the_strength_upgrade_line() {
        needs_names!();
        for strength in [
            crate::power_bracelet::BRACELET,
            item::GAUNTLET_GORON,
            actor::ARMOR_ADULT_GAUNTLET_SILVER,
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
        let (bronze, silver) = (crate::bronze_scale::NAME, item::SCALE_SILVER.get());
        let off = Lines::default();
        assert_eq!(off.first(silver), silver);
        assert!(off.held_from_start(bronze));
        let on = Lines::of(&NewGame {
            shuffle_swim: true,
            shuffle_magic_meter: false,
            ..Default::default()
        });
        assert_eq!(on.first(silver), bronze);
        assert!(!on.held_from_start(bronze));
        assert_eq!(on.line(silver).map(<[_]>::len), Some(3));
    }

    #[test]
    fn every_level_starts_its_line() {
        needs_names!();
        for line in LINES {
            for &(drop, _) in line {
                assert_eq!(first(drop), line[0].0);
                assert!(in_line(drop));
            }
        }
        assert_eq!(first("Item_A"), "Item_A");
        assert!(!in_line("Item_A"));
    }

    #[test]
    fn every_level_has_get_text() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sarc = roead::sarc::Sarc::new(romfs.read(crate::names::TEXT).unwrap()).unwrap();
        let ids: Vec<String> = sarc
            .files()
            .filter(|f| f.name().is_some_and(|n| n.ends_with(".msbt")))
            .flat_map(|f| ounce_formats::messages(f.data()).unwrap().into_keys())
            .collect();
        let levels = LINES.iter().flat_map(|l| l.iter());
        for &(drop, pouch) in levels.filter(|(d, _)| !crate::starter_bags::GET_TEXTS.contains(d)) {
            let has = |name: &str| ids.contains(&format!("{name}_GetMessage"));
            assert!(has(drop) || has(pouch), "{drop}");
        }
    }

    #[test]
    fn every_drop_is_an_item_the_dump_has() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let levels = LINES.iter().flat_map(|l| l.iter());
        for &(drop, _) in levels.filter(|(d, _)| !crate::known::is_ours(d.get())) {
            assert!(
                romfs.read(&format!("Pack/Actor/{drop}.pack.zs")).is_ok(),
                "{drop}"
            );
        }
    }
}
