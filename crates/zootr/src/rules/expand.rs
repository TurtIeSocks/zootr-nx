//! Words into needs: abilities opened up, settings and flags read, and the
//! words that stand for something else resolved ([`Book::need`]).

use anyhow::{Context, Result, bail, ensure};

use super::rooms::BEAN;
use super::vocab::Beat;
use super::{Book, Ctx, Expr, Need, item, parse};
use crate::settings::{AdultJabu, Bridge, GanonsBossKey, Setting, value_word};
use crate::world::Era;

impl Book {
    /// `rule` parsed and resolved, for rules from outside the files: an
    /// [`Ability`](oot_api::Ability), or the text of a longer one.
    pub fn resolve(&self, rule: impl AsRef<str>, ctx: &Ctx) -> Result<Need> {
        self.need(&parse(rule.as_ref())?, ctx)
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

    /// The `[[rupee]]` entries of the live rooms.
    fn live_rupees(&self) -> impl Iterator<Item = &super::rooms::Rupee> {
        (self.rooms.iter().filter(|r| r.live)).flat_map(|r| &r.file.rupee)
    }

    /// Every room's `[[bean]]` entries.
    pub fn beans(&self) -> impl Iterator<Item = &super::rooms::Bean> {
        self.rooms.iter().flat_map(|r| &r.file.bean)
    }

    /// The word for the bean in `soil`: by its `[[bean]]`'s name, or its
    /// placement while it has none.
    pub fn bean_in(&self, soil: u64) -> String {
        (self.bean_at(soil)).map_or_else(|| format!("{BEAN}{soil}"), |b| b.word())
    }

    /// The `[[bean]]` of `soil`, when a room has one.
    pub fn bean_at(&self, soil: u64) -> Option<&super::rooms::Bean> {
        self.beans().find(|b| b.soil == soil)
    }

    /// The `rupee:` words of puzzle `slug`'s rupees the live rooms place.
    pub fn rupees_of(&self, slug: &str) -> Vec<String> {
        let words = (self.live_rupees()).filter(|r| r.puzzle == slug);
        let words: std::collections::BTreeSet<String> = words.map(|r| r.word()).collect();
        words.into_iter().collect()
    }

    /// A gate's goal `text` as a need, `None` standing open.
    fn gate(&self, text: Option<&str>, ctx: &Ctx) -> Result<Need> {
        match text {
            Some(text) => crate::goals::Goal::parse(text)?.need(self, ctx),
            None => Ok(Need::Always),
        }
    }

    /// Ganon's Boss Key: its `goal`'s need, else the key itself.
    fn ganon_key(&self, goal: Option<&str>, ctx: &Ctx) -> Result<Need> {
        match goal {
            Some(_) => self.gate(goal, ctx),
            None => Ok(crate::keys::boss_key(crate::keys::castle())),
        }
    }

    fn word(&self, word: &str, ctx: &Ctx) -> Result<Need> {
        if item::names(word) {
            return ctx.progressive(|p| item::word(word, p, ctx.lines));
        }
        Ok(match word {
            super::ALWAYS => Need::Always,
            "never" => Need::Never,
            "child" => Need::Era(Era::Child),
            "adult" => Need::Era(Era::Adult),
            "adult-jabu-jabu"
                if ctx
                    .open
                    .contains(&value_word(Setting::AdultJabuJabu, "always")) =>
            {
                // Each value behind its word, so the edge is there whichever.
                let at = |option| Need::Setting(value_word(Setting::AdultJabuJabu, option));
                let morpha = self.resolve(Beat::Morpha.id(), ctx)?;
                Need::Any(vec![
                    at("always"),
                    Need::All(vec![at("after-morpha"), morpha]),
                ])
            }
            "adult-jabu-jabu" => match ctx.adult_jabu {
                AdultJabu::Off => Need::Never,
                AdultJabu::Always => Need::Always,
                AdultJabu::AfterMorpha => return self.resolve(Beat::Morpha.id(), ctx),
            },
            _ if word == Setting::RainbowBridge.word() => {
                match ctx.try_each_open(Setting::RainbowBridge, |b: Bridge| {
                    let fixed = b.preset().is_none_or(|p| p.fixed());
                    fixed
                        .then(|| self.gate(b.need_text("", 0).as_deref(), ctx))
                        .transpose()
                })? {
                    Some(open) => open,
                    None => self.gate(ctx.bridge.as_deref(), ctx)?,
                }
            }
            _ if word == Setting::GanonsBossKey.word() => {
                match ctx.try_each_open(Setting::GanonsBossKey, |k: GanonsBossKey| {
                    let fixed = k.preset().is_none_or(|p| p.fixed());
                    fixed
                        .then(|| self.ganon_key(k.goal_text("", 0).as_deref(), ctx))
                        .transpose()
                })? {
                    Some(open) => open,
                    None => self.ganon_key(ctx.ganon_goal.as_deref(), ctx)?,
                }
            }
            _ => match word.split_once(':') {
                Some(("setting", id)) => {
                    ensure!(self.toggles.contains(id), "no toggle `{id}`");
                    ctx.word(id)
                }
                Some((super::defeat::DEFEAT, scope)) => self.defeat(scope, ctx)?,
                Some(("silver", slug)) => {
                    let (nn, _) = (crate::silver::by_slug(slug))
                        .with_context(|| format!("no silver rupee puzzle `{slug}`"))?;
                    crate::silver::need(nn, ctx, &self.rupees_of(slug))
                }
                // A silver rupee, taken: a live room's `[[rupee]]` gives it.
                Some(("rupee", hash)) if hash.parse::<u64>().is_ok() => {
                    let placed = (self.live_rupees()).any(|r| r.word() == word);
                    ensure!(placed, "`{word}`: no [[rupee]] in a live room places it");
                    Need::Flag(word.into())
                }
                Some(("keys", rest)) => {
                    let (n, count) = crate::keys::word(rest)?;
                    crate::keys::smalls(n, count, ctx).unwrap_or(Need::Always)
                }
                Some(("flag", hash)) if hash.starts_with('#') => {
                    let hex = &hash[1..];
                    let ok = hex.len() == 8 && u32::from_str_radix(hex, 16).is_ok();
                    ensure!(ok, "`{word}` isn't a flag's 8 hex digit hash");
                    Need::Flag(hash.to_ascii_lowercase())
                }
                Some(("flag", name)) if !name.is_empty() => Need::Flag(name.into()),
                // A small-key door, named: it opens as `small-key` does,
                // since keys gate by the counts (`keys::dungeon_need`).
                Some(("lock", id)) if id.parse::<u64>().is_ok() => Need::Always,
                // A soil's bean, planted: a room file's `[[bean]]` gives it.
                Some(("bean", _)) => {
                    let planted = self.beans().any(|b| b.word() == word);
                    ensure!(planted, "`{word}`: no [[bean]] goes by that name");
                    Need::Flag(word.into())
                }
                // The water at one of its place's levels: met in that
                // level's copy of a part alone (`Ctx::water`).
                Some(("water", level)) => {
                    let known = (self.places.iter())
                        .filter_map(|p| p.water.as_ref())
                        .any(|w| w.levels.iter().any(|l| l == level));
                    ensure!(known, "`{word}`: no place's water has level `{level}`");
                    match ctx.water.as_deref() == Some(level) {
                        true => Need::Always,
                        false => Need::Never,
                    }
                }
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
    use oot_api::Ability;

    use super::super::Have;
    use super::super::lang;
    use super::super::tests::{ctx, have};
    use super::super::vocab::Place;
    use super::*;
    use crate::known::item;
    use crate::progressive::Lines;
    use crate::settings::SilverRupees;
    use clap::ValueEnum;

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
        let taken = (book.rupees_of("ice-cavern-block-puzzle").into_iter()).map(Need::Flag);
        assert_eq!(at(SilverRupees::Vanilla), Need::All(taken.collect()));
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

    /// With vanilla rupees a door asks for each of its puzzle's rupees the
    /// live rooms place, taken; dealt, as before. A `rupee:` word no
    /// `[[rupee]]` places fails.
    #[test]
    fn a_vanilla_silver_door_asks_for_each_rupee_its_rooms_place() {
        use super::super::rooms::load::tests::{deku_place, hand, placed};
        use super::super::rooms::tree::tests::split;
        needs_names!();
        let slug = "ice-cavern-block-puzzle";
        let rupee = |n: u64| {
            format!(
                "[[rupee]]\nrupee = {n}\npuzzle = \"{slug}\"\nneeds = \"always\"\nwhy = \"fake spot\"\n"
            )
        };
        let text = format!(
            "room = 4\nname = \"Room04\"\n{}",
            (1..=5).map(rupee).collect::<String>()
        );
        let files = [
            vec![deku_place()],
            split("areas/deku-tree/room-04", true, &text),
        ]
        .concat();
        let book = Book::from_parts(&hand(), &placed(&files)).unwrap();
        let at = |silver| {
            let ctx = Ctx {
                silver,
                ..ctx(true, &[])
            };
            book.resolve(format!("silver:{slug}"), &ctx).unwrap()
        };
        let Need::All(flags) = at(SilverRupees::Vanilla) else {
            panic!("vanilla rupees are each taken");
        };
        for n in 1..=5 {
            assert!(
                flags.contains(&Need::Flag(format!("rupee:{n}"))),
                "rupee {n}"
            );
        }
        let taken: Vec<Need> = (book.rupees_of(slug).into_iter()).map(Need::Flag).collect();
        assert_eq!(flags, taken);
        // Every rupee but the fake fifth, the real room's included.
        let mut four = Have::default();
        (book.rupees_of(slug).iter())
            .filter(|w| *w != "rupee:5")
            .for_each(|w| four.set(w));
        assert!(!at(SilverRupees::Vanilla).met(&four, Era::Adult));
        four.set("rupee:5");
        assert!(at(SilverRupees::Vanilla).met(&four, Era::Adult));
        assert!(matches!(
            at(SilverRupees::Shuffled),
            Need::Items { count: 5, .. }
        ));
        assert!(matches!(
            at(SilverRupees::Pouches),
            Need::Items { count: 1, .. }
        ));
        let c = ctx(true, &[]);
        assert_eq!(
            book.resolve("rupee:3", &c).unwrap(),
            Need::Flag("rupee:3".into())
        );
        assert!(
            book.resolve("rupee:6", &c).is_err(),
            "no [[rupee]] places it"
        );
    }

    #[test]
    fn a_keys_word_asks_for_its_dungeon_s_small_keys() {
        use crate::keys::KeyModes;
        use crate::settings::DungeonKeys;
        needs_names!();
        let book = Book::load().unwrap();
        let n = crate::keys::dungeon_in(Place::GerudoTrainingGround.name()).unwrap();
        let ring = crate::key_tints::ring(n);
        let word = "keys:gerudo-training-ground:2";
        let at = |keys| {
            let ctx = Ctx {
                keys: KeyModes::roll(keys, 0),
                ..ctx(true, &[])
            };
            book.resolve(word, &ctx).unwrap()
        };
        let singles = at(DungeonKeys::Singles);
        assert!(!singles.met(&have(&[]), Era::Adult));
        assert!(!singles.met(&have(&[&ring]), Era::Adult));
        assert!(singles.met(&have(&[&ring, &ring]), Era::Adult));
        assert!(at(DungeonKeys::Rings).met(&have(&[&ring]), Era::Child));
        // Held from the start, every copy is Link's before he sets out.
        let start: Vec<&str> = (crate::keys::SINGLES.iter().copied()).collect();
        assert!(at(DungeonKeys::Start).met(&have(&start), Era::Adult));
        let none = book.resolve("keys:gerudo-training-ground:0", &ctx(true, &[]));
        assert_eq!(none.unwrap(), Need::Always);
        for bad in [
            "keys:fake-temple:1",
            "keys:deku-tree:1",
            "keys:gerudo-training-ground:99",
            "keys:gerudo-training-ground",
            "keys:gerudo-training-ground:two",
        ] {
            assert!(book.resolve(bad, &ctx(true, &[])).is_err(), "{bad}");
        }
    }

    /// A small-key door's word opens as `small-key` does; a lock with no
    /// id is no word.
    #[test]
    fn a_lock_reads_as_always() {
        needs_names!();
        let book = Book::load().unwrap();
        let c = ctx(true, &[]);
        assert!(matches!(book.resolve("lock:42", &c).unwrap(), Need::Always));
        assert!(book.resolve("lock:door", &c).is_err());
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
    fn adult_jabu_left_open_keeps_each_value_behind_its_word() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut c = ctx(true, &[]);
        let words =
            ["off", "always", "after-morpha"].map(|o| value_word(Setting::AdultJabuJabu, o));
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

    /// The six medallions, `drop` of them left out.
    fn medallions(drop: usize) -> Have {
        let all = crate::bridge::MEDALLIONS.map(|m| m.get());
        have(&all[drop..])
    }

    #[test]
    fn the_bridge_word_reads_its_option() {
        needs_names!();
        let book = Book::load().unwrap();
        let word = |bridge: Bridge, custom: &str| {
            let ctx = Ctx {
                bridge: bridge.need_text(custom, 7),
                ..ctx(true, &[])
            };
            book.resolve(Setting::RainbowBridge.word(), &ctx).unwrap()
        };
        assert!(matches!(word(Bridge::Open, ""), Need::Always));
        let (bongo, twinrova) = (Beat::BongoBongo.id(), Beat::Twinrova.id());
        let vanilla = word(Bridge::Vanilla, "");
        assert!(vanilla.met(&have(&[&bongo, &twinrova]), Era::Adult));
        assert!(!vanilla.met(&have(&[&bongo]), Era::Adult));
        let six = word(Bridge::SixMedallions, "");
        assert!(six.met(&medallions(0), Era::Adult));
        assert!(!six.met(&medallions(1), Era::Adult));
        let two = word(Bridge::Custom, "2 of medallions");
        assert!(two.met(&medallions(4), Era::Adult));
        assert!(!two.met(&medallions(5), Era::Adult));
    }

    #[test]
    fn ganons_boss_key_is_the_key_or_its_goal() {
        needs_names!();
        let book = Book::load().unwrap();
        let word = |key: GanonsBossKey| {
            let ctx = Ctx {
                ganon_goal: key.goal_text("", 7),
                ..ctx(true, &[])
            };
            book.resolve(Setting::GanonsBossKey.word(), &ctx).unwrap()
        };
        let copy = crate::key_tints::boss(crate::keys::castle());
        assert!(word(GanonsBossKey::Keys).met(&have(&[&copy]), Era::Adult));
        assert!(!word(GanonsBossKey::Keys).met(&medallions(0), Era::Adult));
        let six = word(GanonsBossKey::SixMedallions);
        assert!(six.met(&medallions(0), Era::Adult));
        assert!(!six.met(&have(&[&copy]), Era::Adult));
    }

    #[test]
    fn the_gates_left_open_keep_each_fixed_value_behind_its_word() {
        needs_names!();
        let book = Book::load().unwrap();
        let mut c = ctx(true, &[]);
        for &b in Bridge::value_variants() {
            c.open.insert(value_word(
                Setting::RainbowBridge,
                &crate::settings::choice_id(b),
            ));
        }
        for &k in GanonsBossKey::value_variants() {
            c.open.insert(value_word(
                Setting::GanonsBossKey,
                &crate::settings::choice_id(k),
            ));
        }
        let forms = |word: Setting| match book.resolve(word.word(), &c).unwrap() {
            Need::Any(forms) => forms,
            other => panic!("{word} left open is {other:?}"),
        };
        // Custom and Random never reach logic: the world rolls Random.
        let open = Need::Setting(value_word(Setting::RainbowBridge, "open"));
        assert!(forms(Setting::RainbowBridge).contains(&open));
        assert_eq!(
            forms(Setting::RainbowBridge).len(),
            Bridge::value_variants().len() - 2
        );
        assert_eq!(
            forms(Setting::GanonsBossKey).len(),
            GanonsBossKey::value_variants().len() - 2
        );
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
        let morpha = Beat::Morpha.id();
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
        let chus_in = |mode: &str| {
            book.resolve(Ability::Bombchus, &ctx(true, &[mode]))
                .unwrap()
        };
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
            let need = book.resolve(Ability::Sticks, &ctx(true, on)).unwrap();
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
    fn epona_takes_the_race_until_it_is_skipped() {
        needs_names!();
        let book = Book::load().unwrap();
        let rides = |skip: &str, items: &[&str]| {
            let shuffled = Ctx {
                lines: Lines {
                    kokiri_wallet: true,
                    ..Default::default()
                },
                ..ctx(true, &["shuffle-kokiri-wallet=on", skip])
            };
            let need = book.resolve(Ability::Epona, &shuffled).unwrap();
            need.met(&have(items), Era::Adult)
        };
        let song = [item::OCARINA_FAIRY.get(), item::MELODY_EPONA_SONG.get()];
        assert!(!rides("skip-epona-race=off", &song));
        assert!(rides("skip-epona-race", &song));
        // The skip gives no song.
        assert!(!rides("skip-epona-race", &song[..1]));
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
        let by_hash = book.resolve(format!("flag:#{hash:08X}"), &c).unwrap();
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
}
