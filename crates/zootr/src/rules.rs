//! The rule language: short sentences saying what Link needs, like
//! `bombs or (adult and item:megaton-hammer)`. Rule files live in `logic/`
//! and are built into the binary. They speak in friendly words that
//! [`vocab`] maps to the game's names.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail, ensure};

use crate::settings::{ADULT_JABU, AdultJabu, value_word};
use crate::world::Era;

pub mod audit;
mod ctx;
mod files;
mod item;
pub(crate) use item::item;
pub mod kinds;
mod lang;
pub mod quest_gates;
pub mod rooms;
mod set;
pub mod vocab;
mod words;

pub(crate) use set::quote;
pub use set::{Edit, Way, set, set_way};

pub use ctx::Ctx;
pub use files::{ExitRule, PlaceRule, RegionRule, SourceRule, settings_read};
pub use lang::{Expr, Have, Need, flag_hash, parse, texts};
pub use words::{Term, Words};

/// What a check needs beyond reaching its place.
pub struct CheckEntry {
    pub name: String,
    pub needs: Expr,
    /// Set for checks that aren't placed actors.
    pub place: Option<(String, Era)>,
    /// The region of its map it stands in, when the map has regions and
    /// it isn't in the map's own.
    pub region: Option<String>,
    /// Dealt only with a setting on.
    pub optional: bool,
    /// From a live room file, which already measured what reaches it.
    pub room: bool,
    /// Why the quest gate audit may pass a gate the rule names no word for.
    pub quest_gate_ok: Option<String>,
}

/// Every rule file, parsed and checked.
pub struct Book {
    abilities: BTreeMap<String, Expr>,
    checks: BTreeMap<u64, CheckEntry>,
    pub exits: Vec<ExitRule>,
    pub alternatives: Vec<PlaceRule>,
    pub insides: Vec<PlaceRule>,
    pub sources: Vec<SourceRule>,
    /// The overworld maps' regions past their own.
    pub regions: Vec<RegionRule>,
    /// What each flag a shopkeeper stands on needs, by its hash.
    keepers: BTreeMap<u32, Expr>,
    toggles: BTreeSet<String>,
    /// The room files, confirmed over baseline.
    pub rooms: Vec<rooms::Room>,
    /// The object kinds, confirmed over baseline.
    pub kinds: Vec<kinds::Kind>,
    /// The hand rules room files took the place of, for the audit.
    pub hand: BTreeMap<u64, CheckEntry>,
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
        let rule = (lang::flag_hash(flag).and_then(|h| self.keepers.get(&h)))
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

    /// The comment above a check's entry in its rule file, line by line,
    /// `#` kept: where it is and how its rule was read.
    pub fn comment(hash: u64) -> Vec<&'static str> {
        let wanted = format!("hash = {hash}");
        for (_, text) in files::FILES {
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

    /// `text` parsed and resolved, for rules from outside the files.
    pub fn resolve(&self, text: &str, ctx: &Ctx) -> Result<Need> {
        self.need(&parse(text)?, ctx)
    }

    pub fn need(&self, expr: &Expr, ctx: &Ctx) -> Result<Need> {
        self.expand(expr, ctx, &mut vec![])
    }

    fn expand<'a>(&'a self, expr: &'a Expr, ctx: &Ctx, path: &mut Vec<&'a str>) -> Result<Need> {
        let many = |exprs: &'a [Expr], path: &mut Vec<&'a str>| -> Result<Vec<Need>> {
            exprs.iter().map(|e| self.expand(e, ctx, path)).collect()
        };
        Ok(match expr {
            Expr::All(exprs) => Need::All(many(exprs, path)?),
            Expr::Any(exprs) => Need::Any(many(exprs, path)?),
            Expr::Word(word) => {
                if let Some(inner) = self.abilities.get(word) {
                    ensure!(!path.contains(&word.as_str()), "`{word}` uses itself");
                    path.push(word);
                    let need = self.expand(inner, ctx, path)?;
                    path.pop();
                    need
                } else {
                    self.word(word, ctx)?
                }
            }
        })
    }

    fn word(&self, word: &str, ctx: &Ctx) -> Result<Need> {
        if item::names(word) {
            return ctx.progressive(|p| item::word(word, p, ctx.lines));
        }
        Ok(match word {
            "always" => Need::Always,
            "never" => Need::Never,
            "child" => Need::Era(Era::Child),
            "adult" => Need::Era(Era::Adult),
            "adult-jabu-jabu" if ctx.open.contains(&value_word(ADULT_JABU, "always")) => {
                // Each value behind its word, so the edge is there whichever.
                let at = |option| Need::Setting(value_word(ADULT_JABU, option));
                let morpha = self.resolve(&vocab::id("beat:morpha")?, ctx)?;
                Need::Any(vec![
                    at("always"),
                    Need::All(vec![at("after-morpha"), morpha]),
                ])
            }
            "adult-jabu-jabu" => match ctx.adult_jabu {
                AdultJabu::Off => Need::Never,
                AdultJabu::Always => Need::Always,
                AdultJabu::AfterMorpha => return self.resolve(&vocab::id("beat:morpha")?, ctx),
            },
            _ => match word.split_once(':') {
                Some(("setting", id)) => {
                    ensure!(self.toggles.contains(id), "no toggle `{id}`");
                    ctx.setting(id)
                }
                Some(("silver", slug)) => {
                    let (nn, _) = (crate::silver::by_slug(slug))
                        .with_context(|| format!("no silver rupee puzzle `{slug}`"))?;
                    crate::silver::need(nn, ctx)
                }
                Some(("flag", hash)) if hash.starts_with('#') => {
                    let hex = &hash[1..];
                    let ok = hex.len() == 8 && u32::from_str_radix(hex, 16).is_ok();
                    ensure!(ok, "`{word}` isn't a flag's 8 hex digit hash");
                    Need::Flag(hash.to_ascii_lowercase())
                }
                Some(("flag", name)) if !name.is_empty() => Need::Flag(name.into()),
                // A soil's bean, planted: a room file's `[[bean]]` gives it.
                Some(("bean", soil)) if soil.parse::<u64>().is_ok() => Need::Flag(word.into()),
                // Something logic can't read yet, or a GameData enum it
                // doesn't track (a race's prize), so nothing proves it.
                Some(("todo" | "enum", what)) if !what.is_empty() => Need::Never,
                _ => bail!("unknown word `{word}`"),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::files::ABILITIES;
    use super::*;
    use crate::known::{actor, item, map};
    use crate::settings::{SHUFFLE_KOKIRI_WALLET, SilverRupees};

    /// The id of a boss defeat, by its word.
    fn beat(word: &str) -> String {
        vocab::id(&format!("beat:{word}")).unwrap()
    }

    fn ctx(progressive: bool, on: &[&str]) -> Ctx {
        Ctx {
            progressive,
            on: on.iter().map(|s| s.to_string()).collect(),
            ..Ctx::for_checks()
        }
    }

    fn have(items: &[&str]) -> Have {
        let mut have = Have::default();
        items.iter().for_each(|i| have.add(i));
        have
    }

    #[test]
    fn a_silver_door_asks_for_its_puzzle_s_rupees_as_they_are_dealt() {
        needs_names!();
        let book = Book::load().unwrap();
        let word = "silver:ice-cavern-block-puzzle";
        let at = |silver| {
            let ctx = Ctx {
                silver,
                ..ctx(true, &[])
            };
            book.resolve(word, &ctx).unwrap()
        };
        assert_eq!(at(SilverRupees::Vanilla), Need::Always);
        let rupees = at(SilverRupees::Shuffled);
        let four = (0..4).fold(Have::default(), |mut h, _| {
            h.add(&crate::silver::rupee(3));
            h
        });
        assert!(!rupees.met(&four, Era::Adult));
        let mut five = four.clone();
        five.add(&crate::silver::rupee(3));
        assert!(rupees.met(&five, Era::Adult));
        assert!(at(SilverRupees::Pouches).met(&have(&[&crate::silver::pouch(3)]), Era::Child));
        let typo = book.resolve("silver:ice-cavern-fake-room", &ctx(true, &[]));
        assert!(format!("{:#}", typo.unwrap_err()).contains("ice-cavern-fake-room"));
    }

    #[test]
    fn abilities_expand_with_era() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let hammer = book.resolve("explosives or hammer", &c).unwrap();
        assert!(hammer.met(&have(&[item::HAMMER]), Era::Adult));
        assert!(!hammer.met(&have(&[item::HAMMER]), Era::Child));
        assert!(hammer.met(&have(&[item::BOMB_BAG_SMALL]), Era::Child));
        assert!(!hammer.met(&have(&[]), Era::Adult));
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
    fn adult_jabu_left_open_keeps_each_value_behind_its_word() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut c = ctx(true, &[]);
        let words = ["off", "always", "after-morpha"].map(|o| value_word(ADULT_JABU, o));
        c.open.extend(words.iter().cloned());
        let Need::Any(forms) = book.resolve("adult-jabu-jabu", &c).unwrap() else {
            panic!("adult Jabu-Jabu left open is an any of its values");
        };
        assert_eq!(forms[0], Need::Setting(words[1].clone()));
        let Need::All(after) = &forms[1] else {
            panic!("after Morpha is an all")
        };
        assert_eq!(after[0], Need::Setting(words[2].clone()));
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
    fn adult_jabu_jabu_reads_its_mode() {
        needs_names!();
        let book = Book::load().unwrap();
        let word = |mode| {
            let ctx = Ctx {
                adult_jabu: mode,
                ..ctx(true, &[])
            };
            book.resolve("adult-jabu-jabu", &ctx).unwrap()
        };
        assert!(matches!(word(AdultJabu::Off), Need::Never));
        assert!(matches!(word(AdultJabu::Always), Need::Always));
        let morpha = beat("morpha");
        assert!(word(AdultJabu::AfterMorpha).met(&have(&[&morpha]), Era::Adult));
        assert!(!word(AdultJabu::AfterMorpha).met(&have(&[]), Era::Adult));
    }

    #[test]
    fn settings_switch_rules() {
        needs_names!();
        let book = Book::load().unwrap();
        let chus: &[&str] = &[item::BOMBCHU_BUNDLE_SMALL];
        let bag = &[chus[0], crate::bombchu_bags::SMALL.get()];
        let bombs = &[chus[0], item::BOMB_BAG_SMALL.get()];
        let chus_in = |mode: &str| book.resolve("bombchus", &ctx(true, &[mode])).unwrap();
        let (bomb_bag, free, bags) = (
            chus_in("bombchus=bomb-bag"),
            chus_in("bombchus=free"),
            chus_in("bombchus=bag"),
        );
        assert!(!bomb_bag.met(&have(chus), Era::Child));
        assert!(bomb_bag.met(&have(bombs), Era::Child));
        assert!(free.met(&have(chus), Era::Child));
        assert!(!bags.met(&have(bombs), Era::Child));
        assert!(bags.met(&have(bag), Era::Child));
        let sticks = |on: &[&str], items: &[&str]| {
            let need = book.resolve("sticks", &ctx(true, on)).unwrap();
            need.met(&have(items), Era::Child)
        };
        let bag = item::STICK_BAG_SMALL.get();
        assert!(sticks(&["shuffle-stick-bag=off"], &[]));
        assert!(!sticks(&["shuffle-stick-bag=on"], &[]));
        assert!(sticks(&["shuffle-stick-bag=on"], &[bag]));
        assert!(
            book.resolve("setting:no-such-toggle", &ctx(true, &[]))
                .is_err()
        );
    }

    #[test]
    fn flags_and_unknown_words() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let flag = book.resolve("flag:Fake_Flag", &c).unwrap();
        let mut h = have(&[]);
        assert!(!flag.met(&h, Era::Child));
        h.set("Fake_Flag");
        assert!(flag.met(&h, Era::Child));
        // A room file names the same flag by its hash.
        let hash = lang::flag_hash("Fake_Flag").unwrap();
        let by_hash = book.resolve(&format!("flag:#{hash:08X}"), &c).unwrap();
        assert!(by_hash.met(&h, Era::Child) && !by_hash.met(&have(&[]), Era::Child));
        // And a flag held by its hash answers to its name.
        let mut held = have(&[]);
        held.set(&format!("#{hash:08X}"));
        assert!(flag.met(&held, Era::Child) && by_hash.met(&held, Era::Child));
        for bad in [
            "strength",
            "flag:",
            "switch:Obj_A",
            "flag:#12",
            "flag:#zzzzzzzz",
        ] {
            assert!(book.resolve(bad, &c).is_err(), "{bad}");
        }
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
            book.resolve(&beat("morpha"), &c).unwrap().to_string()
        );
        // The game swapping a map with no rule would hide a check from logic.
        assert!(book.alternative(map::KAKARIKO_VILLAGE_ADULT, &c).is_err());
        assert!(Book::from_files(&[ok, ("a.toml", rule), ("b.toml", rule)]).is_err());
    }

    /// The Both Ages toggles stay out of logic for now: each item at its
    /// own age, whatever the seed opens.
    #[test]
    fn each_sword_shield_and_boots_needs_its_own_age() {
        needs_names!();
        let book = Book::load().unwrap();
        let every: Vec<&str> = crate::ageless::toggles::TOGGLES.map(|t| t.id).to_vec();
        let cases = [
            ("kokiri-sword", "kokiri-sword", Era::Child),
            ("deku-shield", "deku-shield-chest", Era::Child),
            ("mirror-shield", "mirror-shield", Era::Adult),
            ("iron-boots", "iron-boots", Era::Adult),
            ("hover-boots", "hover-boots", Era::Adult),
            ("zora-tunic", "zora-tunic", Era::Adult),
            ("goron-tunic", "goron-tunic", Era::Adult),
        ];
        for (word, item, home) in cases {
            let other = match home {
                Era::Adult => Era::Child,
                Era::Child => Era::Adult,
            };
            let held = have(&[&vocab::id(&format!("item:{item}")).unwrap()]);
            for on in [&[][..], &every[..]] {
                let met = |era| book.resolve(word, &ctx(true, on)).unwrap().met(&held, era);
                assert!(met(home) && !met(other), "{word}, {} on", on.len());
            }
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

    #[test]
    fn the_well_drains_with_zeldas_lullaby() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let lullaby: &[&str] = &[item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        for hash in [12988877782812797760, 5429815628949128345] {
            let needs = book.need(&book.check(hash).unwrap().needs, &c).unwrap();
            assert!(!needs.met(&have(&[]), Era::Child), "{hash}");
            assert!(needs.met(&have(lullaby), Era::Child), "{hash}");
        }
    }

    #[test]
    fn the_water_temples_sunken_key_wants_boots_tunic_bow_and_longshot() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(false, &[]);
        let needs = book
            .need(&book.check(3693930347660122883).unwrap().needs, &c)
            .unwrap();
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
        let c = ctx(false, &[]);
        let all: [&str; 4] = [
            item::OCARINA_FAIRY,
            item::MELODY_ZELDA_LULLABY,
            item::HEAVY_BOOT,
            item::HOOKSHOT,
        ];
        let needs = book
            .need(&book.check(2503861086004941173).unwrap().needs, &c)
            .unwrap();
        assert!(needs.met(&have(&all), Era::Adult));
        for missing in all {
            let some: Vec<_> = all.into_iter().filter(|i| *i != missing).collect();
            assert!(!needs.met(&have(&some), Era::Adult), "without {missing}");
        }
        // The way in pushes the red block, and asks no shot but the Hookshot.
        let lobby = water_room(&book, 0);
        let way = (lobby.link.iter()).find(|l| l.to == 8).unwrap();
        let way = book.need(&way.expr, &c).unwrap();
        let mut with = all.to_vec();
        assert!(!way.met(&have(&with), Era::Adult));
        with.push(item::GAUNTLET_GORON);
        assert!(way.met(&have(&with), Era::Adult));
    }

    #[test]
    fn the_water_temples_torches_light_from_an_arrow_through_the_lit_one() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(false, &[]);
        let cleared = (water_room(&book, 17).flag.iter())
            .find(|f| f.name == "Water Temple Room17 Cleared")
            .unwrap();
        let needs = book.need(&cleared.expr, &c).unwrap();
        let lullaby: [&str; 2] = [item::OCARINA_FAIRY, item::MELODY_ZELDA_LULLABY];
        assert!(!needs.met(&have(&lullaby), Era::Adult));
        let bow: [&str; 3] = [lullaby[0], lullaby[1], item::RANGE_BOW];
        assert!(needs.met(&have(&bow), Era::Adult));
    }

    #[test]
    fn sheik_in_the_crater_is_past_the_gap_and_the_heat() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let floor = "death-mountain-crater-floor";
        let sheik = book.check(7517995748820283814).unwrap();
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
        let needs = book
            .need(&book.check(744856631664786545).unwrap().needs, &c)
            .unwrap();
        let met = |items: &[&str]| needs.met(&have(items), Era::Adult);
        let tunic = actor::ARMOR_ADULT_GORON;
        assert!(!met(&[item::MAGIC_BEAN]), "the bean alone burns");
        assert!(
            !met(&[item::MAGIC_BEAN, item::HOOKSHOT]),
            "no tunic, it burns"
        );
        assert!(!met(&[tunic, item::HOOKSHOT]), "no bean, no ride");
        assert!(met(&[item::MAGIC_BEAN, tunic, item::HOOKSHOT]));
        assert!(met(&[item::MAGIC_BEAN, tunic, item::HOVER_BOOT]));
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
        let sheik = book.check(7517995748820283814).unwrap();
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

    #[test]
    fn each_minigame_prize_needs_what_its_game_does() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &["bombchus=bomb-bag", "shuffle-masks=off"]);
        let (bag, bow) = (item::BOMBCHU_BUNDLE_SMALL, item::RANGE_BOW);
        let (sling, gerudo) = (item::RANGE_SLING_SHOT, item::TOKEN_GERUDO);
        let (letter, saria) = (item::ZELDA_LETTER, item::MELODY_SARIA_SONG);
        let ocarina = item::OCARINA_FAIRY;
        let epona = item::MELODY_EPONA_SONG;
        let cases: Vec<(&str, Era, Vec<&str>)> = vec![
            (
                "Bombchu bowling: second prize",
                Era::Child,
                vec![bag, item::BOMB_BAG_SMALL],
            ),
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
            ("Fire Arrows", 4598657944866228526),
            ("Ruto's letter", 474136620438465634),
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
        let (bongo, twinrova, morpha) = (beat("bongo-bongo"), beat("twinrova"), beat("morpha"));
        let cases: [(&str, Era, &[&str]); 6] = [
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
        let knife = gift("Medigoron");
        for blast in [item::BOMB_BAG_SMALL, item::HAMMER] {
            assert!(knife.met(&have(&[blast]), Era::Adult), "{blast}");
        }
        assert!(!knife.met(&have(&[]), Era::Adult));
        assert!(!knife.met(&have(&[item::HAMMER]), Era::Child));
        // The bean seller sits upriver: the boulders at Zora River's mouth
        // are its region link, so his rule doesn't ask for them.
        let past = book.regions.iter().find(|r| r.name == "zora-river-mouth");
        let past = &past.unwrap().link[0];
        assert_eq!(past.to, "zora-river");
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
        // Talon sleeps by the courtyard's crates until the cucco wakes him.
        for giver in ["Zelda's letter", "Impa"] {
            assert!(!gift(giver).met(&have(&[]), Era::Child), "{giver}");
            assert!(
                gift(giver).met(&have(&[item::ALARM_CUCCO]), Era::Child),
                "{giver}"
            );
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
        let morpha = beat("morpha");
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

    #[test]
    fn every_item_word_is_an_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let known: BTreeSet<String> = crate::items::scan(&romfs)
            .unwrap()
            .into_iter()
            .map(|i| i.actor)
            .chain(crate::known::ours().map(String::from))
            .collect();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        let mut used = BTreeSet::new();
        let needs: Vec<Need> = book
            .abilities
            .values()
            .chain(book.checks.values().map(|c| &c.needs))
            .chain(book.exits.iter().map(|e| &e.expr))
            .chain(book.sources.iter().map(|s| &s.expr))
            .map(|e| book.need(e, &c).unwrap())
            .collect();
        needs.iter().for_each(|n| n.items(&mut used));
        let missing: Vec<_> = used
            .iter()
            .filter(|a| !known.contains(**a) && !super::item::held(a))
            .collect();
        assert!(missing.is_empty(), "not items: {missing:?}");
    }
}
