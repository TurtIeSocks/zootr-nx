//! Words into needs: abilities opened up, settings and flags read, and the
//! words that stand for something else resolved ([`Book::need`]).

use anyhow::{Context, Result, bail, ensure};

use super::rooms::BEAN;
use super::{
    Book, Ctx, DOOR_SONG_HELD, DOOR_SONG_PLAYED, DOOR_SONG_UNASKED, Expr, Need, RANDOMIZER, item,
    parse,
};
use crate::dungeon::Dungeon;
use crate::lang::flag_hex;
use crate::settings::{
    AdultJabu, Bridge, DoorSong, GanonsBossKey, Setting, Trial, Trials, TrickItem,
};
use crate::vocab::Beat;
use crate::world::Era;

/// A gate's Custom pick left open: the player's own goal, which their
/// world reads (`goal` in the export's rules).
fn own(goal: Setting) -> Need {
    Need::Setting(goal.word().into())
}

/// A need the seed itself settles.
fn either(met: bool) -> Need {
    match met {
        true => Need::Always,
        false => Need::Never,
    }
}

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
            Expr::Word(word) => self.open_word(word, ctx, path)?,
        })
    }

    /// What `word` needs, reached through the ability words of `path`.
    pub(super) fn open_word<'a>(
        &'a self,
        word: &'a str,
        ctx: &Ctx,
        path: &mut Vec<&'a str>,
    ) -> Result<Need> {
        if let Some(need) = ctx.opened.get(&ctx.water, word) {
            return Ok(need);
        }
        let need = self.open_new(word, ctx, path)?;
        ctx.opened.keep(&ctx.water, word, &need);
        Ok(need)
    }

    fn open_new<'a>(&'a self, word: &'a str, ctx: &Ctx, path: &mut Vec<&'a str>) -> Result<Need> {
        if let Some(inner) = self.abilities.get(word) {
            ensure!(!path.contains(&word), "`{word}` uses itself");
            path.push(word);
            let need = self.expand(inner, ctx, path)?;
            path.pop();
            return Ok(need);
        }
        match word.split_once(':') {
            Some((head, place)) if let Some(item) = TrickItem::from_word(head) => {
                self.spared(item, place, ctx, path)
            }
            _ => self.word(word, ctx),
        }
    }

    /// The `[[rupee]]` entries of the live rooms.
    pub(super) fn live_rupees(&self) -> impl Iterator<Item = &super::rooms::Rupee> {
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
            None => Ok(crate::keys::boss_key(Dungeon::GanonsCastle, ctx)),
        }
    }

    fn word(&self, word: &str, ctx: &Ctx) -> Result<Need> {
        if item::names(word) {
            return ctx.progressive(|p| item::word(word, p, ctx.lines));
        }
        Ok(match word {
            super::ALWAYS => Need::Always,
            super::NEVER => Need::Never,
            "child" => Need::Era(Era::Child),
            "adult" => Need::Era(Era::Adult),
            RANDOMIZER => either(ctx.randomized),
            DOOR_SONG_PLAYED => either(ctx.door_song == DoorSong::Played),
            DOOR_SONG_HELD => either(ctx.door_song == DoorSong::Held),
            DOOR_SONG_UNASKED => either(ctx.door_song == DoorSong::Unasked),
            "adult-jabu-jabu" => {
                let ask = |at: AdultJabu| {
                    Ok(match at {
                        AdultJabu::Off => None,
                        AdultJabu::Always => Some(Need::Always),
                        AdultJabu::AfterMorpha => Some(self.resolve(Beat::Morpha.id(), ctx)?),
                    })
                };
                match ctx.try_each_open(Setting::AdultJabuJabu, ask)? {
                    Some(open) => open,
                    None => ask(ctx.adult_jabu)?.unwrap_or(Need::Never),
                }
            }
            _ if word == Setting::RainbowBridge.word() => {
                match ctx.try_each_open(Setting::RainbowBridge, |b: Bridge| {
                    if b == Bridge::Custom {
                        return Ok(Some(own(Setting::BridgeGoal)));
                    }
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
                    if k == GanonsBossKey::Custom {
                        return Ok(Some(own(Setting::GanonsBossKeyGoal)));
                    }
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
                Some((super::defeat::OWN, enemy)) => self.own(enemy, ctx)?,
                Some((super::defeat::BEATEN, enemy)) => self.beaten(enemy, ctx)?,
                // Left open, the export reads `ganons-trials=done` alone,
                // whatever its base has here.
                Some(("trial-down", trial)) => {
                    let trial =
                        Trial::from_word(trial).with_context(|| format!("no trial `{trial}`"))?;
                    let open = ctx.open.contains(&*Trials::Done.at().word());
                    match !open && ctx.trials_down.contains(&trial) {
                        true => Need::Always,
                        false => Need::Never,
                    }
                }
                Some(("silver", slug)) => {
                    let (nn, _) = (crate::holders::silver::by_slug(slug))
                        .with_context(|| format!("no silver rupee puzzle `{slug}`"))?;
                    super::silver::need(nn, ctx, &self.rupees_of(slug))
                }
                // A silver rupee, taken: a live room's `[[rupee]]` gives it.
                Some(("rupee", hash)) if hash.parse::<u64>().is_ok() => {
                    let placed = (self.live_rupees()).any(|r| r.word() == word);
                    ensure!(placed, "`{word}`: no [[rupee]] in a live room places it");
                    Need::Flag(word.into())
                }
                Some(("keys", rest)) => {
                    let (dungeon, count) = crate::keys::word(rest)?;
                    crate::keys::smalls(dungeon, count, ctx).unwrap_or(Need::Always)
                }
                Some(("flag", hash)) if hash.starts_with('#') => {
                    let ok = flag_hex(&hash[1..]).is_some();
                    ensure!(ok, "`{word}` isn't a flag's 8 hex digit hash");
                    Need::Flag(hash.to_ascii_lowercase())
                }
                Some(("flag", name)) if !name.is_empty() => Need::Flag(name.into()),
                // A small-key door, named: it opens as `small-key` does,
                // since keys gate by each part's rule (`logic::worst`).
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

    use super::super::tests::{ctx, have};
    use super::super::{Have, flag_hash};
    use super::*;
    use crate::known::item;
    use crate::progressive::Lines;
    use crate::settings::{At, Bombchus, Setting, SilverModes, SilverRupees, Words};
    use zootr_game::worded::Worded;

    #[test]
    fn a_silver_door_asks_for_its_puzzle_s_rupees_as_they_are_dealt() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let word = "silver:ice-cavern-block-puzzle";
        let at = |rupees| {
            let ctx = Ctx {
                silver: SilverModes::unrolled(rupees),
                ..ctx(true, &[])
            };
            book.resolve(word, &ctx).unwrap()
        };
        let taken = (book.rupees_of("ice-cavern-block-puzzle").into_iter()).map(Need::Flag);
        assert_eq!(at(SilverRupees::Vanilla), Need::All(taken.collect()));
        let rupees = at(SilverRupees::Shuffled);
        let four = (0..4).fold(Have::default(), |mut h, _| {
            h.add(&crate::holders::silver::rupee(3));
            h
        });
        assert!(!rupees.met(&four, Era::Adult));
        let mut five = four.clone();
        five.add(&crate::holders::silver::rupee(3));
        assert!(rupees.met(&five, Era::Adult));
        assert!(
            at(SilverRupees::Pouches).met(&have(&[&crate::holders::silver::pouch(3)]), Era::Child)
        );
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
        let at = |rupees| {
            let ctx = Ctx {
                silver: SilverModes::unrolled(rupees),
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
        let book = Book::built_in().unwrap();
        let ring = crate::keys::ring(Dungeon::TrainingGround);
        let word = "keys:gerudo-training-ground:2";
        let at = |keys| {
            let ctx = Ctx {
                keys,
                ..ctx(true, &[])
            };
            book.resolve(word, &ctx).unwrap()
        };
        let singles = at(KeyModes::fixed(DungeonKeys::Anywhere));
        assert!(!singles.met(&have(&[]), Era::Adult));
        assert!(!singles.met(&have(&[&ring]), Era::Adult));
        assert!(singles.met(&have(&[&ring, &ring]), Era::Adult));
        assert!(at(KeyModes::ringed()).met(&have(&[&ring]), Era::Child));
        // Held from the start, every copy is Link's before he sets out.
        let start: Vec<&str> = (crate::keys::SINGLES.iter().map(|k| k.get())).collect();
        assert!(at(KeyModes::fixed(DungeonKeys::Start)).met(&have(&start), Era::Adult));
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
        let book = Book::built_in().unwrap();
        let c = ctx(true, &[]);
        assert!(matches!(book.resolve("lock:42", &c).unwrap(), Need::Always));
        assert!(book.resolve("lock:door", &c).is_err());
    }

    #[test]
    fn abilities_expand_with_era() {
        needs_names!();
        let book = Book::built_in().unwrap();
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
        let book = Book::built_in().unwrap();
        let mut c = ctx(true, &[]);
        let picks = [AdultJabu::Off, AdultJabu::Always, AdultJabu::AfterMorpha];
        c.open = Words::of(picks);
        let Need::Any(forms) = book.resolve("adult-jabu-jabu", &c).unwrap() else {
            panic!("adult Jabu-Jabu left open is an any of its values");
        };
        assert_eq!(forms[0], Need::Setting(picks[1].at().to_string()));
        let Need::All(after) = &forms[1] else {
            panic!("after Morpha is an all")
        };
        assert_eq!(after[0], Need::Setting(picks[2].at().to_string()));
    }

    /// The six medallions, `drop` of them left out.
    fn medallions(drop: usize) -> Have {
        let all = crate::rules::MEDALLIONS.map(|m| m.get());
        have(&all[drop..])
    }

    #[test]
    fn the_bridge_word_reads_its_option() {
        needs_names!();
        let book = Book::built_in().unwrap();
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
        let book = Book::built_in().unwrap();
        let word = |key: GanonsBossKey| {
            let ctx = Ctx {
                ganon_goal: key.goal_text("", 7),
                ..ctx(true, &[])
            };
            book.resolve(Setting::GanonsBossKey.word(), &ctx).unwrap()
        };
        let copy = crate::keys::boss_copy(Dungeon::GanonsCastle);
        assert!(word(GanonsBossKey::Keys).met(&have(&[&copy]), Era::Adult));
        assert!(!word(GanonsBossKey::Keys).met(&medallions(0), Era::Adult));
        let six = word(GanonsBossKey::SixMedallions);
        assert!(six.met(&medallions(0), Era::Adult));
        assert!(!six.met(&have(&[&copy]), Era::Adult));
    }

    #[test]
    fn the_gates_left_open_keep_each_fixed_value_behind_its_word() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let mut c = ctx(true, &[]);
        for &b in Bridge::ALL {
            c.open.insert(b);
        }
        for &k in GanonsBossKey::ALL {
            c.open.insert(k);
        }
        let forms = |word: Setting| match book.resolve(word.word(), &c).unwrap() {
            Need::Any(forms) => forms,
            other => panic!("{word} left open is {other:?}"),
        };
        // Random never reaches logic: the world rolls it.
        let open = Need::Setting(Bridge::Open.at().to_string());
        assert!(forms(Setting::RainbowBridge).contains(&open));
        assert_eq!(forms(Setting::RainbowBridge).len(), Bridge::ALL.len() - 1);
        assert_eq!(
            forms(Setting::GanonsBossKey).len(),
            GanonsBossKey::ALL.len() - 1
        );
        // A custom goal is the player's, left to their world.
        let own = |at: At, goal: Setting| {
            Need::All(vec![Need::Setting(at.to_string()), super::own(goal)])
        };
        let bridge = own(Bridge::Custom.at(), Setting::BridgeGoal);
        assert!(forms(Setting::RainbowBridge).contains(&bridge));
        let key = own(GanonsBossKey::Custom.at(), Setting::GanonsBossKeyGoal);
        assert!(forms(Setting::GanonsBossKey).contains(&key));
    }

    #[test]
    fn adult_jabu_jabu_reads_its_mode() {
        needs_names!();
        let book = Book::built_in().unwrap();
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
    fn a_seed_s_door_asks_one_thing_of_its_song() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let words = [
            (DoorSong::Played, DOOR_SONG_PLAYED),
            (DoorSong::Held, DOOR_SONG_HELD),
            (DoorSong::Unasked, DOOR_SONG_UNASKED),
        ];
        for (door_song, met) in words {
            let ctx = Ctx {
                door_song,
                ..ctx(true, &[])
            };
            for (_, word) in words {
                let need = book.resolve(word, &ctx).unwrap();
                assert_eq!(matches!(need, Need::Always), word == met, "{word}");
            }
        }
    }

    #[test]
    fn settings_switch_rules() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let chus: &[&str] = &[item::BOMBCHU_BUNDLE_SMALL];
        let bag = &[chus[0], crate::known::ours::name::BOMBCHU_BAG_SMALL.get()];
        let bombs = &[chus[0], item::BOMB_BAG_SMALL.get()];
        let chus_in = |mode: Bombchus| {
            book.resolve(Ability::Bombchus, &ctx(true, &[mode.at()]))
                .unwrap()
        };
        let (bomb_bag, free, bags) = (
            chus_in(Bombchus::BombBag),
            chus_in(Bombchus::Free),
            chus_in(Bombchus::Bag),
        );
        assert!(!bomb_bag.met(&have(chus), Era::Child));
        assert!(bomb_bag.met(&have(bombs), Era::Child));
        assert!(free.met(&have(chus), Era::Child));
        assert!(!bags.met(&have(bombs), Era::Child));
        assert!(bags.met(&have(bag), Era::Child));
        let sticks = |bag: At, items: &[&str]| {
            let need = book.resolve(Ability::Sticks, &ctx(true, &[bag])).unwrap();
            need.met(&have(items), Era::Child)
        };
        let bag = item::STICK_BAG_SMALL.get();
        let (off, on) = (
            At::Off(Setting::ShuffleStickBag),
            At::On(Setting::ShuffleStickBag),
        );
        assert!(sticks(off, &[]));
        assert!(!sticks(on, &[]));
        assert!(sticks(on, &[bag]));
        assert!(
            book.resolve("setting:no-such-toggle", &ctx(true, &[]))
                .is_err()
        );
    }

    #[test]
    fn epona_takes_the_race_until_it_is_skipped() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let rides = |skip: At, items: &[&str]| {
            let shuffled = Ctx {
                lines: Lines {
                    kokiri_wallet: true,
                    ..Default::default()
                },
                ..ctx(true, &[At::On(Setting::ShuffleKokiriWallet), skip])
            };
            let need = book.resolve(Ability::Epona, &shuffled).unwrap();
            need.met(&have(items), Era::Adult)
        };
        let song = [item::OCARINA_FAIRY.get(), item::MELODY_EPONA_SONG.get()];
        assert!(!rides(At::Off(Setting::SkipEponaRace), &song));
        assert!(rides(At::On(Setting::SkipEponaRace), &song));
        // The skip gives no song.
        assert!(!rides(At::On(Setting::SkipEponaRace), &song[..1]));
    }

    #[test]
    fn flags_and_unknown_words() {
        needs_names!();
        let book = Book::built_in().unwrap();
        let c = ctx(true, &[]);
        let flag = book.resolve("flag:Fake_Flag", &c).unwrap();
        let mut h = have(&[]);
        assert!(!flag.met(&h, Era::Child));
        h.set("Fake_Flag");
        assert!(flag.met(&h, Era::Child));
        // A room file names the same flag by its hash.
        let hash = flag_hash("Fake_Flag").unwrap();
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
