//! Each check's places in the world, and what it needs at each.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, bail, ensure};

use super::{Build, Location, Place, STUN_SCRUB, eras_of, places_of, start_of, switches};
use crate::checks::ItemCheck;
use crate::rules::{CheckEntry, Need};
use crate::settings::ScrubPrice;
use crate::tools::Tools;
use crate::world::node_of;
use crate::{gifts, keys, pickups, scrubs, shops, silver};

/// What a soft soil's Gold Skulltula waits on: bugs let into the soil.
const BUGS: &str = "bugs";

impl Build<'_> {
    /// The place of hand region `region` in `node`'s map: once its area is
    /// live, the part that stands for it.
    pub(super) fn in_region(&self, node: &str, region: &str) -> Result<String> {
        (self.rooms.region(node, region)).map_or_else(|| self.regions.check(node, region), Ok)
    }

    /// Every check at each of its places, with what it needs there. Fails
    /// on a check with no place, and on a rule naming a check none has.
    pub(super) fn locations(
        &self,
        checks: &[ItemCheck],
        tools: &mut Tools,
    ) -> Result<Vec<Location>> {
        let ctx = self.ctx;
        let pocket = gifts::pocket(&ctx.on);
        // Each obstacle's need, resolved once.
        let mut by_tool = HashMap::new();
        let mut locations = Vec::new();
        let mut seen = HashSet::new();
        for check in checks {
            if !seen.insert((check.hash, check.file.as_str())) {
                continue;
            }
            let rule = self.book.check(check.hash);
            let pocketed = pocket.contains(&check.hash);
            let presence = match &check.presence {
                // A soil's Gold Skulltula: its flag is the bugs let in.
                Some(p) if !p.negated && self.scan.bug_soils.contains(&p.flag) => {
                    self.resolve(BUGS)?
                }
                Some(p) if !p.negated => Need::Flag(p.flag.clone()),
                _ => Need::Always,
            };
            // A shelf sells only while its keeper stands there.
            let slot = self.shop_slots.iter().find(|s| s.hash() == check.hash);
            let presence = match slot.and_then(|s| s.gate.as_ref()) {
                Some(gate) => Need::All(vec![presence, self.book.keeper(&gate.flag, ctx)?]),
                None => presence,
            };
            // What Link pays there: a shop's price, a Great Fairy's offering
            // or a scrub's. Every scrub price fits the Kokiri Wallet, so the
            // dearest stands for the seed's.
            let rupees = match shops::is_shop(check) {
                true => Some(shops::price(ctx.seed, check.hash)),
                false => (shops::offering(check.hash))
                    .or_else(|| scrubs::of(check).map(|_| ScrubPrice::Ninety.rupees())),
            };
            let cost = match rupees {
                Some(r) => ctx.wallet(r)?,
                None => Need::Always,
            };
            for place in self.places_of_check(check, rule, pocketed)? {
                let need = self.need_at(check, rule, &place, tools, &mut by_tool)?;
                // The opening gives a pocketed check, whatever its scene needs.
                let need = match pocketed {
                    true => Need::Always,
                    false => Need::All(vec![presence.clone(), cost.clone(), need]),
                };
                locations.push(Location {
                    hash: check.hash,
                    place: self.at(&place.0, place.1)?,
                    need,
                });
            }
        }
        for (hash, entry) in self.book.checks() {
            ensure!(
                entry.optional
                    || seen.iter().any(|(h, _)| *h == hash)
                    || gifts::by_hash(hash).is_some(),
                "a rule names check {hash}, which no check has"
            );
        }
        Ok(locations)
    }

    /// Where `check` is: the start when `pocketed`, its room, the place
    /// its `rule` pins, its map, or the maps of the placements standing
    /// for it.
    fn places_of_check(
        &self,
        check: &ItemCheck,
        rule: Option<&CheckEntry>,
        pocketed: bool,
    ) -> Result<Vec<Place>> {
        let places = &self.scan.places;
        let mut where_: Vec<Place> = Vec::new();
        // A check its rule puts in a region of its map stands there.
        let region = |where_: Vec<Place>| match rule.and_then(|r| r.region.as_deref()) {
            Some(region) if !pocketed => (where_.into_iter())
                .map(|(node, era)| Ok((self.in_region(&node, region)?, era)))
                .collect::<Result<Vec<Place>>>(),
            _ => Ok(where_),
        };
        if pocketed {
            where_.push(start_of(self.ctx.age));
        } else if let rooms @ [_, ..] = &self.rooms.check(check.hash)[..] {
            for (room, node) in rooms {
                where_.extend(places_of(places, node, room));
            }
        } else if let Some((node, era)) = rule.and_then(|r| r.place.clone()) {
            where_.extend(
                self.pinned(&node, era)
                    .into_iter()
                    .map(|e| (node.clone(), e)),
            );
        } else if check.file.starts_with("Banc/") {
            let (node, eras) = node_of(&check.file);
            where_.extend(eras.into_iter().map(|e| (node.clone(), e)));
        } else {
            let scrub = scrubs::of(check).map(|s| s.placements.to_vec());
            let shop = || {
                let slot = self.shop_slots.iter().find(|s| s.hash() == check.hash);
                slot.map(|s| s.placements.clone())
            };
            let cow = || {
                let cow = self.cows.iter().find(|c| c.hash() == check.hash);
                cow.map(|c| c.placements.iter().map(|p| p.hash).collect())
            };
            for hash in scrub.or_else(shop).or_else(cow).into_iter().flatten() {
                for node in self.scan.nodes_of.get(&hash).into_iter().flatten() {
                    where_.extend(places_of(places, node, node));
                }
            }
        }
        if !pocketed
            && let Some(&era) = self
                .creation_ages
                .get(&check.file)
                .and_then(|ages| ages.get(&check.hash))
        {
            where_.retain(|p| p.1 == era);
        }
        if where_.is_empty() {
            bail!("check {} ({}) has no place", check.hash, check.holder);
        }
        region(where_)
    }

    /// What `check` needs at `place` beyond its presence and cost: its
    /// `rule`, else the place's obstacles and its gate, then its kind's
    /// word and its keys.
    fn need_at(
        &self,
        check: &ItemCheck,
        rule: Option<&CheckEntry>,
        place: &Place,
        tools: &mut Tools,
        by_tool: &mut HashMap<String, Need>,
    ) -> Result<Need> {
        let ctx = self.ctx;
        let need = match rule {
            Some(r) => self.book.need(&r.needs, ctx)?,
            None => {
                let obstacles = self.obstacles_at(place, by_tool)?;
                match self.gates.get(&check.hash) {
                    Some(gate) => {
                        let gate = self.resolve(&switches(gate, tools)?)?;
                        Need::All(vec![gate, obstacles])
                    }
                    None => obstacles,
                }
            }
        };
        // A room rule measured what hits a gold skulltula, which the
        // kind's blanket word would only narrow. It measures reaching a
        // boulder, a pot or a small rock, not breaking or lifting it, so
        // their words stand.
        let measured = rule.is_some_and(|r| r.room)
            && !pickups::seats::holds(check)
            && !pickups::lifted(check);
        let kind = match scrubs::of(check) {
            Some(_) => Some(STUN_SCRUB),
            None if measured => None,
            None => pickups::kind_of(check).and_then(|k| k.needs),
        };
        let need = match kind {
            Some(word) => Need::All(vec![need, self.resolve(word)?]),
            None => need,
        };
        let keys = [
            keys::dungeon_need(check, ctx),
            crate::carpenters::logic::check_need(self.book, ctx, check.hash, &check.item)?,
            silver::need_behind(|p| p.behind(check), ctx),
        ];
        Ok(match keys.into_iter().flatten().collect::<Vec<_>>() {
            keys if keys.is_empty() => need,
            keys => Need::All([vec![need], keys].concat()),
        })
    }

    /// What `place`'s obstacles need, each tool's need resolved once into
    /// `by_tool`. A map for one era drops the obstacles only the other era
    /// clears.
    fn obstacles_at(&self, place: &Place, by_tool: &mut HashMap<String, Need>) -> Result<Need> {
        let Some(tools) = self.scan.obstacles.get(&place.0) else {
            return Ok(Need::Always);
        };
        let one_era = eras_of(&self.scan.places, &place.0).len() == 1;
        let mut needs = Vec::new();
        for tool in tools.keys() {
            if !by_tool.contains_key(tool) {
                by_tool.insert(tool.clone(), self.resolve(tool)?);
            }
            let need = &by_tool[tool];
            if !(one_era && !need.possible(place.1)) {
                needs.push(need.clone());
            }
        }
        Ok(Need::All(needs))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::known::{item, map};
    use crate::logic::World;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::NewGame;
    use crate::settings::SilverRupees;
    use crate::silver::PUZZLES;
    use crate::world::Era;

    #[test]
    fn spirit_lobby_pots_need_only_their_own_age_in_the_lobby() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            pots: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        for (hash, era) in [
            (14639467075158265290, Era::Child),
            (17137051788597509779, Era::Adult),
            (103563951645462556, Era::Child),
            (3892291898975768871, Era::Adult),
            (16244368682301461195, Era::Child),
            (9856880919248647941, Era::Adult),
            (5871571106450718234, Era::Adult),
            (3030155917724115111, Era::Child),
        ] {
            let spots: Vec<_> = world.locations.iter().filter(|l| l.hash == hash).collect();
            assert_eq!(spots.len(), 1, "{hash}");
            let spot = spots[0];
            assert_eq!(
                world.places[spot.place],
                (map::SPIRIT_TEMPLE.to_string(), era)
            );
            assert!(
                spot.need.met(&Have::default(), era),
                "{} at {hash}",
                spot.need
            );
        }
    }

    /// A soft soil's Gold Skulltula shows once bugs dive into the soil,
    /// which takes a bottle: Kokiri Forest's, Lost Wood's two and Death
    /// Mountain Trail's.
    #[test]
    fn a_soil_s_gold_skulltula_waits_on_bugs() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            skulltulas: true,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let mut armed = Have::default();
        for weapon in [
            item::SWORD_KOKIRI,
            item::RANGE_SLING_SHOT,
            item::BOOMERANG,
            item::BOMB_BAG_SMALL,
            item::GAUNTLET_GORON,
        ] {
            armed.add(weapon);
        }
        let mut bugs = armed.clone();
        bugs.add(item::BOTTLE);
        for hash in [
            9623998892552467148,
            9333354743976439033,
            17796658857969527112,
            17425319789138387506,
        ] {
            let spot = (world.locations.iter())
                .find(|l| l.hash == hash)
                .unwrap_or_else(|| panic!("{hash}"));
            assert!(!spot.need.met(&armed, Era::Child), "{hash}: {}", spot.need);
            assert!(spot.need.met(&bugs, Era::Child), "{hash}: {}", spot.need);
        }
    }

    #[test]
    fn the_bombchu_shop_sells_once_king_dodongo_is_beaten() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            shop_slots: 8,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let book = Book::load().unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let slots = crate::shops::slots(&romfs).unwrap();
        let chu = slots.iter().filter(|s| s.shop == "Bombchu Shop");
        // Every wallet, so only the keeper stands in the way.
        let mut rich = Have::default();
        for wallet in [item::WALLET_MEDIUM, item::WALLET_LARGE] {
            rich.add(wallet);
        }
        let mut beaten = rich.clone();
        beaten.add(&crate::rules::vocab::id("beat:king-dodongo").unwrap());
        for slot in chu {
            let spot = (world.locations.iter())
                .find(|l| l.hash == slot.hash())
                .unwrap_or_else(|| panic!("{}", slot.hash()));
            assert!(!spot.need.met(&rich, Era::Child), "{}", slot.number);
            assert!(spot.need.met(&beaten, Era::Child), "{}", slot.number);
        }
    }

    /// A check behind a puzzle's door asks for its rupees once they move,
    /// and for nothing more while they lie in their room: Sheik in the Ice
    /// Cavern, by hash, and the Shadow Temple's Falling Spikes Room, by
    /// room.
    #[test]
    fn a_check_behind_a_puzzle_asks_for_its_rupees_once_they_move() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let asks = |mode: SilverRupees| {
            let new_game = NewGame {
                silver_rupees: mode,
                on: [crate::settings::NPC_GIFTS, crate::settings::SONGS]
                    .map(str::to_owned)
                    .into(),
                ..Default::default()
            };
            let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
            let need_of = |hash: u64| {
                let spot = world.locations.iter().find(|l| l.hash == hash);
                let mut items = BTreeSet::new();
                spot.unwrap_or_else(|| panic!("no {hash}"))
                    .need
                    .items(&mut items);
                items
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<BTreeSet<_>>()
            };
            let in_room = |p: &crate::silver::Puzzle| {
                let behind =
                    |c: &&crate::checks::ItemCheck| p.behind(c) && !p.checks.contains(&c.hash);
                checks.iter().find(behind).unwrap().hash
            };
            let (sheik, spikes) = (&PUZZLES[2], &PUZZLES[4]);
            (need_of(sheik.checks[0]), need_of(in_room(spikes)))
        };
        let (sheik, spikes) = asks(SilverRupees::Shuffled);
        assert!(sheik.contains(&crate::silver::rupee(3)), "{sheik:?}");
        assert!(spikes.contains(&crate::silver::rupee(5)), "{spikes:?}");
        let (sheik, spikes) = asks(SilverRupees::Vanilla);
        let any = |s: &BTreeSet<String>| s.iter().any(|i| crate::silver::is_copy(i));
        assert!(!any(&sheik) && !any(&spikes));
    }

    /// With songs vanilla, Sheik's Serenade of Water is a source, not a
    /// check, so the table's hash can't gate it: its rule asks for the Block
    /// Puzzle's rupees itself.
    #[test]
    fn the_vanilla_serenade_asks_for_the_block_puzzles_rupees() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let book = Book::load().unwrap();
        let new_game = NewGame {
            silver_rupees: SilverRupees::Shuffled,
            ..Default::default()
        };
        let checks = crate::checks::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, &book, &Ctx::new(&new_game), &checks).unwrap();
        let serenade = (world.sources.iter())
            .find(|s| s.name == "Serenade of Water")
            .expect("the Serenade is a source with songs vanilla");
        let mut items = BTreeSet::new();
        serenade.need.items(&mut items);
        assert!(
            items.contains(crate::silver::rupee(3).as_str()),
            "{items:?}"
        );
    }
}
