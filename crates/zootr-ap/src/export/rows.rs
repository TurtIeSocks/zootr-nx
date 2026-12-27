//! The world's rows: each place's exits and spots as rules, and each
//! check's or event's row, read off every seed.

use std::cell::OnceCell;

use zootr_ids::settings::{Hunt, WinCondition};
use zootr_logic::logic::scope::Inside;
use zootr_seed::hints::area;
use zootr_seed::ledger::dealt_and_listed;
use zootr_seed::map::pins::bare;

use super::*;

static ALWAYS: Need = Need::Always;

/// What the world's rows read: the base's world, what any seed reaches,
/// the names, and the variants the rows' settings pick out.
pub(super) struct Ctx<'a> {
    pub(super) w: &'a World,
    pub(super) reach: &'a Everything,
    pub(super) names: &'a Namer,
    pub(super) domains: &'a [Domain],
    pub(super) variants: &'a [Variant],
    /// Each check's pause-map area, by hash, for the barren hints.
    pub(super) areas: &'a HashMap<u64, String>,
}

/// Each check's pause-map area, by hash.
pub(super) fn areas(romfs: &Romfs) -> Result<HashMap<u64, String>> {
    area::of_spots(romfs, &bare(&dealt_and_listed(romfs)?))
}

impl Ctx<'_> {
    pub(super) fn era(&self, i: usize) -> Era {
        self.w.places[i].1
    }

    /// The word for the area check `hash` is in.
    fn area(&self, hash: u64) -> Result<String> {
        let area = self.areas.get(&hash);
        Ok(area::word(
            area.with_context(|| format!("no area for check {hash}"))?,
        ))
    }

    /// Where something is: each place it's at, any of its needs there.
    pub(super) fn at<'n>(
        &self,
        rules: &mut Rules<'n>,
        spots: Vec<(usize, &'n Need)>,
    ) -> Vec<(usize, Arc<Spot>)> {
        let mut by_place: BTreeMap<usize, Vec<&Need>> = BTreeMap::new();
        let reached = spots
            .into_iter()
            .filter(|(p, _)| self.reach.places.contains(p));
        for (place, need) in reached {
            by_place.entry(place).or_default().push(need);
        }
        let spots = by_place
            .into_iter()
            .map(|(place, needs)| (place, rules.spot(needs, self.era(place))));
        spots.collect()
    }

    /// One spot per place, false ones left out.
    pub(super) fn spots(&self, at: impl IntoIterator<Item = (usize, Value)>) -> Vec<Value> {
        let mut by_place: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        for (place, rule) in at {
            by_place.entry(place).or_default().push(rule);
        }
        let spots = by_place
            .into_iter()
            .map(|(place, rules)| (place, any(rules)));
        let spots = spots.filter(|(_, rule)| *rule != Value::Bool(false));
        let names = self.names;
        let spots = spots.map(|(place, rule)| json!({ "place": names.place(place), "rule": rule }));
        spots.collect()
    }

    /// Every place any seed reaches by name, and a hub per age.
    pub(super) fn places(&self) -> Result<Vec<String>> {
        let mut places: Vec<String> = (self.reach.places.iter())
            .map(|i| self.names.place(*i))
            .collect();
        places.extend([Namer::hub(Era::Child), Namer::hub(Era::Adult)]);
        places.push(namer::OPENING.into());
        let mut seen = BTreeSet::new();
        if let Some(twice) = places.iter().find(|p| !seen.insert(*p)) {
            bail!("two places share the name {twice}");
        }
        Ok(places)
    }

    /// One exit per pair of places, any of the edges between them, less
    /// the edges `own` (by index), which the world makes itself, and with
    /// the edges `added` under the settings beside each.
    pub(super) fn exits(
        &self,
        rules: &mut Rules,
        own: &BTreeSet<usize>,
        added: &[(Edge, Value)],
    ) -> Vec<Value> {
        let (names, places) = (self.names, &self.reach.places);
        let mut pairs: BTreeMap<(String, String), Vec<Value>> = BTreeMap::new();
        let edges = (self.w.edges.iter().enumerate())
            .filter(|(i, _)| !own.contains(i))
            .map(|(_, e)| (e, None))
            .chain(added.iter().map(|(e, when)| (e, Some(when))))
            .filter(|(e, _)| places.contains(&e.to) && e.from.is_none_or(|f| places.contains(&f)));
        for (e, when) in edges {
            let (from, era) = match e.from {
                Some(f) => (names.place(f), self.era(f)),
                None => (Namer::hub(self.era(e.to)), self.era(e.to)),
            };
            let rule = rules.rule(&e.need, era);
            let rule = match when {
                Some(when) => all(vec![when.clone(), rule]),
                None => rule,
            };
            pairs
                .entry((from, names.place(e.to)))
                .or_default()
                .push(rule);
        }
        for &i in places {
            let pair = (names.place(i), Namer::hub(self.era(i)));
            pairs.entry(pair).or_default().push(true.into());
        }
        let exits = pairs
            .into_iter()
            .map(|((from, to), rules)| (from, to, any(rules)));
        (exits.filter(|(.., rule)| *rule != Value::Bool(false)))
            .map(|(from, to, rule)| json!({ "from": from, "to": to, "rule": rule }))
            .collect()
    }

    /// The check rows and event rows, each as some seeds hold it, keyed so
    /// the seeds' copies meet.
    pub(super) fn rows<'n>(
        &self,
        rules: &mut Rules<'n>,
        seeds: &[&'n Seed],
        pooled: &BTreeSet<ItemName>,
        ids: &mut Ids,
    ) -> Result<(BTreeMap<u64, Row>, BTreeMap<String, Row>)> {
        let (reach, names) = (self.reach, self.names);
        let mut checks: BTreeMap<u64, Row> = BTreeMap::new();
        let mut events: BTreeMap<String, Row> = BTreeMap::new();
        // Where each check is, dealt or not. One option deals a boss's
        // reward and another opens his room to the other age, and no seed
        // here has both.
        let mut placed: BTreeMap<u64, Spots> = BTreeMap::new();
        for (n, seed) in seeds.iter().enumerate() {
            let held = (n, seeds.len());
            // The dungeon each of its checks is inside, read once a seed
            // and only where it adds a row.
            let inside = OnceCell::new();
            let mut by_hash: BTreeMap<u64, Vec<(usize, &Need)>> = BTreeMap::new();
            for l in seed.world.locations.iter().chain(&seed.undealt) {
                by_hash.entry(l.hash).or_default().push((l.place, &l.need));
            }
            for (hash, found) in by_hash {
                // The opening gives a pocketed check, wherever Link starts.
                let at = match seed.world.starts.pocket.contains(&hash) {
                    true => vec![(names.opening(), rules.spot(vec![&ALWAYS], Era::Child))],
                    false => self.at(rules, found),
                };
                placed.entry(hash).or_default().add(held, at);
                if seed.dealt.kept.contains_key(&hash) {
                    if reach.checks.contains(&hash) {
                        let name = vanilla(hash);
                        let row = || Ok(json!({ "name": vanilla(hash), "area": self.area(hash)? }));
                        Row::add(&mut events, name, held, row)?;
                    }
                    continue;
                }
                if !seed.dealt.free.contains(&hash) {
                    continue;
                }
                let row = || -> Result<Value> {
                    let check = (seed.dealt.checks.iter().find(|c| c.hash == hash))
                        .with_context(|| format!("no check {hash}"))?;
                    // What a check's holder may not give, by its name in
                    // each form, since a row holds for both. Where the maps-compasses
                    // pick lets a copy land is the world's, from `dungeon`.
                    let mut forbid = BTreeSet::new();
                    for actor in pooled.iter().filter(|a| !allowed(check, a)) {
                        for form in [true, false] {
                            forbid.insert(names.item_in(actor, Some(form))?);
                        }
                        forbid.extend(names::ring_name(actor));
                        forbid.extend(names::pack_name(actor));
                    }
                    let mut row = json!({
                        "id": ids.location(hash),
                        "hash": hash.to_string(),
                        "name": names.location(hash)?,
                        "area": self.area(hash)?,
                        "unprovable": !reach.checks.contains(&hash),
                        "forbid": forbid,
                    });
                    let inside = inside.get_or_init(|| Inside::of(&seed.world, &seed.dealt.checks));
                    if let Some(dungeon) = inside.dungeon(hash) {
                        row["dungeon"] = zootr_ids::areas::area(&dungeon.area())?.into();
                    }
                    Ok(row)
                };
                Row::add(&mut checks, hash, held, row)?;
            }
            // A flag each age's map sets is one event, set at either's spots.
            let mut by_name: BTreeMap<&str, Vec<(usize, &Need)>> = BTreeMap::new();
            let sources = seed.world.sources.iter();
            for s in sources.filter(|s| reach.sources.contains(&s.name)) {
                let spots = s.places.iter().map(|&p| (p, &s.need));
                by_name.entry(&s.name).or_default().extend(spots);
            }
            for (name, spots) in by_name {
                let at = self.at(rules, spots);
                let row = || Ok(json!({ "name": name }));
                Row::add(&mut events, name.to_owned(), held, row)?.add(held, at);
            }
        }
        for (hash, spots) in placed {
            if let Some(event) = events.get_mut(&vanilla(hash)) {
                event.spots = spots.clone();
            }
            if let Some(check) = checks.get_mut(&hash) {
                check.spots = spots;
            }
        }
        Ok((checks, events))
    }

    /// The event that beats the seed at each win condition: Ganon's at the
    /// base's goal, and a hunt's as Link holds the pieces the player asks
    /// for, wherever he stands.
    pub(super) fn wins<'n>(&self, rules: &mut Rules<'n>, seeds: &[&'n Seed]) -> Result<[Value; 2]> {
        // The base's own seed is the first.
        let base = &seeds[0].world.goal;
        let ganon = self.at(rules, base.iter().map(|(p, need)| (*p, need)).collect());
        let ganon = self.spots(ganon.iter().map(|(p, spot)| (*p, spot.rule.clone())));
        let hunt = (seeds.iter().find(|s| s.dealt.new_game.hunt.is_some()))
            .context("no seed hunts the Triforce")?;
        let [(_, pieces)] = hunt.world.goal.as_slice() else {
            bail!("a hunt is won in {} places", hunt.world.goal.len());
        };
        let mut pieces = rules.rule(pieces, Era::Child);
        ensure!(
            pieces["count"] == json!(Hunt::NEEDED),
            "a hunt's win isn't its pieces: {pieces}"
        );
        pieces["count"] = json!(Setting::TriforcePiecesNeeded);
        let pieces = self.spots([(self.names.opening(), pieces)]);
        let won = |win: WinCondition, at: Vec<Value>| {
            let when = json!({ "setting": win.at().word() });
            json!({ "name": VICTORY, "when": when, "at": at })
        };
        Ok([
            won(WinCondition::DefeatGanon, ganon),
            won(WinCondition::TriforceHunt, pieces),
        ])
    }

    /// The settings a row holds in, or none when it always does. Held twice
    /// is an error: two of its options would each deal it.
    fn when(&self, seeds: &[i64], what: &Value) -> Result<Option<Value>> {
        match self.steps(seeds).as_slice() {
            [(1, rule)] => Ok(limit(rule)),
            other => bail!("{what} isn't held once: {other:?}"),
        }
    }

    /// The settings a spot holds in, or none when it always does. Two
    /// options may each put a check there, as an adult start and an open
    /// Door of Time both leave Rauru's to the opening.
    fn spot_when(&self, seeds: &[i64], what: &Value) -> Result<Option<Value>> {
        let steps = self.steps(seeds);
        let first = steps.first();
        let (_, rule) = first.with_context(|| format!("{what} is in no settings"))?;
        Ok(limit(rule))
    }

    fn steps(&self, seeds: &[i64]) -> Vec<(u32, Value)> {
        let counts = Counts {
            base: seeds[0],
            by_variant: &seeds[1..],
        };
        steps(self.domains, self.variants, &counts)
    }

    /// `rows` as the world writes them, each with the settings it and its
    /// spots hold in. Each row reads alone, so they're read at once.
    pub(super) fn json_rows(&self, rows: Vec<Row>) -> Result<Vec<Value>> {
        let json = |row: &Row| -> Result<Value> {
            let mut value = row.value.clone();
            if let Some(w) = self.when(&row.seeds, &value)? {
                value["when"] = w;
            }
            // A spot only some seeds hold, as a check Met Zelda puts at the
            // start, holds in their settings.
            let mut at = Vec::new();
            for ((place, _), (rule, seeds)) in &row.spots.at {
                let when = match *seeds == row.spots.seeds {
                    true => None,
                    false => self.spot_when(seeds, rule)?,
                };
                let rule = match when {
                    Some(w) => all(vec![w, rule.clone()]),
                    None => rule.clone(),
                };
                at.push((*place, rule));
            }
            value["at"] = self.spots(at).into();
            Ok(value)
        };
        par_map(&rows, json).into_iter().collect()
    }
}

/// `rule`, or none when it always holds.
fn limit(rule: &Value) -> Option<Value> {
    (*rule != Value::Bool(true)).then(|| rule.clone())
}

/// A row of the export as the seeds hold it: how many of the seeds, in
/// order (the base first), hold it, the first one's copy less where it
/// is, and where it is.
pub(super) struct Row {
    seeds: Vec<i64>,
    value: Value,
    spots: Spots,
}

/// Where a row is: the seeds that have it anywhere, and each spot (place
/// and rule, by the rule's text) with the seeds it's at there.
#[derive(Clone, Default)]
struct Spots {
    seeds: Vec<i64>,
    at: BTreeMap<(usize, Arc<str>), (Value, Vec<i64>)>,
}

impl Spots {
    /// Notes that seed `n` of `seeds` has it `at`.
    fn add(&mut self, (n, seeds): (usize, usize), at: Vec<(usize, Arc<Spot>)>) {
        self.seeds.resize(seeds, 0);
        self.seeds[n] += 1;
        for (place, spot) in at {
            let held = (self.at.entry((place, spot.text.clone())))
                .or_insert_with(|| (spot.rule.clone(), vec![0; seeds]));
            held.1[n] += 1;
        }
    }
}

impl Row {
    /// Notes that seed `n` of `seeds` holds the row under `key`, and gives
    /// its spots. The first seed to hold it writes it, with `value`: a row
    /// is read from its key and what every seed shares, so each would
    /// write the same.
    fn add<K: Ord>(
        rows: &mut BTreeMap<K, Row>,
        key: K,
        (n, seeds): (usize, usize),
        value: impl FnOnce() -> Result<Value>,
    ) -> Result<&mut Spots> {
        let row = match rows.entry(key) {
            Entry::Occupied(row) => row.into_mut(),
            Entry::Vacant(new) => new.insert(Row {
                seeds: vec![0; seeds],
                value: value()?,
                spots: Spots::default(),
            }),
        };
        row.seeds[n] += 1;
        Ok(&mut row.spots)
    }
}
