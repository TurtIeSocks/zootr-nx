//! Each check's places in the world, and what it needs at each.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};

use super::{Build, Location, Place, added, eras_of, places_of, start_of};
use crate::checks::ItemCheck;
use crate::holders::{gifts, scrubs, shops};
use crate::rules::{CheckEntry, Expr, Need, PartRule};
use crate::tools::Tools;
use crate::world::node_of;

impl Build<'_> {
    /// The place of hand region `region` in `node`'s map: the part that
    /// stands for it.
    pub(super) fn in_region(&self, node: &str, region: &str) -> Result<String> {
        (self.rooms.region(node, region))
            .with_context(|| format!("region {region} isn't in {node}'s map"))
    }

    /// Fails on a rule naming a check that isn't one of `checks`, unless a
    /// setting takes it out.
    pub(super) fn rules_have_checks(&self, checks: &[ItemCheck]) -> Result<()> {
        let dealt: HashSet<u64> = checks.iter().map(|c| c.hash).collect();
        for (hash, entry) in self.book.checks() {
            ensure!(
                entry.optional || dealt.contains(&hash) || gifts::by_hash(hash).is_some(),
                "a rule names check {hash}, which no check has"
            );
        }
        Ok(())
    }

    /// Every check at each of its places, with what it needs there. Fails
    /// on a check with no place.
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
            // A shelf sells only while its keeper stands there.
            let slot = shops::slot(self.shop_slots, check.hash);
            let presence = added::presence(check).map_or(Need::Always, |a| a.need);
            let presence = match added::keeper(self.book, ctx, slot)? {
                Some(keeper) => Need::All(vec![presence, keeper.need]),
                None => presence,
            };
            let cost = added::cost(ctx, check, slot)?.map_or(Need::Always, |a| a.need);
            for place in self.places_of_check(check, rule, pocketed)? {
                let need = self.need_at(check, rule, &place, tools, &mut by_tool)?;
                // The opening gives a pocketed check, whatever its scene needs.
                let need = match pocketed {
                    true => Need::Always,
                    false => Need::All(vec![presence.clone(), cost.clone(), need]),
                };
                if self.dropped(&place.0, &need, place.1) {
                    continue;
                }
                locations.push(Location {
                    hash: check.hash,
                    place: self.at(&place.0, place.1)?,
                    need,
                    words: (rule.filter(|_| !pocketed)).map(|r| self.rule_at(r, &place.0).clone()),
                });
            }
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
            where_.push(start_of(&self.ctx.spawns, self.ctx.age));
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
            where_.extend(eras.into_iter().map(|e| (node.to_string(), e)));
        } else {
            let scrub = scrubs::of(check).map(|s| s.hashes().collect::<Vec<_>>());
            let shop = || {
                let slot = shops::slot(self.shop_slots, check.hash);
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
            // At its part's copy's water level, where it has one.
            Some(r) => self
                .book
                .need(self.rule_at(r, &place.0), self.ctx_of(&place.0))?,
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
        let need = match added::kind(self.book, ctx, check, rule)? {
            Some(kind) => Need::All(vec![need, kind.need]),
            None => need,
        };
        let keys: Vec<Need> = (added::keys(self.book, ctx, check, Some((&self.rooms, place)))?
            .into_iter())
        .map(|a| a.need)
        .collect();
        Ok(match keys.is_empty() {
            true => need,
            false => Need::All([vec![need], keys].concat()),
        })
    }

    /// `rule` as the part `place` is a copy of has it.
    fn rule_at<'r>(&self, rule: &'r CheckEntry, place: &str) -> &'r Expr {
        let place = self.rooms.start_copy(place);
        let here = |p: &&PartRule| self.rooms.node(&p.node, p.part) == place;
        (rule.parts.iter().find(here)).map_or(&rule.needs, |p| &p.needs)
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

/// `rule` with each `switch:<actor>` swapped for what the actor's pack
/// says hits it, or `always`.
fn switches(rule: &str, tools: &mut Tools) -> Result<String> {
    let spaced = crate::lang::spaced(rule);
    let mut out = Vec::new();
    for word in spaced.split_whitespace() {
        out.push(match word.strip_prefix("switch:") {
            Some(actor) => match tools.of_actor(actor)? {
                Some(tool) => format!("({tool})"),
                None => "always".into(),
            },
            None => word.to_owned(),
        });
    }
    Ok(out.join(" "))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use oot_api::Check;

    use super::switches;
    use crate::holders::silver::PUZZLES;
    use crate::known::{ItemName, actor, item, map};
    use crate::logic::World;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{NewGame, Setting, SilverRupees, Words};
    use crate::tools::Tools;
    use crate::vocab::Beat;
    use crate::world::Era;

    #[test]
    fn spirit_lobby_pots_need_only_their_own_age_in_the_lobby() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of([Setting::Pots]),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let book = Book::built_in().unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        for (hash, era) in [
            (Check::SpiritTemple1FLobbyPot1.hash(), Era::Child),
            (Check::SpiritTemple1FLobbyPot2.hash(), Era::Adult),
            (Check::SpiritTemple1FLobbyPot3.hash(), Era::Child),
            (Check::SpiritTemple1FLobbyPot4.hash(), Era::Adult),
            (Check::SpiritTemple1FLobbyPot5.hash(), Era::Child),
            (Check::SpiritTemple1FLobbyPot6.hash(), Era::Adult),
            (Check::SpiritTemple1FLobbyPot7.hash(), Era::Adult),
            (Check::SpiritTemple1FLobbyPot8.hash(), Era::Child),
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

    /// The Gold Skulltula above the Deku Theater is in reach of the bean
    /// plant's leaf, and of a ledge that needs no bean.
    #[test]
    fn a_check_asks_for_the_rule_of_the_part_it_is_got_from() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            on: Words::of([Setting::GoldSkulltulas]),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let book = Book::built_in().unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let adult = map::LOST_WOOD_ADULT.get();
        let needs: BTreeSet<String> = (world.locations.iter())
            .filter(|l| l.hash == Check::LWGSAboveTheater.hash())
            .filter(|l| world.places[l.place].0.starts_with(adult))
            .map(|l| l.need.to_string())
            .collect();
        let bean = |n: &&String| n.contains("bean");
        assert_eq!(needs.len(), 2, "{needs:?}");
        assert_eq!(needs.iter().filter(bean).count(), 1, "{needs:?}");
    }

    #[test]
    fn the_bombchu_shop_sells_once_king_dodongo_is_beaten() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let book = Book::built_in().unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let slots = crate::holders::shops::slots(&romfs).unwrap();
        let chu = slots.iter().filter(|s| s.shop == "Bombchu Shop");
        // Every wallet, so only the keeper stands in the way.
        let mut rich = Have::default();
        for wallet in [item::WALLET_MEDIUM, item::WALLET_LARGE] {
            rich.add(wallet);
        }
        let mut beaten = rich.clone();
        beaten.add(&Beat::KingDodongo.id());
        for slot in chu {
            let spot = (world.locations.iter())
                .find(|l| l.hash == slot.hash())
                .unwrap_or_else(|| panic!("{}", slot.hash()));
            assert!(!spot.need.met(&rich, Era::Child), "{}", slot.number);
            assert!(spot.need.met(&beaten, Era::Child), "{}", slot.number);
        }
    }

    /// A derived area's shelf stands in the part its shop is in, in each
    /// age's map, so it asks for its price and nothing else: never for
    /// every obstacle in its map (the Kokiri Forest's lift and Song of
    /// Storms).
    #[test]
    fn the_kokiri_shop_asks_only_for_its_price() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let new_game = NewGame {
            shop_slots: Some(crate::settings::ShopSlots::Eight),
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let book = Book::built_in().unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let slots = crate::holders::shops::slots(&romfs).unwrap();
        let kokiri = slots.iter().filter(|s| s.shop == "Kokiri Shop");
        let mut rich = Have::default();
        for wallet in [item::WALLET_MEDIUM, item::WALLET_LARGE] {
            rich.add(wallet);
        }
        for (slot, era) in kokiri.flat_map(|s| [(s, Era::Child), (s, Era::Adult)]) {
            let spots = (world.locations.iter())
                .filter(|l| l.hash == slot.hash() && world.places[l.place].1 == era)
                .collect::<Vec<_>>();
            assert!(
                !spots.is_empty(),
                "slot {} has no {era:?} place",
                slot.number
            );
            for spot in spots {
                let (place, _) = &world.places[spot.place];
                assert!(
                    spot.need.met(&rich, era),
                    "slot {} at {place}: {}",
                    slot.number,
                    spot.need
                );
            }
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
        let book = Book::built_in().unwrap();
        let asks = |mode: SilverRupees| {
            let new_game = NewGame {
                silver_rupees: mode,
                on: Words::of([Setting::NpcGifts, Setting::Songs]),
                ..Default::default()
            };
            let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
            let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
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
            let in_room = |p: &crate::holders::silver::Puzzle| {
                let behind =
                    |c: &&crate::checks::ItemCheck| p.behind(c) && !p.checks.contains(&c.hash);
                checks.iter().find(behind).unwrap().hash
            };
            let (sheik, spikes) = (&PUZZLES[2], &PUZZLES[4]);
            (need_of(sheik.checks[0]), need_of(in_room(spikes)))
        };
        let (sheik, spikes) = asks(SilverRupees::Shuffled);
        assert!(
            sheik.contains(crate::holders::silver::rupee(3).get()),
            "{sheik:?}"
        );
        assert!(
            spikes.contains(crate::holders::silver::rupee(5).get()),
            "{spikes:?}"
        );
        let (sheik, spikes) = asks(SilverRupees::Vanilla);
        let any = |s: &BTreeSet<String>| {
            (s.iter()).any(|i| crate::holders::silver::is_copy(&ItemName::of(i)))
        };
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
        let book = Book::built_in().unwrap();
        let new_game = NewGame {
            silver_rupees: SilverRupees::Shuffled,
            ..Default::default()
        };
        let checks = crate::holders::roster::dealt(&romfs, &new_game).unwrap();
        let world = World::build(&romfs, book, &Ctx::unrolled(&new_game), &checks).unwrap();
        let serenade = (world.sources.iter())
            .find(|s| s.name == "Serenade of Water")
            .expect("the Serenade is a source with songs vanilla");
        let mut items = BTreeSet::new();
        serenade.need.items(&mut items);
        assert!(
            items.contains(crate::holders::silver::rupee(3).get()),
            "{items:?}"
        );
    }

    #[test]
    fn switches_take_their_tool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut tools = Tools::new(&romfs);
        assert_eq!(
            switches(
                &format!("adult and switch:{}", actor::OBJ_STEP_SWITCH_A_01),
                &mut tools
            )
            .unwrap(),
            "adult and always"
        );
        let eye = switches(
            &format!("switch:{} or fire", actor::OBJ_EYE_SWITCH_A_02),
            &mut tools,
        )
        .unwrap();
        assert!(eye.starts_with("(projectile"), "{eye}");
        assert!(eye.ends_with(") or fire"), "{eye}");
    }
}
