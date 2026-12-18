//! Playing the world: what Link reaches with what he has, round by round.

use std::collections::{BTreeSet, HashMap};

use super::*;

impl World {
    /// Grow `seen` to every place reachable with `have`, among the places
    /// `inside` keeps, never by the edges `skip` names.
    fn grow(&self, seen: &mut [bool], have: &Have, inside: &dyn Fn(usize) -> bool, skip: &[usize]) {
        let mut grew = true;
        while grew {
            grew = false;
            let mut era_seen = [false; 2];
            for (i, s) in seen.iter().enumerate() {
                if *s {
                    era_seen[self.places[i].1 as usize] = true;
                }
            }
            for (i, e) in self.edges.iter().enumerate() {
                if seen[e.to] || !inside(e.to) || skip.contains(&i) {
                    continue;
                }
                let (from, era) = match e.from {
                    Some(f) => (seen[f], self.places[f].1),
                    None => {
                        let era = self.places[e.to].1;
                        (era_seen[era as usize], era)
                    }
                };
                if from && e.need.met(have, era) {
                    seen[e.to] = true;
                    grew = true;
                }
            }
        }
    }

    /// Collect everything reachable from `START`, starting with `start`,
    /// with `items` at the checks that hold them, round by round.
    pub fn play(&self, start: &Have, items: &HashMap<u64, &str>) -> Play {
        self.play_in(&[self.start()], &|_| true, &|_| true, start, items)
    }

    /// [`World::play`] from the places `from`, never leaving the places
    /// `inside` keeps (a dungeon's rooms or an area's maps, for `logic
    /// sample`), and taking only the sources `sources` keeps.
    pub fn play_in(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        sources: &dyn Fn(&Source) -> bool,
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> Play {
        self.play_by(from, inside, sources, &[], start, items)
    }

    /// What Link reaches from `from` alone with `start` and nothing at the
    /// checks, with the places he sees: how far a start lets him go. Never
    /// by Return to Start, which lands at the seed's own starts, not
    /// `from`.
    pub fn reach_from(&self, from: usize, start: &Have) -> (Play, Vec<bool>) {
        let returns: Vec<usize> = self.starts.returns.iter().map(|&(_, e)| e).collect();
        let play = self.play_by(
            &[from],
            &|_| true,
            &|_| true,
            &returns,
            start,
            &HashMap::new(),
        );
        let mut seen = vec![false; self.places.len()];
        seen[from] = true;
        self.grow(&mut seen, &play.have, &|_| true, &returns);
        (play, seen)
    }

    /// [`World::play_in`], never by the edges `skip` names.
    fn play_by(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        sources: &dyn Fn(&Source) -> bool,
        skip: &[usize],
        start: &Have,
        items: &HashMap<u64, &str>,
    ) -> Play {
        let mut have = start.clone();
        let mut seen = vec![false; self.places.len()];
        from.iter().for_each(|&f| seen[f] = true);
        let (mut reached, mut sourced) = (HashSet::new(), vec![false; self.sources.len()]);
        let mut first = vec![None; self.locations.len()];
        let mut rounds = Vec::new();
        loop {
            self.grow(&mut seen, &have, inside, skip);
            let mut round = Vec::new();
            for (i, l) in self.locations.iter().enumerate() {
                let era = self.places[l.place].1;
                if first[i].is_none() && seen[l.place] && l.need.met(&have, era) {
                    first[i] = Some(rounds.len());
                    if reached.insert(l.hash) {
                        round.push(Got::Check(l.hash));
                    }
                }
            }
            for (i, s) in self.sources.iter().enumerate() {
                let here = |&p: &usize| seen[p] && s.need.met(&have, self.places[p].1);
                if !sourced[i] && sources(s) && s.places.iter().any(here) {
                    sourced[i] = true;
                    round.push(Got::Source(i));
                }
            }
            if round.is_empty() {
                break;
            }
            for got in &round {
                match got {
                    Got::Check(h) => items.get(h).into_iter().for_each(|i| have.add(i)),
                    Got::Source(i) => {
                        let s = &self.sources[*i];
                        match s.gives {
                            Gives::Item => have.add(&s.item),
                            Gives::Flag => have.set(&s.item),
                        }
                    }
                }
            }
            rounds.push(round);
        }
        Play {
            have,
            rounds,
            reached,
            first,
        }
    }

    /// The age each one-age check in `reached` needs something done at
    /// first: the other era, when withholding every source whose places
    /// are all in that era loses the check. Starts with `start`, nothing
    /// at the checks.
    pub fn firsts(&self, start: &Have, reached: &HashSet<u64>) -> HashMap<u64, Era> {
        self.firsts_in(start, reached, &|_| true)
    }

    /// [`World::firsts`], taking only the sources `sources` keeps.
    pub fn firsts_in(
        &self,
        start: &Have,
        reached: &HashSet<u64>,
        sources: &dyn Fn(&Source) -> bool,
    ) -> HashMap<u64, Era> {
        let without = |era: Era| {
            let keep =
                |s: &Source| sources(s) && !s.places.iter().all(|&p| self.places[p].1 == era);
            let play = self.play_in(&[self.start()], &|_| true, &keep, start, &HashMap::new());
            play.reached
        };
        let lost = [without(Era::Child), without(Era::Adult)];
        let mut eras: HashMap<u64, BTreeSet<Era>> = HashMap::new();
        for l in &self.locations {
            let era = self.places[l.place].1;
            let copy = eras.entry(l.hash).or_default();
            if l.need.possible(era) {
                copy.insert(era);
            }
        }
        let other = |era: Era| match era {
            Era::Child => Era::Adult,
            Era::Adult => Era::Child,
        };
        (eras.into_iter())
            .filter(|(h, _)| reached.contains(h))
            .filter_map(|(h, eras)| {
                let only = *eras.first().filter(|_| eras.len() == 1)?;
                let first = other(only);
                (!lost[first as usize].contains(&h)).then_some((h, first))
            })
            .collect()
    }

    /// Which places are reachable with `have`, without collecting anything.
    pub(crate) fn seen(&self, have: &Have) -> Vec<bool> {
        self.seen_in(&[self.start()], &|_| true, have)
    }

    /// [`World::seen`] from the places `from`, never leaving the places
    /// `inside` keeps.
    pub fn seen_in(
        &self,
        from: &[usize],
        inside: &dyn Fn(usize) -> bool,
        have: &Have,
    ) -> Vec<bool> {
        let mut seen = vec![false; self.places.len()];
        from.iter().for_each(|&f| seen[f] = true);
        self.grow(&mut seen, have, inside, &[]);
        seen
    }

    /// The places `inside` keeps in `era` that a way in from a place it
    /// doesn't keep lands at, among the edges `from_ok` takes by their
    /// (from, to): where `logic sample` enters an area.
    pub fn arrivals(
        &self,
        era: Era,
        inside: &dyn Fn(usize) -> bool,
        from_ok: &dyn Fn(usize, usize) -> bool,
    ) -> Vec<usize> {
        let mut out: Vec<usize> = (self.edges.iter())
            .filter(|e| e.from.is_some_and(|f| !inside(f) && from_ok(f, e.to)))
            .filter(|e| inside(e.to) && self.places[e.to].1 == era)
            .map(|e| e.to)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every place reachable with `have`, without collecting anything.
    pub fn reach(&self, have: &Have) -> BTreeSet<&Place> {
        let reached = self.places.iter().zip(self.seen(have)).filter(|(_, s)| *s);
        reached.map(|(p, _)| p).collect()
    }

    /// Whether only a child (`Some(true)`) or only an adult can get the
    /// check at `hash`: the eras of its copies whose rule anything could
    /// meet there. `None` when both can, or logic can't tell.
    pub fn only_child(&self, hash: u64) -> Option<bool> {
        let eras = self.eras(hash, Need::possible)?;
        match eras.len() {
            1 => eras.first().map(|e| *e == Era::Child),
            _ => None,
        }
    }

    /// Whether logic has the check at `hash` but no item or flag gets
    /// Link to it at either age, like a child's copy that needs the Iron
    /// Boots.
    pub fn never(&self, hash: u64) -> bool {
        self.eras(hash, Need::ever)
            .is_some_and(|eras| eras.is_empty())
    }

    /// The eras whose copy of the check at `hash` has a rule `could`
    /// meet. `None` when logic has no copy of it.
    fn eras(&self, hash: u64, could: fn(&Need, Era) -> bool) -> Option<BTreeSet<Era>> {
        let mut copies = (self.locations.iter())
            .filter(|l| l.hash == hash)
            .map(|l| (l, self.places[l.place].1))
            .peekable();
        copies.peek()?;
        Some(
            copies
                .filter(|(l, era)| could(&l.need, *era))
                .map(|(_, era)| era)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks;
    use crate::known::map;

    #[test]
    fn a_room_flag_is_held_once_its_room_is_reached() {
        let place: Place = (map::INSIDE_THE_DEKU_TREE.get().to_owned(), Era::Child);
        let flag = "#1a2b3c4d";
        let world = World {
            places: vec![place],
            edges: vec![],
            vias: vec![],
            moved: HashSet::new(),
            starts: Default::default(),
            locations: vec![Location {
                hash: 1,
                place: 0,
                need: Need::Flag(flag.into()),
            }],
            sources: vec![Source {
                name: "Fake Room Unlocked".into(),
                places: vec![0],
                item: flag.into(),
                gives: Gives::Flag,
                need: Need::Always,
                words: None,
            }],
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
        };
        let play = world.play(&Have::default(), &HashMap::new());
        assert!(play.reached.contains(&1));
        assert!(play.have.flags().contains(flag) && play.have.items.is_empty());
        assert_eq!(play.rounds.len(), 2, "the flag first, then the check");
    }

    /// A child hill, its adult copy behind a flag, an adult cave open to
    /// all, and a child nook behind the flag too. Check 1 is in the adult
    /// hill, 2 in the cave, 3 in both the adult hill and the nook. The
    /// flag's sources are at `flag_at`.
    fn hill(flag_at: &[usize]) -> World {
        let flag = "#0f0f0f0f";
        let place = |name: &str, era| (name.to_owned(), era);
        let edge = |to, need| Edge {
            from: Some(0),
            to,
            need,
            words: None,
        };
        let at = |hash, place| Location {
            hash,
            place,
            need: Need::Always,
        };
        World {
            places: vec![
                place("FakeHill_Child", Era::Child),
                place("FakeHill_Adult", Era::Adult),
                place("FakeCave_Adult", Era::Adult),
                place("FakeNook_Child", Era::Child),
            ],
            edges: vec![
                edge(1, Need::Flag(flag.into())),
                edge(2, Need::Always),
                edge(3, Need::Flag(flag.into())),
            ],
            vias: vec![],
            moved: HashSet::new(),
            starts: Default::default(),
            locations: vec![at(1, 1), at(2, 2), at(3, 1), at(3, 3)],
            sources: (flag_at.iter())
                .map(|&p| Source {
                    name: "Fake Flag".into(),
                    places: vec![p],
                    item: flag.into(),
                    gives: Gives::Flag,
                    need: Need::Always,
                    words: None,
                })
                .collect(),
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 0,
        }
    }

    /// A vale's two child places and its adult map, and a hill beside it
    /// in each era. The hill's ways in land on the vale's floor, a warp
    /// lands on its ledge, and the ledge is a climb from the floor.
    fn vale() -> World {
        let place = |name: &str, era| (name.to_owned(), era);
        let edge = |from, to| Edge {
            from,
            to,
            need: Need::Always,
            words: None,
        };
        World {
            places: vec![
                place("FakeVale_Child", Era::Child),
                place("FakeVale_Child#fake-ledge", Era::Child),
                place("FakeHill_Child", Era::Child),
                place("FakeVale_Adult", Era::Adult),
                place("FakeHill_Adult", Era::Adult),
            ],
            edges: vec![
                edge(Some(2), 0),
                edge(Some(0), 2),
                edge(Some(0), 1),
                edge(None, 1),
                edge(Some(4), 3),
            ],
            vias: vec![],
            moved: HashSet::new(),
            starts: Default::default(),
            locations: vec![(1, 1), (2, 2), (3, 3)]
                .into_iter()
                .map(|(hash, place)| Location {
                    hash,
                    place,
                    need: Need::Always,
                })
                .collect(),
            sources: vec![],
            obstacles: BTreeMap::new(),
            goal: vec![],
            start: 2,
        }
    }

    #[test]
    fn an_area_is_entered_where_ways_in_from_outside_land() {
        let world = vale();
        let inside = |p: usize| super::super::regions::area(&world.places[p].0) == "fake-vale";
        assert_eq!(
            world.arrivals(Era::Child, &inside, &|_, _| true),
            vec![0],
            "not the warp's ledge"
        );
        assert_eq!(world.arrivals(Era::Adult, &inside, &|_, _| true), vec![3]);
        let play = world.play_in(
            &[0, 3],
            &inside,
            &|_| true,
            &Have::default(),
            &HashMap::new(),
        );
        assert_eq!(
            play.reached,
            HashSet::from([1, 3]),
            "both eras, never the hill"
        );
    }

    #[test]
    fn an_adult_check_past_a_child_flag_needs_the_child_first() {
        let world = hill(&[0]);
        let play = world.play(&Have::default(), &HashMap::new());
        assert!([1, 2, 3].iter().all(|h| play.reached.contains(h)));
        let firsts = world.firsts(&Have::default(), &play.reached);
        assert_eq!(firsts, HashMap::from([(1, Era::Child)]));
    }

    #[test]
    fn a_flag_an_adult_can_set_too_needs_no_child_first() {
        let world = hill(&[0, 2]);
        let play = world.play(&Have::default(), &HashMap::new());
        assert!(world.firsts(&Have::default(), &play.reached).is_empty());
        let none = world.firsts(&Have::default(), &HashSet::new());
        assert!(none.is_empty(), "only reached checks");
    }

    #[test]
    fn a_check_only_one_age_can_get_names_that_age() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = super::super::tests::world(&romfs, &[]);
        // The Water Temple's fourth small key chest, underwater: Iron Boots.
        assert_eq!(world.only_child(3693930347660122883), Some(false));
        assert_eq!(world.only_child(1), None, "no such check");
    }

    #[test]
    fn a_check_no_age_can_get_is_never() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = crate::rules::Book::load().unwrap();
        let new_game = crate::settings::NewGame {
            crates: true,
            ..Default::default()
        };
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        // Hyrule Field's grotto pond crates: the child's copy needs the
        // Iron Boots, the adult's gets them.
        assert!(world.never(13505816572168486267));
        assert!(!world.never(13942975907881711341));
        assert!(!world.never(1), "no such check");
    }

    /// The Gerudo Card opens the Training Ground, the Wasteland gate and
    /// the horseback archery, whatever else Link holds. Requiem stays out,
    /// since it reaches the Wasteland from the Colossus end.
    #[test]
    fn the_gerudo_card_locks_the_training_ground_wasteland_and_archery() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = super::super::tests::world(&romfs, &[]);
        let new_game = crate::settings::NewGame::default();
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let id = |w| crate::rules::vocab::id(w).unwrap();
        let (card, requiem) = (id("item:gerudo-card"), id("item:requiem-of-spirit"));
        let mut have = crate::fill::everything(&crate::fill::start(&new_game), pool);
        have.items.remove(&requiem);
        // The archery is a gift, dealt only with the gifts shuffled.
        let gifts = super::super::tests::world(&romfs, &[crate::settings::NPC_GIFTS]);
        let opens = |have: &Have| {
            let kept = |s: &Source| s.item != card && s.item != requiem;
            let from = [world.start()];
            let play = world.play_in(&from, &|_| true, &kept, have, &HashMap::new());
            let seen = world.seen(&play.have);
            let inside = |m: &Name| {
                (world.places.iter().zip(&seen))
                    .any(|(p, &seen)| seen && p.0.split('#').next() == Some(m.get()))
            };
            let archery = [9443244066451772166, 14512106089570646515];
            let rides = (gifts.locations.iter())
                .filter(|l| archery.contains(&l.hash))
                .all(|l| l.need.met(&play.have, Era::Adult));
            (
                inside(map::GERUDO_TRAINING_GROUND),
                inside(map::HOUNTED_WASTELAND_ADULT),
                rides,
            )
        };
        assert_eq!(opens(&have), (false, false, false));
        // The Card comes from the carpenters' source, not a check.
        have.add(&card);
        assert_eq!(opens(&have), (true, true, true));
    }

    /// Reverse Mirage Desert opens the Wasteland from the Colossus end. With
    /// no Gerudo Card the fortress's gate stays shut, so an adult who warps
    /// in by Requiem gets the desert's chest only with the setting on.
    #[test]
    fn reverse_mirage_desert_opens_the_wasteland_from_the_colossus() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        const DESERT_CHEST: u64 = 8825521833684392638;
        let new_game = crate::settings::NewGame::default();
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let id = |w| crate::rules::vocab::id(w).unwrap();
        let card = id("item:gerudo-card");
        let mut have = crate::fill::everything(&crate::fill::start(&new_game), pool);
        have.items.remove(&card);
        // With songs off, Sheik teaches it at the Colossus itself.
        have.add(&id("item:requiem-of-spirit"));
        let gets = |on: &[&str]| {
            let world = super::super::tests::world(&romfs, on);
            let kept = |s: &Source| s.item != card;
            let from = [world.start()];
            let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
            let seen = world.seen(&play.have);
            (world.locations.iter()).any(|l| {
                let era = world.places[l.place].1;
                l.hash == DESERT_CHEST && seen[l.place] && l.need.met(&play.have, era)
            })
        };
        assert!(!gets(&[]), "only from the fortress's side");
        assert!(gets(&[crate::settings::TRICK_REVERSE_MIRAGE_DESERT]));
    }

    /// Blue Fire Arrows: with every bottle gone, ice arrows thaw King Zora
    /// and the Ice Cavern's red ice in logic, only with the setting on. The
    /// frozen Zora shop's ice is blue and nothing melts it, so its shelves
    /// wait for Morpha whatever Link holds.
    #[test]
    fn ice_arrows_open_what_red_ice_holds_and_never_the_frozen_shop() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        const KING_ZORA: u64 = 1482054428421877865;
        const SHELF: u64 = 7406968007557772004;
        let game = |arrows: &[&str]| crate::settings::NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            on: (arrows.iter().chain(&[crate::settings::NPC_GIFTS]))
                .map(|s| s.to_string())
                .collect(),
            ..Default::default()
        };
        let checks = checks::dealt(&romfs, &game(&[])).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let book = crate::rules::Book::load().unwrap();
        let morpha = crate::rules::vocab::id("beat:morpha").unwrap();
        let held = crate::fill::everything(&crate::fill::start(&game(&[])), pool);
        // The checks an adult in the frozen domain gets holding everything
        // but the bottles and Morpha's defeat, unless told he has them.
        let gets = |arrows: &[&str], bottles: bool, thawed: bool| -> BTreeSet<u64> {
            let left =
                |i: &str| (thawed || i != morpha) && (bottles || !crate::bottles::is_bottle(i));
            let mut have = held.clone();
            have.items.retain(|i, _| left(i));
            if thawed {
                have.add(&morpha);
            }
            let ctx = crate::rules::Ctx::new(&game(arrows));
            let world = World::build(&romfs, &book, &ctx, &checks).unwrap();
            let kept = |s: &Source| left(&s.item);
            let (frozen, adult) = (map::ZORA_DOMAIN_ADULT.get(), Era::Adult);
            let from = (world.places.iter()).position(|p| p.0 == frozen && p.1 == adult);
            let from = [from.unwrap()];
            let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
            let mut seen = vec![false; world.places.len()];
            seen[from[0]] = true;
            world.grow(&mut seen, &play.have, &|_| true, &[]);
            let got = (world.locations.iter()).filter(|l| {
                let era = world.places[l.place].1;
                era == Era::Adult && seen[l.place] && l.need.met(&play.have, era)
            });
            got.map(|l| l.hash).collect()
        };
        let arrows = [crate::settings::BLUE_FIRE_ARROWS];
        let (off, on) = (gets(&[], false, false), gets(&arrows, false, false));
        let bottle = gets(&[], true, false);
        assert!(!off.contains(&KING_ZORA), "off is vanilla");
        assert!(on.contains(&KING_ZORA));
        let opened: Vec<_> = on.difference(&off).collect();
        assert!(opened.len() > 1, "the Ice Cavern's too: {opened:?}");
        assert!(on.is_subset(&bottle), "no more than a bottle opens");
        for (with, got) in [("arrows", &on), ("a bottle", &bottle)] {
            assert!(!got.contains(&SHELF), "{with} on the shop's ice");
        }
        assert!(
            gets(&[], false, true).contains(&SHELF),
            "Morpha's fall opens it"
        );
    }

    /// The Boss Rush's rest room chests: shut until Zelda is met and Sheik
    /// has taught the Prelude, then each opens with its rush's monument,
    /// the Spiritual Stones' after Barinade and the Five Sages' after the
    /// five adult bosses. The Hero of Time's two never do.
    #[test]
    fn each_boss_rush_chest_opens_with_its_rush() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = super::super::tests::world(&romfs, &[crate::settings::BOSS_RUSH_CHESTS]);
        let new_game = crate::settings::NewGame::default();
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let id = |w: &str| crate::rules::vocab::id(w).unwrap();
        let held = crate::fill::everything(&crate::fill::start(&new_game), pool);
        let chests: [u64; 10] = [
            7589985979641292928,
            7234638808238324101,
            15858708076894317041,
            4529748032854378492,
            566103236844767323,
            3522439980243161940,
            7346745174625046398,
            7458365564915336038,
            2854211238375368215,
            9947351236862205040,
        ];
        let words = ["event:prelude-scene", "beat:barinade", "beat:phantom-ganon"];
        let words = words.iter().chain(&["beat:volvagia", "beat:morpha"]);
        let words: Vec<String> = (words.chain(&["beat:bongo-bongo", "beat:twinrova"]))
            .map(|w| id(w))
            .collect();
        // Which chests Link gets holding everything but `words`, plus `with`.
        let open = |with: &[&str]| {
            let mut have = held.clone();
            have.items.retain(|i, _| !words.contains(i));
            with.iter().for_each(|w| have.add(&id(w)));
            let kept = |s: &Source| !words.contains(&s.item);
            let from = [world.start()];
            let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
            let seen = world.seen(&play.have);
            (1..=chests.len())
                .filter(|&n| {
                    (world.locations.iter()).any(|l| {
                        let era = world.places[l.place].1;
                        l.hash == chests[n - 1] && seen[l.place] && l.need.met(&play.have, era)
                    })
                })
                .collect::<Vec<_>>()
        };
        let sages = [
            "beat:phantom-ganon",
            "beat:volvagia",
            "beat:morpha",
            "beat:bongo-bongo",
            "beat:twinrova",
        ];
        let every: Vec<&str> = sages.iter().copied().chain(["beat:barinade"]).collect();
        assert_eq!(open(&every), Vec::<usize>::new(), "before the Prelude");
        assert_eq!(open(&["event:prelude-scene"]), Vec::<usize>::new());
        let stones = ["event:prelude-scene", "beat:barinade"];
        assert_eq!(open(&stones), [1, 2, 3]);
        let five: Vec<&str> = sages
            .iter()
            .copied()
            .chain(["event:prelude-scene"])
            .collect();
        assert_eq!(open(&five), [4, 5, 6, 7, 8]);
        let all: Vec<&str> = every.into_iter().chain(["event:prelude-scene"]).collect();
        assert_eq!(open(&all), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    /// A Spiritual Stone or a dungeon medallion waits for its boss: its
    /// room's door asks nothing, so walking in mustn't give it (#1391).
    /// The Light Medallion is Rauru's, with no boss.
    #[test]
    fn each_dungeon_reward_waits_for_its_boss() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let world = super::super::tests::world(&romfs, &[]);
        let new_game = crate::settings::NewGame::default();
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let have = crate::fill::everything(&crate::fill::start(&new_game), pool);
        let beat = crate::rules::vocab::id("beat:gohma").unwrap();
        let beat = beat.trim_end_matches(crate::known::field::GOHMA.get());
        let mut have = have;
        have.items.retain(|i, _| !i.starts_with(beat));
        let kept = |s: &Source| !s.item.starts_with(beat);
        let from = [world.start()];
        let play = world.play_in(&from, &|_| true, &kept, &have, &HashMap::new());
        use crate::known::item::*;
        let rewards = [
            STONE_FOREST,
            STONE_FIRE,
            STONE_WATER,
            MEDAL_FOREST,
            MEDAL_FIRE,
        ];
        let rewards = rewards
            .iter()
            .chain(&[MEDAL_WATER, MEDAL_SHADOW, MEDAL_SPIRIT]);
        let held: Vec<&str> = (rewards.map(|r| r.get()))
            .filter(|r| play.have.items.contains_key(*r))
            .collect();
        assert_eq!(held, Vec::<&str>::new(), "given with no boss beaten");
    }

    /// A child start with the Door of Time closed reaches no adult map
    /// before the moat scene, even holding every item: an adult map's
    /// checks, however open in their map, wait for the door (#1400). The
    /// moat scene counts the beaten bosses, not the stones held, so
    /// Spiritual Stones dealt to adult checks never hold the door shut.
    #[test]
    fn a_closed_door_keeps_a_child_start_out_of_every_adult_map() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        use crate::settings::*;
        let picks = [
            (DOOR_OF_TIME, "closed".into()),
            (STARTING_AGE, "child".into()),
            (DUNGEON_REWARDS, true.into()),
            (MASTER_SWORD, true.into()),
            (ADULT_JABU, "always".into()),
            (crate::presets::ADULT_DEKU_TREE, true.into()),
            (crate::presets::JABU_OPEN, true.into()),
        ];
        let picks = picks.map(|(id, value): (&str, serde_json::Value)| (id.to_owned(), value));
        let settings = favorites::randomizer_and(Settings::from(picks));
        let new_game = NewGame::from_settings(&settings, &[]).unwrap();
        let book = crate::rules::Book::load().unwrap();
        let checks = checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let pool = checks.iter().map(crate::keys::held);
        let all = crate::fill::everything(&crate::fill::start(&new_game), pool);
        let moat = crate::rules::vocab::id("event:moat-scene").unwrap();
        let adult_maps = |moat_played: bool| {
            let kept = |s: &Source| moat_played || s.item != moat;
            let from = [world.start()];
            let play = world.play_in(&from, &|_| true, &kept, &all, &HashMap::new());
            let seen = world.seen(&play.have);
            (world.places.iter().zip(seen))
                .filter(|(p, s)| *s && p.1 == Era::Adult)
                .map(|(p, _)| p.0.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(adult_maps(false), Vec::<String>::new());
        assert!(!adult_maps(true).is_empty(), "the door opens after it");
    }
}
