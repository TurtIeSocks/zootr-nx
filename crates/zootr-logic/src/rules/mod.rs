//! The rule language: short sentences saying what Link needs, like
//! `bombs or (adult and item:megaton-hammer)`. Rule files are the
//! logic data ([`data::tree`]). They speak in friendly words that
//! [`crate::vocab`] maps to the game's names.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use oot_api::Ability;

mod check;
pub mod chips;
mod ctx;
pub mod data;
pub mod defeat;
mod expand;
pub(crate) mod files;
pub mod friendly;
#[cfg(test)]
mod givers;
pub mod halves;
mod item;
#[cfg(test)]
mod ours;
#[cfg(any(test, feature = "fixture"))]
pub use item::{MEDALLIONS, holding};
pub(crate) use item::{item, names as names_held};
pub mod kept;
pub mod kinds;
pub mod locking;
mod named;
mod opened;
pub mod rooms;
pub mod rule_box;
pub mod schema;
mod set;
pub mod silver;
pub mod switches;
pub mod tricks;
mod wallet;
pub mod waterfall;
mod whole;
mod words;

pub use set::quote;
pub use set::{Edit, Way, set, set_way};

pub use crate::engine::{Have, Need, texts};
use crate::known::MapName;
pub use crate::lang::{Expr, flag_hash, flag_named, parse};
pub use crate::rule_shapes::{
    ALWAYS, DOOR_SONG_HELD, DOOR_SONG_PLAYED, DOOR_SONG_UNASKED, NEVER, RANDOMIZER, always,
};
pub use check::{CheckEntry, PartRule, Takes};
pub use ctx::Ctx;
pub use data::{LOGIC_DIR, Origin};
pub use files::{ExitRule, PlaceRule, RegionRule, RideRule, SourceRule, settings_read};
pub use named::Named;
pub use words::{Words, water_word};

/// Any attack Link has.
pub const HIT: Ability = Ability::Damage;

/// Where the entries kept in plain maps came from, by their keys.
#[derive(Clone, Default)]
struct Origins {
    abilities: BTreeMap<String, Origin>,
    keepers: BTreeMap<u32, Origin>,
}

/// Every rule file, parsed and checked.
#[derive(Clone)]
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
    pub fn alternative(&self, map: &MapName, ctx: &Ctx) -> Result<Need> {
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
        // The tests load every rule file, so an error here never ships.
        let book = Self::built_in().ok()?;
        let name = book.checks.get(&hash)?.name.as_str();
        Some(name).filter(|n| !n.is_empty())
    }

    /// A check's name in the rule files, else its hash.
    pub fn named(hash: u64) -> String {
        Self::name(hash).map_or_else(|| hash.to_string(), String::from)
    }

    /// The comment above a check's entry in its place's checks file of
    /// yours, line by line, `#` kept: where it is and how its rule was read.
    pub fn comment(hash: u64) -> Vec<&'static str> {
        let wanted = format!("hash = {hash}");
        let yours = (data::tree().iter()).filter(|(p, _)| crate::check_names::holds_names(p));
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
            Expr::Word(word) => match self.abilities.get(tricks::bare(word)) {
                Some(inner) => self.required(inner),
                None => BTreeSet::from([word.clone()]),
            },
            Expr::All(exprs) => exprs.iter().flat_map(|e| self.required(e)).collect(),
            Expr::Any(exprs) => (exprs.iter())
                .filter(|e| !matches!(e, Expr::Word(w) if w.starts_with(crate::lang::SETTING)))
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
    use super::rooms::{Key, Via};
    use super::*;
    use crate::holders::gifts;
    use crate::known::{item, map};
    use crate::vocab::{Beat, Event};

    use crate::settings::{At, Setting, Words};
    use crate::world::Era;

    /// `ctx` in a seed that shuffles jumping.
    pub(super) fn grounded(ctx: Ctx) -> Ctx {
        Ctx {
            lines: crate::progressive::Lines {
                feather: true,
                ..Default::default()
            },
            ..ctx
        }
    }

    /// No person's soul shuffled.
    pub(super) const NO_SOULS: [At; 9] = {
        let [a, b, c, d, e] = crate::npcs::SETTINGS;
        let [f, g, h] = zootr_ids::foes::SETTINGS;
        [
            At::Off(a),
            At::Off(b),
            At::Off(c),
            At::Off(d),
            At::Off(e),
            At::Off(f),
            At::Off(g),
            At::Off(h),
            At::Off(Setting::DogSouls),
        ]
    };

    pub(super) fn ctx(progressive: bool, on: &[At]) -> Ctx {
        Ctx {
            progressive,
            on: Words::of(on.iter().copied()),
            ..Ctx::for_checks()
        }
    }

    /// The gift `giver` hands over.
    pub(super) fn gift_of(giver: &str) -> &'static gifts::Gift {
        (gifts::GIFTS.iter().find(|g| g.giver == giver))
            .unwrap_or_else(|| panic!("no gift of {giver}"))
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
        let book = Book::built_in().unwrap();
        let knock = book.resolve(Ability::KnockDown, &ctx(true, &[])).unwrap();
        assert!(knock.met(&have(&[item::BOOMERANG]), Era::Child));
        assert!(!knock.met(&have(&[item::RANGE_SLING_SHOT]), Era::Child));
        assert!(!knock.met(&have(&[item::BOMB_BAG_SMALL]), Era::Child));
    }

    #[test]
    fn every_bottle_the_pool_deals_is_a_bottle() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let bottle = book.resolve(Ability::Bottle, &ctx(true, &[])).unwrap();
        for content in crate::bottles::CONTENTS {
            assert!(
                bottle.met(&have(&[content]), Era::Child),
                "{}",
                content.get()
            );
        }
        assert!(!bottle.met(&have(&[]), Era::Child));
        // The letter's holds nothing else until King Zora has read it.
        assert!(!bottle.met(&have(&[item::BOTTLE_LETTER]), Era::Child));
        assert!(bottle.met(&have(&[&Event::LetterRead.id()]), Era::Child));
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
            book.resolve(Beat::Morpha.id(), &c).unwrap().to_string()
        );
        // The game swapping a map with no rule would hide a check from logic.
        assert!(book.alternative(map::KAKARIKO_VILLAGE_ADULT, &c).is_err());
        assert!(Book::from_files(&[ok, ("a.toml", rule), ("b.toml", rule)]).is_err());
    }

    #[test]
    fn light_needs_an_adult_with_the_mirror_shield() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let held = have(&[item::SHIELD_MIRROR]);
        let met = |era| {
            book.resolve(Ability::Light, &ctx(true, &[]))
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
        let book = Book::built_in().unwrap();
        let held = have(&[item::T_BOX_SHIELD_HYLIAN]);
        let need = book.resolve(Ability::StunScrub, &ctx(true, &[])).unwrap();
        assert!(need.met(&held, Era::Child) && need.met(&held, Era::Adult));
    }

    /// The tunic tricks drop the tunic, for either age, and nothing else.
    #[test]
    fn the_tunic_tricks_let_link_go_without_the_tunic() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let tricks = [
            (
                Ability::GoronTunic,
                Setting::TrickNoGoronTunic,
                item::ARMOR_ADULT_GORON,
            ),
            (
                Ability::ZoraTunic,
                Setting::TrickNoZoraTunic,
                item::ARMOR_ADULT_ZORA,
            ),
        ];
        for (word, trick, tunic) in tricks {
            let strict = book.resolve(word, &ctx(true, &[])).unwrap();
            assert!(!strict.met(&have(&[]), Era::Adult), "{word}");
            assert!(strict.met(&have(&[tunic]), Era::Adult), "{word}");
            let free = book.resolve(word, &ctx(true, &[At::On(trick)])).unwrap();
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
        let book = Book::built_in().unwrap();
        let chest = Check::BotWB1InvisibleChest;
        let lens: &[&str] = &[item::GLASS_TRUTH, crate::known::ours::name::MAGIC_METER];
        let strict = need_at(book, chest, &ctx(true, &[]));
        assert!(!strict.met(&have(&[]), Era::Child));
        assert!(!strict.met(&have(&[item::GLASS_TRUTH]), Era::Child));
        assert!(strict.met(&have(lens), Era::Child));
        let trick = Setting::TrickNoLens;
        let blind = need_at(book, chest, &ctx(true, &[At::On(trick)]));
        assert!(blind.met(&have(&[]), Era::Child));
    }

    #[test]
    fn the_well_drains_with_zeldas_lullaby() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let c = ctx(true, &[]);
        let lullaby: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        for check in [
            Check::BotWB1UnderwaterRightChest,
            Check::BotWB1UnderwaterFrontChest,
        ] {
            let needs = need_at(book, check, &c);
            assert!(!needs.met(&have(&[]), Era::Child), "{check:?}");
            assert!(needs.met(&have(lullaby), Era::Child), "{check:?}");
        }
    }

    #[test]
    fn the_water_temples_sunken_key_wants_boots_tunic_and_longshot() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let c = ctx(false, &[]);
        let needs = need_at(book, Check::WaterTemple1FCentralBowTargetChest, &c);
        let all: [&str; 3] = [item::LONGSHOT, item::HEAVY_BOOT, item::ARMOR_ADULT_ZORA];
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

    /// The rule of the room link by `via` from part `from` into the part of
    /// `node`'s map that stands for hand region `region`.
    pub(super) fn way_in<'b>(
        book: &'b Book,
        node: &str,
        region: &str,
        from: Key,
        via: Via,
    ) -> &'b Expr {
        let into = |room: &'b rooms::Room| {
            let file = &room.file;
            let part = (file.part.iter()).find(|p| p.region.as_deref() == Some(region))?;
            let to = (file.room, part.key, from, via);
            (file.link.iter()).find(|l| (l.to, l.to_part, l.from, l.via) == to)
        };
        let mut rooms = book.rooms.iter().filter(|r| r.node == node);
        &rooms.find_map(into).unwrap().expr
    }

    #[test]
    fn the_water_temples_dragon_chest_wants_low_water_boots_and_the_hookshot() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let high = ctx(false, &[]);
        let c = high.at_water(Some("low"));
        let all: [&str; 2] = [item::HEAVY_BOOT, item::HOOKSHOT];
        let check = Check::WaterTemple1FDragonChest;
        let needs = need_at(book, check, &c);
        assert!(needs.met(&have(&all), Era::Adult));
        for missing in all {
            let some: Vec<_> = all.into_iter().filter(|i| *i != missing).collect();
            assert!(!needs.met(&have(&some), Era::Adult), "without {missing}");
        }
        // Only at the low water.
        assert!(!need_at(book, check, &high).met(&have(&all), Era::Adult));
        // The way in pushes the red block, a plain one: with lifting
        // shuffled it takes the Power Bracelet, and no shot but the Hookshot.
        let lobby = water_room(book, 0);
        let way = (lobby.link.iter()).find(|l| l.to == 8).unwrap();
        let lift = Ctx {
            lines: crate::progressive::Lines {
                power_bracelet: true,
                ..Default::default()
            },
            ..ctx(false, &[At::On(Setting::ShuffleLift)])
        }
        .at_water(Some("low"));
        let way = book.need(&way.expr, &lift).unwrap();
        let mut with = all.to_vec();
        assert!(!way.met(&have(&with), Era::Adult));
        with.push(crate::known::ours::name::POWER_BRACELET);
        assert!(way.met(&have(&with), Era::Adult));
    }

    #[test]
    fn the_water_temples_torches_light_from_an_arrow_through_the_lit_one() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let high = ctx(false, &[]);
        let c = high.at_water(Some("low"));
        let cleared = (water_room(book, 17).flag.iter())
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
        let book = Book::built_in().unwrap();
        let c = grounded(ctx(
            true,
            &[Setting::ShuffleStickBag, Setting::ShuffleJump].map(At::On),
        ));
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
            crate::known::ours::name::KOKIRIS_FEATHER,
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
        let book = Book::built_in().unwrap();
        let c = ctx(true, &[]);
        let floor = "death-mountain-crater-floor";
        let sheik = book.check(Check::DMCSheikInCrater.hash()).unwrap();
        assert_eq!(sheik.region.as_deref(), Some(floor));
        let needs = book.need(&sheik.needs, &c).unwrap();
        let tunic = item::ARMOR_ADULT_GORON;
        assert!(!needs.met(&have(&[]), Era::Adult), "she stands in the heat");
        assert!(needs.met(&have(&[tunic]), Era::Adult));
        // The gap is crossed from Goron City's side, which asks no tunic,
        // to a target by the Bolero pad: the way onto the floor asks it.
        let node = map::DEATH_MOUNTAIN_CRATER_ADULT.get();
        let way = way_in(book, node, floor, Key(2), Via::Hookshot);
        let gap = book.need(way, &c).unwrap();
        assert!(!gap.met(&have(&[tunic]), Era::Adult));
        assert!(!gap.met(&have(&[item::HOOKSHOT]), Era::Adult), "it burns");
        assert!(gap.met(&have(&[tunic, item::HOOKSHOT]), Era::Adult));
    }

    // #622: the bean ride boards at the soil by the Bolero warp, on the
    // crater floor, so the volcano's heart piece stands in the floor's
    // region and wants its heat.
    #[test]
    fn the_volcano_heart_piece_is_past_the_gap_and_the_heat() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let c = ctx(true, &[]);
        let needs = need_at(book, Check::DMCVolcanoFreestandingPoH, &c);
        let mut soil = Default::default();
        needs.flags(&mut soil);
        let met = |planted: bool, items: &[&str]| {
            let mut have = have(items);
            soil.iter().filter(|_| planted).for_each(|f| have.set(f));
            needs.met(&have, Era::Adult)
        };
        let tunic = item::ARMOR_ADULT_GORON;
        assert!(!met(true, &[item::HOOKSHOT]), "no tunic, it burns");
        assert!(!met(false, &[tunic, item::HOOKSHOT]), "no bean, no ride");
        assert!(met(true, &[tunic, item::HOOKSHOT]) && met(true, &[tunic, item::HOVER_BOOT]));
    }

    #[test]
    fn each_zora_preset_opens_its_way_without_the_item() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let rule = |from: &str, to: &str| {
            let [from, to] = [from, to].map(|w| crate::vocab::node(w).unwrap());
            let exit = book.exits.iter().find(|e| e.from == from && e.to == to);
            &exit.unwrap().expr
        };
        let lullaby: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        let ways: [(&str, &str, Setting, &[&str], Era); 4] = [
            (
                "zora-domain-child",
                "zora-fountain-child",
                Setting::KingZoraMoved,
                &[item::BOTTLE_LETTER],
                Era::Child,
            ),
            (
                "zora-fountain-child",
                "jabu-jabu",
                Setting::JabuOpen,
                &[item::BOTTLE],
                Era::Child,
            ),
            (
                "zora-river-child",
                "zora-domain-child",
                Setting::OpenWaterfall,
                lullaby,
                Era::Child,
            ),
            (
                "zora-river-adult",
                "zora-domain-adult",
                Setting::OpenWaterfall,
                lullaby,
                Era::Adult,
            ),
        ];
        for (from, to, setting, item, era) in ways {
            let expr = rule(from, to);
            let need = |on: &[At]| {
                let on = [on, &NO_SOULS].concat();
                book.need(expr, &ctx(true, &on)).unwrap()
            };
            assert!(need(&[At::On(setting)]).met(&have(&[]), era), "{setting}");
            assert!(!need(&[]).met(&have(&[]), era), "{from} without {setting}");
            assert!(need(&[]).met(&have(item), era), "{from} with {item:?}");
        }
    }
}
