//! The rule language: short sentences saying what Link needs, like
//! `bombs or (adult and item:megaton-hammer)`. Rule files live in `logic/`
//! and are built into the binary. They speak in friendly words that
//! [`vocab`] maps to the game's names.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Context, Result};

pub mod audit;
mod check;
mod ctx;
pub mod data;
pub mod defeat;
mod expand;
pub(crate) mod files;
pub(crate) mod halves;
mod item;
pub(crate) use item::{item, names as names_held};
pub mod kinds;
mod lang;
pub mod quest_gates;
pub mod rooms;
pub mod rule_box;
pub mod schema;
mod set;
pub mod switches;
pub mod vocab;
pub mod waterfall;
mod words;

pub use set::quote;
pub use set::{Edit, Way, set, set_way};

pub use check::{CheckEntry, Takes};
pub use ctx::Ctx;
pub use data::{LOGIC_DIR, Origin};
pub use files::{ExitRule, PlaceRule, RegionRule, RideRule, SourceRule, settings_read};
pub use lang::{Have, Need, texts};
pub use words::{Words, water_word};
pub use zootr_logic::files::{ALWAYS, NEVER};
pub use zootr_logic::lang::{Expr, flag_hash, parse};

/// The ability word for any attack Link has (`player/abilities.toml`).
pub const HIT: &str = "damage";

/// Where the entries kept in plain maps came from, by their keys.
#[derive(Default)]
struct Origins {
    abilities: BTreeMap<String, Origin>,
    keepers: BTreeMap<u32, Origin>,
}

/// Every rule file, parsed and checked.
pub struct Book {
    abilities: BTreeMap<String, Expr>,
    /// The ability words a player reads as they are ([`Words`]).
    roots: BTreeSet<String>,
    checks: BTreeMap<u64, CheckEntry>,
    pub exits: Vec<ExitRule>,
    pub alternatives: Vec<PlaceRule>,
    pub insides: Vec<PlaceRule>,
    pub sources: Vec<SourceRule>,
    /// The overworld maps' regions past their own.
    pub regions: Vec<RegionRule>,
    /// The ways between maps no exit in the data takes.
    pub rides: Vec<RideRule>,
    /// What each flag a shopkeeper stands on needs, by its hash.
    keepers: BTreeMap<u32, Expr>,
    origins: Origins,
    toggles: BTreeSet<String>,
    /// The rooms, yours over derived.
    pub rooms: Vec<rooms::Room>,
    /// The places the rooms sit in, each from its `place.toml`.
    pub places: Vec<rooms::Place>,
    /// The object kinds, yours over derived, from `actors/`.
    pub kinds: Vec<kinds::Kind>,
}

impl Book {
    /// What being inside the dungeon at `node` needs, resolved. Every
    /// dungeon has a rule: a moved door carries it along.
    pub fn inside(&self, node: &str, ctx: &Ctx) -> Result<Need> {
        let rule = (self.insides.iter())
            .find(|r| r.place == node)
            .with_context(|| format!("{node} has no inside rule"))?;
        self.need(&rule.expr, ctx)
    }

    /// What loads `map`'s alternative, resolved. Every alternative the
    /// game has needs a rule: its own flag is out of logic's reach.
    pub fn alternative(&self, map: &str, ctx: &Ctx) -> Result<Need> {
        let rule = self
            .alternatives
            .iter()
            .find(|a| a.place == map)
            .with_context(|| format!("{map} has an alternative but no rule for it"))?;
        self.need(&rule.expr, ctx)
    }

    /// What the flag a shopkeeper stands on needs, resolved. Every such
    /// flag needs a rule: the game's own is out of logic's reach.
    pub fn keeper(&self, flag: &str, ctx: &Ctx) -> Result<Need> {
        let rule = (flag_hash(flag).and_then(|h| self.keepers.get(&h)))
            .with_context(|| format!("a shopkeeper stands on {flag} but it has no keeper rule"))?;
        self.need(rule, ctx)
    }

    /// A check's draft name in the rule files, if it has one.
    pub fn name(hash: u64) -> Option<&'static str> {
        static NAMES: OnceLock<BTreeMap<u64, String>> = OnceLock::new();
        // The tests load every rule file, so an error here never ships.
        let names = NAMES.get_or_init(|| {
            Self::load()
                .map(|b| b.checks.into_iter().map(|(h, e)| (h, e.name)).collect())
                .unwrap_or_default()
        });
        names
            .get(&hash)
            .map(String::as_str)
            .filter(|n| !n.is_empty())
    }

    /// The comment above a check's entry in its place's checks file of
    /// yours, line by line, `#` kept: where it is and how its rule was read.
    pub fn comment(hash: u64) -> Vec<&'static str> {
        let wanted = format!("hash = {hash}");
        let yours = (data::BUILT_IN.iter())
            .filter(|(p, _)| p.starts_with(rooms::tree::AREAS) && p.ends_with("/checks.toml"));
        for (_, text) in yours {
            let lines: Vec<&str> = text.lines().collect();
            let Some(at) = lines.iter().position(|l| l.trim() == wanted) else {
                continue;
            };
            let above = lines[..at].iter().rev();
            let above = above.skip_while(|l| l.trim_start().starts_with("[["));
            let mut out: Vec<&str> = above.take_while(|l| l.starts_with('#')).copied().collect();
            out.reverse();
            return out;
        }
        Vec::new()
    }

    /// Where an ability word is written.
    pub fn ability_origin(&self, word: &str) -> Option<&Origin> {
        self.origins.abilities.get(word)
    }

    /// Where the rule for the flag a shopkeeper stands on is written.
    pub fn keeper_origin(&self, flag: u32) -> Option<&Origin> {
        self.origins.keepers.get(&flag)
    }

    /// The hand-written rule for a check, if it has one.
    pub fn check(&self, hash: u64) -> Option<&CheckEntry> {
        self.checks.get(&hash)
    }

    pub fn checks(&self) -> impl Iterator<Item = (u64, &CheckEntry)> {
        self.checks.iter().map(|(h, e)| (*h, e))
    }

    /// The words `expr` can't be met without, abilities opened up: all of
    /// an `and`, and what every side of an `or` shares. A side that's only
    /// a setting is left out of an `or`, since a seed with it on changes the
    /// game there instead.
    pub fn required(&self, expr: &Expr) -> BTreeSet<String> {
        match expr {
            Expr::Word(word) => match self.abilities.get(word) {
                Some(inner) => self.required(inner),
                None => BTreeSet::from([word.clone()]),
            },
            Expr::All(exprs) => exprs.iter().flat_map(|e| self.required(e)).collect(),
            Expr::Any(exprs) => (exprs.iter())
                .filter(|e| !matches!(e, Expr::Word(w) if w.starts_with("setting:")))
                .map(|e| self.required(e))
                .reduce(|a, b| a.intersection(&b).cloned().collect())
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::files::ABILITIES;
    use super::vocab::{Beat, Event, Item};
    use super::*;
    use crate::gifts;
    use crate::known::{actor, item, map};
    use crate::settings::SHUFFLE_KOKIRI_WALLET;
    use crate::world::Era;

    pub(super) fn ctx(progressive: bool, on: &[&str]) -> Ctx {
        Ctx {
            progressive,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Ctx::for_checks()
        }
    }

    /// What the book's entry for a placement comes to under `ctx`.
    fn need_at(book: &Book, check: Check, ctx: &Ctx) -> Need {
        (book.need(&book.check(check.hash()).unwrap().needs, ctx)).unwrap()
    }

    pub(super) fn have(items: &[&str]) -> Have {
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i));
        have
    }

    #[test]
    fn a_beehive_falls_to_what_reaches_and_hurts_it() {
        needs_names!();
        // Its DamageRates give the slingshot seed 0, and a bomb's blast
        // falls short of the overhang (Mac, 2026-11-15).
        let book = Book::load().unwrap();
        let knock = book.resolve("knock-down", &ctx(true, &[])).unwrap();
        assert!(knock.met(&have(&[item::BOOMERANG]), Era::Child));
        assert!(!knock.met(&have(&[item::RANGE_SLING_SHOT]), Era::Child));
        assert!(!knock.met(&have(&[item::BOMB_BAG_SMALL]), Era::Child));
    }

    #[test]
    fn every_bottle_the_pool_deals_is_a_bottle() {
        needs_names!();
        let book = Book::load().unwrap();
        let bottle = book.resolve("bottle", &ctx(true, &[])).unwrap();
        for content in crate::bottles::CONTENTS
            .iter()
            .chain([&item::BOTTLE_LETTER])
        {
            assert!(
                bottle.met(&have(&[content]), Era::Child),
                "{}",
                content.get()
            );
        }
        assert!(!bottle.met(&have(&[]), Era::Child));
    }

    #[test]
    fn an_alternative_takes_its_one_rule() {
        let ok = (ABILITIES, "");
        let rule = "[[alternative]]\nplace = \"zora-domain-adult\"\nneeds = \"beat:morpha\"\n";
        let book = Book::from_files(&[ok, ("a.toml", rule)]).unwrap();
        let c = ctx(true, &[]);
        let need = book.alternative(map::ZORA_DOMAIN_ADULT, &c).unwrap();
        assert_eq!(
            need.to_string(),
            book.resolve(&Beat::Morpha.id(), &c).unwrap().to_string()
        );
        // The game swapping a map with no rule would hide a check from logic.
        assert!(book.alternative(map::KAKARIKO_VILLAGE_ADULT, &c).is_err());
        assert!(Book::from_files(&[ok, ("a.toml", rule), ("b.toml", rule)]).is_err());
    }

    /// Each item with a Both Ages toggle: at its own age with the toggle
    /// off, at either age with it on, and no other toggle opens it.
    #[test]
    fn each_both_ages_toggle_opens_its_item_to_the_other_age() {
        needs_names!();
        let book = Book::load().unwrap();
        let cases = [
            ("kokiri-sword", Item::KokiriSword, Era::Child),
            ("master-sword", Item::MasterSword, Era::Adult),
            ("biggoron-sword", Item::BiggoronsSword, Era::Adult),
            ("deku-shield", Item::DekuShieldChest, Era::Child),
            ("mirror-shield", Item::MirrorShield, Era::Adult),
            ("bow", Item::Bow, Era::Adult),
            ("slingshot", Item::Slingshot, Era::Child),
            ("hammer", Item::MegatonHammer, Era::Adult),
            ("hookshot", Item::Hookshot, Era::Adult),
            ("longshot", Item::Longshot, Era::Adult),
            ("boomerang", Item::Boomerang, Era::Child),
            ("deku-sticks", Item::StickBag, Era::Child),
            ("iron-boots", Item::IronBoots, Era::Adult),
            ("hover-boots", Item::HoverBoots, Era::Adult),
            ("zora-tunic", Item::ZoraTunic, Era::Adult),
            ("goron-tunic", Item::GoronTunic, Era::Adult),
            ("silver-gauntlets", Item::SilverGauntlets, Era::Adult),
            ("golden-gauntlets", Item::GoldenGauntlets, Era::Adult),
        ];
        let word = |toggle: &str| {
            match toggle {
                "biggoron-sword" => "biggorons-sword",
                "deku-sticks" => "sticks",
                "golden-gauntlets" => "gold-gauntlets",
                other => other,
            }
            .to_owned()
        };
        let every: Vec<&str> = crate::ageless::toggles::TOGGLES.map(|t| t.id).to_vec();
        for (toggle, item, home) in cases {
            let id = format!("both-ages-{toggle}");
            assert!(every.contains(&id.as_str()), "no toggle {id}");
            let others: Vec<&str> = every.iter().copied().filter(|t| *t != id).collect();
            let held = Have::of(&[item]);
            let eras = |on: &[&str]| {
                let need = book.resolve(&word(toggle), &ctx(false, on)).unwrap();
                [Era::Child, Era::Adult].map(|era| need.met(&held, era))
            };
            let home_only = [home == Era::Child, home == Era::Adult];
            assert_eq!(eras(&[]), home_only, "{toggle} off");
            assert_eq!(eras(&others), home_only, "{toggle} off, the rest on");
            assert_eq!(eras(&[id.as_str()]), [true, true], "{toggle} on");
        }
    }

    /// The Golden Gauntlets lift what the Silver do, so a child with either
    /// toggle on lifts a silver rock in the Golden, and in the Silver only
    /// with their own.
    #[test]
    fn a_child_lifts_silver_rocks_in_the_golden_gauntlets_too() {
        needs_names!();
        let book = Book::load().unwrap();
        let (silver, gold) = ("both-ages-silver-gauntlets", "both-ages-golden-gauntlets");
        let lifts = |on: &[&str], held| {
            let need = book.resolve("silver-gauntlets", &ctx(false, on)).unwrap();
            need.met(&Have::of(&[held]), Era::Child)
        };
        for (on, in_silver, in_gold) in [
            (&[][..], false, false),
            (&[silver], true, true),
            (&[gold], false, true),
            (&[silver, gold], true, true),
        ] {
            assert_eq!(lifts(on, Item::SilverGauntlets), in_silver, "{on:?}");
            assert_eq!(lifts(on, Item::GoldenGauntlets), in_gold, "{on:?}");
        }
    }

    #[test]
    fn light_needs_an_adult_with_the_mirror_shield() {
        needs_names!();
        let book = Book::load().unwrap();
        let held = have(&[item::SHIELD_MIRROR]);
        let met = |era| {
            book.resolve("light", &ctx(true, &[]))
                .unwrap()
                .met(&held, era)
        };
        assert!(met(Era::Adult) && !met(Era::Child));
    }

    /// Child Link sends a scrub's nut back off the Hylian Shield in the
    /// remake, as adult Link does.
    #[test]
    fn either_age_stuns_a_scrub_with_the_hylian_shield() {
        needs_names!();
        let book = Book::load().unwrap();
        let held = have(&[actor::T_BOX_SHIELD_HYLIAN]);
        let need = book.resolve("stun-scrub", &ctx(true, &[])).unwrap();
        assert!(need.met(&held, Era::Child) && need.met(&held, Era::Adult));
    }

    /// The tunic tricks drop the tunic, for either age, and nothing else.
    #[test]
    fn the_tunic_tricks_let_link_go_without_the_tunic() {
        needs_names!();
        let book = Book::load().unwrap();
        let tricks = [
            (
                "goron-tunic",
                crate::settings::TRICK_NO_GORON_TUNIC,
                actor::ARMOR_ADULT_GORON,
            ),
            (
                "zora-tunic",
                crate::settings::TRICK_NO_ZORA_TUNIC,
                actor::ARMOR_ADULT_ZORA,
            ),
        ];
        for (word, trick, tunic) in tricks {
            let strict = book.resolve(word, &ctx(true, &[])).unwrap();
            assert!(!strict.met(&have(&[]), Era::Adult), "{word}");
            assert!(strict.met(&have(&[tunic]), Era::Adult), "{word}");
            let free = book.resolve(word, &ctx(true, &[trick])).unwrap();
            assert!(free.met(&have(&[]), Era::Adult), "{word}");
            assert!(free.met(&have(&[]), Era::Child), "{word}");
        }
    }

    /// Bottom of the Well's Purple Rupee (50) Chest, inside an invisible
    /// wall: a playtest opened it blind (2026-12-01), which the No Lens of
    /// Truth trick lets logic expect.
    #[test]
    fn no_lens_of_truth_opens_the_wells_hidden_chest_blind() {
        needs_names!();
        let book = Book::load().unwrap();
        let chest = Check::BotWB1InvisibleChest;
        let lens: &[&str] = &[item::GLASS_TRUTH, crate::magic::meter::METER];
        let strict = need_at(&book, chest, &ctx(true, &[]));
        assert!(!strict.met(&have(&[]), Era::Child));
        assert!(!strict.met(&have(&[item::GLASS_TRUTH]), Era::Child));
        assert!(strict.met(&have(lens), Era::Child));
        let trick = crate::settings::TRICK_NO_LENS;
        let blind = need_at(&book, chest, &ctx(true, &[trick]));
        assert!(blind.met(&have(&[]), Era::Child));
    }

    #[test]
    fn the_well_drains_with_zeldas_lullaby() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let lullaby: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        for check in [
            Check::BotWB1UnderwaterRightChest,
            Check::BotWB1UnderwaterFrontChest,
        ] {
            let needs = need_at(&book, check, &c);
            assert!(!needs.met(&have(&[]), Era::Child), "{check:?}");
            assert!(needs.met(&have(lullaby), Era::Child), "{check:?}");
        }
    }

    #[test]
    fn the_water_temples_sunken_key_wants_boots_tunic_bow_and_longshot() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(false, &[]);
        let needs = need_at(&book, Check::WaterTemple1FCentralBowTargetChest, &c);
        let all: [&str; 4] = [
            item::RANGE_BOW,
            item::LONGSHOT,
            item::HEAVY_BOOT,
            actor::ARMOR_ADULT_ZORA,
        ];
        assert!(needs.met(&have(&all), Era::Adult));
        assert!(!needs.met(&have(&all), Era::Child));
        for missing in all {
            let some: Vec<_> = all.into_iter().filter(|i| *i != missing).collect();
            assert!(!needs.met(&have(&some), Era::Adult), "without {missing}");
        }
    }

    /// A Water Temple room's entry, by room: its links and flags, read
    /// through the book.
    fn water_room(book: &Book, room: u32) -> &rooms::RoomFile {
        let room = (book.rooms.iter())
            .find(|r| r.node == map::WATER_TEMPLE.get() && r.file.room == room)
            .unwrap();
        &room.file
    }

    #[test]
    fn the_water_temples_dragon_chest_wants_low_water_boots_and_the_hookshot() {
        needs_names!();
        let book = Book::load().unwrap();
        let high = ctx(false, &[]);
        let c = high.at_water(Some("low"));
        let all: [&str; 2] = [item::HEAVY_BOOT, item::HOOKSHOT];
        let check = Check::WaterTemple1FDragonChest;
        let needs = need_at(&book, check, &c);
        assert!(needs.met(&have(&all), Era::Adult));
        for missing in all {
            let some: Vec<_> = all.into_iter().filter(|i| *i != missing).collect();
            assert!(!needs.met(&have(&some), Era::Adult), "without {missing}");
        }
        // Only at the low water.
        assert!(!need_at(&book, check, &high).met(&have(&all), Era::Adult));
        // The way in pushes the red block, a plain one: with lifting
        // shuffled it takes the Power Bracelet, and no shot but the Hookshot.
        let lobby = water_room(&book, 0);
        let way = (lobby.link.iter()).find(|l| l.to == 8).unwrap();
        let lift = Ctx {
            lines: crate::progressive::Lines {
                power_bracelet: true,
                ..Default::default()
            },
            ..ctx(false, &["shuffle-lift=on"])
        }
        .at_water(Some("low"));
        let way = book.need(&way.expr, &lift).unwrap();
        let mut with = all.to_vec();
        assert!(!way.met(&have(&with), Era::Adult));
        with.push(crate::power_bracelet::BRACELET);
        assert!(way.met(&have(&with), Era::Adult));
    }

    #[test]
    fn the_water_temples_torches_light_from_an_arrow_through_the_lit_one() {
        needs_names!();
        let book = Book::load().unwrap();
        let high = ctx(false, &[]);
        let c = high.at_water(Some("low"));
        let cleared = (water_room(&book, 17).flag.iter())
            .find(|f| f.name == "Water Temple Room17 Cleared")
            .unwrap();
        let needs = book.need(&cleared.expr, &c).unwrap();
        assert!(!needs.met(&have(&[]), Era::Adult));
        let bow: [&str; 1] = [item::RANGE_BOW];
        assert!(needs.met(&have(&bow), Era::Adult));
        // Under the high water the candles stay out.
        let under = book.need(&cleared.expr, &high).unwrap();
        assert!(!under.met(&have(&bow), Era::Adult));
    }

    /// Dodongo's Cavern's step switch stands on a ledge (room 9) that only
    /// the torch room's door opens onto, once its torches burn (#646). With
    /// the stick bag and jumping shuffled, a child without fire finds no
    /// way into the room, whatever else he holds.
    #[test]
    fn the_dodongo_switch_ledge_waits_on_the_torch_rooms_fire() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &["shuffle-stick-bag=on", "shuffle-jump=on"]);
        let rooms = || (book.rooms.iter()).filter(|r| r.node == map::DODONGO_CAVERN.get());
        let ways: Vec<_> = (rooms().flat_map(|r| &r.file.link))
            .filter(|l| l.to == 9)
            .map(|l| book.need(&l.expr, &c).unwrap())
            .collect();
        let torches = (rooms().flat_map(|r| &r.file.flag))
            .find(|f| f.hash == 0x67b834a5)
            .unwrap();
        let torches = book.need(&torches.expr, &c).unwrap();
        let kit = [
            item::BOMB_BAG_SMALL,
            item::RANGE_SLING_SHOT,
            item::BOOMERANG,
            item::GAUNTLET_GORON,
            item::SWORD_KOKIRI,
            crate::rocs_feather::FEATHER,
        ];
        let mut held = have(&kit.map(|i| i.get()));
        let open = |held: &Have| ways.iter().any(|w| w.met(held, Era::Child));
        assert!(!torches.met(&held, Era::Child));
        assert!(!open(&held), "no fire, no way in");
        held.add(item::STICK_BAG_SMALL);
        assert!(torches.met(&held, Era::Child));
        held.set("#67b834a5");
        assert!(open(&held), "the lit torches open the door");
    }

    #[test]
    fn sheik_in_the_crater_is_past_the_gap_and_the_heat() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let floor = "death-mountain-crater-floor";
        let sheik = book.check(Check::DMCSheikInCrater.hash()).unwrap();
        assert_eq!(sheik.region.as_deref(), Some(floor));
        let needs = book.need(&sheik.needs, &c).unwrap();
        let tunic = actor::ARMOR_ADULT_GORON;
        assert!(!needs.met(&have(&[]), Era::Adult), "she stands in the heat");
        assert!(needs.met(&have(&[tunic]), Era::Adult));
        // The gap is the floor's link from the rest of the crater, and the
        // Bolero pad lands past it.
        let region = book.regions.iter().find(|r| r.name == floor).unwrap();
        assert!(region.arrivals.iter().any(|a| a == "fire-bolero"));
        let main = (book.regions.iter())
            .find(|r| r.name == region.map)
            .unwrap();
        let gap = book.need(&main.link[0].expr, &c).unwrap();
        let met = |items: &[&str]| gap.met(&have(items), Era::Adult);
        assert!(!met(&[tunic]), "the tunic alone doesn't cross the gap");
        assert!(!met(&[item::HOOKSHOT]), "the hookshot alone burns");
        assert!(met(&[tunic, item::HOOKSHOT]));
        assert!(met(&[tunic, item::HOVER_BOOT]));
    }

    // #622: the bean ride boards at the soil by the Bolero warp, on the
    // crater floor, so the volcano's heart piece stands in the floor's
    // region and wants its heat.
    #[test]
    fn the_volcano_heart_piece_is_past_the_gap_and_the_heat() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let needs = need_at(&book, Check::DMCVolcanoFreestandingPoH, &c);
        let mut soil = Default::default();
        needs.flags(&mut soil);
        let met = |planted: bool, items: &[&str]| {
            let mut have = have(items);
            soil.iter().filter(|_| planted).for_each(|f| have.set(f));
            needs.met(&have, Era::Adult)
        };
        let tunic = actor::ARMOR_ADULT_GORON;
        assert!(!met(true, &[item::HOOKSHOT]), "no tunic, it burns");
        assert!(!met(false, &[tunic, item::HOOKSHOT]), "no bean, no ride");
        assert!(met(true, &[tunic, item::HOOKSHOT]) && met(true, &[tunic, item::HOVER_BOOT]));
    }

    #[test]
    fn the_tunic_and_bag_givers_need_what_stops_or_thaws_them() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let gift = |giver: &str| {
            let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
            let needs = &book.check(gift.unwrap().hash()).unwrap().needs;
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
            assert!(needs.met(&have(items), era), "{giver} with {items:?}");
        }
        let sheik = book.check(Check::DMCSheikInCrater.hash()).unwrap();
        let sheik = book.need(&sheik.needs, &c).unwrap();
        let given = have(&[actor::OBJ_ARMOR_GORON, item::HOOKSHOT]);
        assert!(sheik.met(&given, Era::Adult), "the given tunic counts");
    }

    #[test]
    fn shuffled_masks_come_only_from_the_pool() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &["shuffle-masks", "shuffle-masks=on"]);
        let (letter, saria) = (item::ZELDA_LETTER, item::MELODY_SARIA_SONG);
        let skull = book.resolve("skull-mask", &c).unwrap();
        assert!(!skull.met(&have(&[letter]), Era::Child));
        assert!(skull.met(&have(&[item::MASK_SKULL]), Era::Child));
        let truth = book.resolve("mask-of-truth", &c).unwrap();
        assert!(!truth.met(&have(&[letter, item::OCARINA_FAIRY, saria]), Era::Child));
        assert!(truth.met(&have(&[item::MASK_TRUTH]), Era::Adult));
    }

    /// The frogs give their heart piece for the Song of Storms alone, the
    /// first time they hear it; their bug game opens once they've heard
    /// all six songs.
    #[test]
    fn the_frogs_heart_piece_needs_only_the_song_of_storms() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let need = |giver: &str| {
            let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
            book.need(&book.check(gift.unwrap().hash()).unwrap().needs, &c)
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
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let songs = [
            ("Frogs: Zelda's Lullaby", item::MELODY_ZELDA_LULLABY),
            ("Frogs: Saria's Song", item::MELODY_SARIA_SONG),
            ("Frogs: Epona's Song", item::MELODY_EPONA_SONG),
            ("Frogs: Sun's Song", item::MELODY_SUN_SONG),
            ("Frogs: Song of Time", item::MELODY_TIME_SONG),
        ];
        for (giver, own) in songs {
            let gift = (crate::gifts::GIFTS.iter()).find(|g| g.giver == giver);
            let needs = &book.check(gift.unwrap().hash()).unwrap().needs;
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
        let book = Book::load().unwrap();
        let off = ["shuffle-masks=off", "lock-overworld-doors=off"];
        let c = ctx(true, &[&["bombchus=bomb-bag"], &off[..]].concat());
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
            let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
            let needs = &book.check(gift.unwrap().hash()).unwrap().needs;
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
        let book = Book::load().unwrap();
        let gift = |c: &Ctx, giver: &str| {
            let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
            book.need(&book.check(gift.unwrap().hash()).unwrap().needs, c)
                .unwrap()
        };
        let kept = ctx(true, &[]);
        let shuffled = Ctx {
            lines: crate::progressive::Lines {
                kokiri_wallet: true,
                ..Default::default()
            },
            ..ctx(true, &[SHUFFLE_KOKIRI_WALLET])
        };
        let none = have(&[]);
        for giver in ["Market shooting gallery", "Diving game", "Dampe's dig"] {
            assert!(gift(&kept, giver).met(&none, Era::Child), "{giver}");
            let needs = gift(&shuffled, giver);
            assert!(!needs.met(&none, Era::Child), "{giver}");
            for wallet in [
                crate::starter_bags::WALLET,
                item::WALLET_MEDIUM,
                item::WALLET_LARGE,
            ] {
                assert!(needs.met(&have(&[wallet]), Era::Child), "{giver} {wallet}");
            }
        }
    }

    /// Nayru's Great Fairy asks 300 rupees, past the Kokiri Wallet: an
    /// item set (`logic sample`) names the wallet that holds it by word.
    #[test]
    fn a_wallet_word_pays_the_dearest_great_fairy() {
        needs_names!();
        let nayru = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Great Fairy of Nayru");
        let rupees = crate::shops::offering(nayru.unwrap().hash()).unwrap();
        let pay = ctx(true, &[]).wallet(rupees).unwrap();
        assert!(!pay.met(&have(&[]), Era::Adult));
        for wallet in [Item::AdultsWallet, Item::GiantsWallet] {
            assert!(pay.met(&Have::of(&[wallet]), Era::Adult), "{wallet}");
        }
    }

    #[test]
    fn the_minigame_chests_need_the_lens_and_the_races_nothing() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let chest = |hash| book.need(&book.check(hash).unwrap().needs, &c).unwrap();
        let [treasure, hookshot, heart] = crate::gifts::PRIZE_CHESTS.map(chest);
        let lens: [&str; 2] = [crate::magic::meter::NAME, item::GLASS_TRUTH];
        assert!(treasure.met(&have(&lens), Era::Child));
        assert!(!treasure.met(&have(&lens[..1]), Era::Child));
        assert!(!treasure.met(&have(&[]), Era::Child));
        for race in [hookshot, heart] {
            assert!(race.met(&have(&[]), Era::Adult));
        }
    }

    #[test]
    fn the_new_givers_need_their_rules_and_nothing_less() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        // Placed pickups have no giver, so these are by hash.
        let pickups = [
            ("Fire Arrows", Check::LHSun.hash()),
            ("Ruto's letter", Check::LHUnderwaterItem.hash()),
        ];
        let gift = |giver: &str| {
            let hash = match pickups.iter().find(|p| p.0 == giver) {
                Some(p) => p.1,
                None => {
                    let gift = crate::gifts::GIFTS.iter().find(|g| g.giver == giver);
                    gift.unwrap().hash()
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
            ("Ruto's letter", Era::Child, &[&**item::SCALE_SILVER][..]),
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
        assert!(!gift("Poe collector").met(&have(&poes), Era::Child));
        // Bonooru's check stands in the adult lake's map, so a child can't take it.
        let song = gifts::GIFTS.iter().find(|g| g.giver == "Bonooru").unwrap();
        let song = book.check(song.hash()).unwrap();
        assert_eq!(song.place.as_ref().map(|(_, era)| *era), Some(Era::Adult));
        let knife = gift("Medigoron");
        for blast in [item::BOMB_BAG_SMALL, item::HAMMER] {
            assert!(knife.met(&have(&[blast]), Era::Adult), "{blast}");
        }
        assert!(!knife.met(&have(&[]), Era::Adult));
        assert!(!knife.met(&have(&[item::HAMMER]), Era::Child));
        // The bean seller sits upriver: the boulders at Zora River's mouth
        // are its region link, so his rule doesn't ask for them.
        let upriver = "zora-river-upriver";
        let seller = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Bean seller");
        let seller = book.check(seller.unwrap().hash()).unwrap();
        assert_eq!(seller.region.as_deref(), Some(upriver));
        let past = book.regions.iter().find(|r| r.name == "zora-river");
        let past = &past.unwrap().link[0];
        assert_eq!(past.to, upriver);
        let past = book.need(&past.expr, &c).unwrap();
        assert!(!past.met(&have(&[]), Era::Child));
        assert!(past.met(&have(&[item::BOMB_BAG_SMALL]), Era::Child));
        assert!(past.met(&have(&[]), Era::Adult), "adult climbs past");
        assert!(gift("Bean seller").met(&have(&[]), Era::Child));
        let letter = have(
            &poes[1..3]
                .iter()
                .copied()
                .chain([&**item::BOTTLE_LETTER, &**item::MELODY_EPONA_SONG])
                .collect::<Vec<_>>(),
        );
        assert!(
            gift("Poe collector").met(&letter, Era::Adult),
            "Ruto's letter is a bottle"
        );
        // Talon sleeps by the courtyard's crates until the cucco wakes him,
        // and only a jump crosses from his crates into the drain (the
        // maintainer's play, 2026-12-14).
        let feather = crate::rocs_feather::FEATHER.get();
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
        let book = Book::load().unwrap();
        let c = ctx(false, &[]);
        let biggoron = crate::gifts::GIFTS.iter().find(|g| g.giver == "Biggoron");
        let sword = &book.check(biggoron.unwrap().hash()).unwrap().needs;
        let sword = book.need(sword, &c).unwrap();
        assert!(sword.met(&have(&[item::CLAIM_CHECK]), Era::Adult));
        assert!(!sword.met(&have(&[]), Era::Adult));
        // Both stand at the summit, whose boulder is a link.
        let summit = Some("death-mountain-trail-summit");
        assert_eq!(
            book.check(biggoron.unwrap().hash())
                .unwrap()
                .region
                .as_deref(),
            summit
        );
        let chain = book
            .sources
            .iter()
            .find(|s| s.name == "Claim Check")
            .unwrap();
        assert_eq!(chain.region.as_deref(), summit);
        let chain = book.need(&chain.expr, &c).unwrap();
        let all: [&str; 4] = [
            item::OCARINA_FAIRY,
            item::MELODY_ZELDA_LULLABY,
            item::BOTTLE,
            item::LONGSHOT,
        ];
        assert!(chain.met(&have(&all), Era::Adult));
        for (i, left) in all.iter().enumerate() {
            let mut rest = all.to_vec();
            rest.remove(i);
            assert!(!chain.met(&have(&rest), Era::Adult), "without {left}");
        }
        // The lake's tunnel into the domain, and Morpha thawing the King.
        let morpha = Beat::Morpha.id();
        let other: [&str; 3] = [item::SCALE_SILVER, &morpha, item::LONGSHOT];
        assert!(chain.met(&have(&other), Era::Adult));
    }

    #[test]
    fn talon_takes_the_pocket_cucco_or_the_egg_it_hatches_from() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let talon = crate::gifts::GIFTS
            .iter()
            .find(|g| g.giver == "Talon: Pocket Cucco");
        let needs = &book.check(talon.unwrap().hash()).unwrap().needs;
        let needs = book.need(needs, &c).unwrap();
        for held in [item::POCKET_EGG, item::POCKET_CUCCO] {
            assert!(needs.met(&have(&[held]), Era::Adult), "{held}");
        }
        assert!(!needs.met(&have(&[]), Era::Adult));
    }

    #[test]
    fn each_zora_preset_opens_its_way_without_the_item() {
        needs_names!();
        let book = Book::load().unwrap();
        // A region's link, or else the exit between two places.
        let rule = |from: &str, to: &str| {
            let links = book.regions.iter().filter(|r| r.name == from);
            match links.flat_map(|r| &r.link).find(|l| l.to == to) {
                Some(link) => &link.expr,
                None => {
                    let (from, to) = (vocab::node(from).unwrap(), vocab::node(to).unwrap());
                    let exit = book.exits.iter().find(|e| e.from == from && e.to == to);
                    &exit.unwrap().expr
                }
            }
        };
        let lullaby: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        let ways: [(&str, &str, &str, &[&str], Era); 4] = [
            (
                "zora-domain",
                "zora-domain-behind-king",
                "king-zora-moved",
                &[item::BOTTLE_LETTER],
                Era::Child,
            ),
            (
                "zora-fountain-child",
                "jabu-jabu",
                "jabu-open",
                &[item::BOTTLE],
                Era::Child,
            ),
            (
                "zora-river-child",
                "zora-domain-child",
                "open-waterfall",
                lullaby,
                Era::Child,
            ),
            (
                "zora-river-adult",
                "zora-domain-adult",
                "open-waterfall",
                lullaby,
                Era::Adult,
            ),
        ];
        for (from, to, setting, item, era) in ways {
            let expr = rule(from, to);
            let need = |on: &[&str]| book.need(expr, &ctx(true, on)).unwrap();
            assert!(need(&[setting]).met(&have(&[]), era), "{setting}");
            assert!(!need(&[]).met(&have(&[]), era), "{from} without {setting}");
            assert!(need(&[]).met(&have(item), era), "{from} with {item:?}");
        }
        // Only the child map walls King Zora off.
        let king = book.need(
            rule("zora-domain", "zora-domain-behind-king"),
            &ctx(true, &[]),
        );
        assert!(king.unwrap().met(&have(&[]), Era::Adult), "adult fountain");
    }
}
