//! Each check's places in the world, and what it needs at each.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};

use super::regions::map_of;
use super::{Build, Location, Place, added, eras_of, places_of, start_of};
use crate::checks::ItemCheck;
use crate::holders::{dream, gifts, scrubs, shops};
use crate::known::map;
use crate::rules::rooms::place_of;
use crate::rules::{CheckEntry, Expr, Have, Need, PartRule, parse, tricks};
use crate::tools::Tools;
use crate::world::node_of;

/// Each obstacle's need, by the folder of the place it stands in and its
/// tool.
type ByTool<'s> = HashMap<(Option<&'s str>, &'s str), Need>;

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
        // Each obstacle's need in each place, resolved once.
        let mut by_tool = HashMap::new();
        let mut locations = Vec::new();
        let mut seen = HashSet::new();
        for check in checks {
            if !seen.insert((check.placement(), check.file.as_str())) {
                continue;
            }
            let rule = self.book.check(check.placement());
            let pocketed = pocket.contains(&check.hash);
            // A shelf sells only while its keeper stands there.
            let slot = shops::slot(self.shop_slots, check.hash);
            let presence = added::presence(check).map_or(Need::Always, |a| a.need);
            let presence = match added::keeper(self.book, ctx, slot)? {
                Some(keeper) => Need::All(vec![presence, keeper.need]),
                None => presence,
            };
            // Each soul it rests on, as a need and as its rule is written.
            let rests = added::resting(check);
            let souls = added::souls(self.book, ctx, &rests)?;
            let souls = souls.into_iter().map(|a| a.need);
            let also = rests.iter().map(|r| parse(&r.needs));
            let also: Vec<Expr> = also.collect::<Result<_>>()?;
            let shown = presence;
            let presence = Need::All([shown.clone()].into_iter().chain(souls).collect());
            let cost = added::cost(ctx, check, slot)?.map_or(Need::Always, |a| a.need);
            for place in self.places_of_check(check, rule, pocketed)? {
                let (need, past) = self.need_at(check, rule, &place, tools, &mut by_tool)?;
                // The opening gives a pocketed check, whatever its scene needs.
                let (need, more) = match pocketed {
                    true => (Need::Always, vec![]),
                    false => (
                        Need::All(vec![presence.clone(), cost.clone(), need]),
                        [vec![shown.clone(), cost.clone()], past].concat(),
                    ),
                };
                if self.dropped(&place.0, &need, place.1) {
                    continue;
                }
                // What's met with nothing in hand asks nothing: a soul
                // that isn't shuffled, the place's own age.
                let asks = |n: &&Need| !n.met(&Have::default(), place.1);
                let more = more.iter().flat_map(Need::asked).filter(asks);
                let more: Vec<Need> = more.cloned().collect();
                locations.push(Location {
                    hash: check.hash,
                    place: self.at(&place.0, place.1)?,
                    need,
                    words: (rule.filter(|_| !pocketed)).map(|r| self.rule_at(r, &place.0).clone()),
                    also: also.iter().filter(|_| !pocketed).cloned().collect(),
                    more: (!more.is_empty()).then_some(Need::All(more)),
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
        } else if let rooms @ [_, ..] = &self.rooms.check(check.placement())[..] {
            for (room, node) in rooms {
                where_.extend(places_of(places, node, room));
            }
        } else if let Some(pins @ [_, ..]) = rule.map(|r| &r.places[..]) {
            for (node, era) in pins {
                let eras = self.pinned(node, *era).into_iter();
                where_.extend(eras.map(|e| (node.clone(), e)));
            }
        } else if dream::is_check(check) {
            // Every room of the Dream World opens off the Hall, and the
            // beds' rides into it lead to the rest room.
            let (node, eras) = node_of(map::BOSS_RUSH_INTERVAL_ROOM.get());
            where_.extend(eras.into_iter().map(|e| (node.to_string(), e)));
        } else if check.file.starts_with("Banc/") {
            let (node, eras) = node_of(&check.file);
            // The map's own node is its entrance: too near for a check inside.
            ensure!(
                !self.rooms.live(&node) || rule.is_some_and(|r| r.region.is_some()),
                "check {} ({}) is in no room of {node}",
                check.hash,
                check.holder
            );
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
                .and_then(|ages| ages.get(&check.placement()))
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
    fn need_at<'s>(
        &'s self,
        check: &ItemCheck,
        rule: Option<&CheckEntry>,
        place: &Place,
        tools: &mut Tools,
        by_tool: &mut ByTool<'s>,
    ) -> Result<(Need, Vec<Need>)> {
        let ctx = self.ctx;
        // What it asks past its rule and its part's small keys.
        let mut past = Vec::new();
        let need = match rule {
            // At its part's copy's water level, where it has one.
            Some(r) => self
                .book
                .need(self.rule_at(r, &place.0), self.ctx_of(&place.0))?,
            None => {
                let obstacles = self.obstacles_at(place, by_tool)?;
                let need = match self.gates.get(&check.placement()) {
                    Some(gate) => {
                        let gate = switches(gate, tools)?;
                        let gate = self.resolve_in(self.folder_of(&place.0), &gate)?;
                        Need::All(vec![gate, obstacles])
                    }
                    None => obstacles,
                };
                past.push(need.clone());
                need
            }
        };
        let need = match added::kind(self.book, ctx, check, rule)? {
            Some(kind) => {
                past.push(kind.need.clone());
                Need::All(vec![need, kind.need])
            }
            None => need,
        };
        // Its part's key rule, at its copy's water level as its own is.
        let (at, ctx) = (Some((&self.rooms, place)), self.ctx_of(&place.0));
        let small = added::small_keys(self.book, ctx, check, at)?;
        let quests: Vec<Need> = (added::quests(self.book, ctx, check)?.into_iter())
            .map(|a| a.need)
            .collect();
        past.extend(quests.iter().cloned());
        let keys: Vec<Need> = small.map(|a| a.need).into_iter().chain(quests).collect();
        let need = match keys.is_empty() {
            true => need,
            false => Need::All([vec![need], keys].concat()),
        };
        Ok((need, past))
    }

    /// `rule` as the part `place` is a copy of has it.
    fn rule_at<'r>(&self, rule: &'r CheckEntry, place: &str) -> &'r Expr {
        let place = self.rooms.start_copy(place);
        let here = |p: &&PartRule| self.rooms.node(&p.node, p.part) == place;
        (rule.parts.iter().find(here)).map_or(&rule.needs, |p| &p.needs)
    }

    /// The folder of the place that holds the place node `node`'s map, if
    /// one does.
    fn folder_of(&self, node: &str) -> Option<&str> {
        let node = map_of(self.rooms.start_copy(node));
        place_of(&self.book.places, node).map(|p| p.folder.as_str())
    }

    /// `rule`, read from the game and not a rule file, resolved in the
    /// place `folder`: a word its toggles spare takes its scope.
    fn resolve_in(&self, folder: Option<&str>, rule: &str) -> Result<Need> {
        let mut expr = parse(rule)?;
        if let Some(folder) = folder {
            tricks::scope_known(&mut expr, folder);
        }
        self.book.need(&expr, self.ctx)
    }

    /// What `place`'s obstacles need, each tool's need resolved once for
    /// its place into `by_tool`. A map for one era drops the obstacles only
    /// the other era clears.
    fn obstacles_at<'s>(&'s self, place: &Place, by_tool: &mut ByTool<'s>) -> Result<Need> {
        let Some(tools) = self.scan.obstacles.get(&place.0) else {
            return Ok(Need::Always);
        };
        let one_era = eras_of(&self.scan.places, &place.0).len() == 1;
        let folder = self.folder_of(&place.0);
        let mut needs = Vec::new();
        for tool in tools.keys() {
            let need = match by_tool.entry((folder, tool)) {
                Entry::Occupied(need) => need.into_mut(),
                Entry::Vacant(at) => at.insert(self.resolve_in(folder, tool)?),
            };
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
    use std::collections::HashMap;

    use oot_api::{Ability, Area};

    use super::super::{Build, Place, Scan};
    use super::switches;
    use crate::dungeon::Dungeon;
    use crate::engine::Have;
    use crate::known::actor;
    use crate::rules::{Book, Ctx};
    use crate::settings::{Setting, TrickItem, Words};
    use crate::tools::Tools;
    use crate::world::Era;

    /// An obstacle only the Lens shows is met by its place's toggle where
    /// the place has one, and by the Lens' own anywhere.
    #[test]
    fn an_obstacle_is_spared_by_the_toggle_of_its_place() {
        needs_names!();
        let lens = Ability::Lens.word();
        let item = TrickItem::from_word(lens).unwrap();
        let (own, shadow) = (item.everywhere, item.at(Area::ShadowTemple.into()).unwrap());
        assert_eq!(item.at(Area::DekuTree.into()), None);
        let place = |area: Area| {
            let text = format!("name = \"Fake\"\nderived = true\nrooms = \"{area}\"\n");
            (format!("areas/{area}/place.toml"), text)
        };
        let places = [Area::ShadowTemple, Area::DekuTree].map(place);
        let abilities = format!("{lens} = \"setting:{own}\"");
        let book = Book::from_parts(
            &[(crate::rules::files::ABILITIES, &abilities)],
            &crate::rules::data::pairs(&places),
        )
        .unwrap();
        let at = [Dungeon::ShadowTemple, Dungeon::DekuTree]
            .map(|d| -> Place { (d.name().get().to_owned(), Era::Child) });
        let scan = Scan {
            obstacles: (at.iter())
                .map(|(node, _)| (node.clone(), [(lens.to_owned(), 1)].into()))
                .collect(),
            ..Default::default()
        };
        let met = |on: Option<Setting>| {
            let ctx = Ctx {
                on: Words::of(on),
                ..Ctx::for_checks()
            };
            let (gates, ages) = Default::default();
            let b = Build {
                book: &book,
                ctx: &ctx,
                waters: Default::default(),
                scan: &scan,
                rooms: Default::default(),
                index: Default::default(),
                boss_rooms: Default::default(),
                gates: &gates,
                creation_ages: &ages,
                shop_slots: &[],
                cows: &[],
                moved_doors: Default::default(),
            };
            let mut by_tool = HashMap::new();
            (at.each_ref()).map(|place| {
                let need = b.obstacles_at(place, &mut by_tool).unwrap();
                need.met(&Have::default(), Era::Child)
            })
        };
        assert_eq!(met(None), [false, false]);
        assert_eq!(met(Some(shadow.setting())), [true, false]);
        assert_eq!(met(Some(own)), [true, true]);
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
