//! The world's sources: what the rule files give outside the checks,
//! less what a dealt check or a shop stands for, and each live room's
//! flags, beans and silver rupees.

use std::collections::HashSet;

use anyhow::{Context, Result};
use oot_api::Ability;
use zootr_ids::dogs::{Dog, Spot};

use super::{Build, Gives, Location, Source, added, eras_of};
use crate::checks::ItemCheck;
use crate::dog_spots;
use crate::holders::gifts;
use crate::holders::pickups;
use crate::holders::shops;
use crate::known::{item, map};
use crate::npcs;
use crate::rules::rooms::names_water;
use crate::rules::{Have, Need};
use crate::settings::Setting;
use crate::tools::Tools;
use crate::world::Era;

impl Build<'_> {
    /// The rules' sources, less those a dealt check stands for or a shop
    /// sells.
    pub(super) fn sources(&self, checks: &[ItemCheck]) -> Result<Vec<Source>> {
        let (book, ctx) = (self.book, self.ctx);
        // A source a dealt check stands for, at its place with its item, or
        // a shop check takes the place of, leaves logic: the check puts the
        // item in the pool instead. A sale still sells what it sold.
        let stood_for: HashSet<(&str, &str)> = checks
            .iter()
            .filter(|c| !gifts::of(c).is_some_and(|g| g.is_sale()))
            .flat_map(|c| {
                let item = gifts::in_play(c).unwrap_or(&c.item);
                let places: Vec<&str> = match book.check(c.placement()).map(|e| &e.places[..]) {
                    Some(places @ [_, ..]) => places.iter().map(|(p, _)| p.as_str()).collect(),
                    // A live room's check stands in its map's node.
                    _ => (self.rooms.check(c.placement()).into_iter())
                        .map(|(_, map)| map)
                        .collect(),
                };
                places.into_iter().map(move |place| (place, item.get()))
            })
            .collect();
        let sold = |item: &str| checks.iter().any(|c| shops::is_shop(c) && *c.item == *item);
        let mut sources = Vec::new();
        // A card in the pool with no check comes from where the seed put it.
        let pooled = crate::holders::carpenters::pooled(&ctx.on);
        let gone = |item: &str| sold(item) || pooled.is_some_and(|p| *p == *item);
        for s in book.sources.iter().filter(|s| !gone(&s.item)) {
            if stood_for.contains(&(s.place.as_str(), s.item.as_str())) {
                continue;
            }
            let place = match &s.region {
                Some(region) => self.in_region(&s.place, region)?,
                None => s.place.clone(),
            };
            let age = Era::of(&s.era).with_context(|| format!("source {}", s.name))?;
            // The carpenters' keys, a Great Fairy's offering, which she asks
            // whether her gift is a check or her own, and a person's soul.
            let keys = super::carpenters::source_need(book, ctx, &s.item)?;
            let pay = added::fairy_pay(book, ctx, s)?;
            let rests = npcs::behind_source(&s.item).map(added::Rest::person);
            let souls = added::souls(book, ctx, &rests.collect::<Vec<_>>())?;
            // One that asks nothing on this seed leaves the rule as written.
            let empty = Have::default();
            let asks = |n: &Need| !(n.met(&empty, Era::Child) && n.met(&empty, Era::Adult));
            let souls = souls.into_iter().map(|a| a.need).filter(asks);
            let more: Vec<Need> = keys.into_iter().chain(pay).chain(souls).collect();
            let places = (self.pinned(&s.place, age).into_iter())
                .map(|era| (self.at(&place, era)).with_context(|| format!("source {}", s.name)))
                .collect::<Result<_>>()?;
            let rule = book.need(&s.expr, ctx)?;
            sources.push(Source {
                name: s.name.clone(),
                places,
                item: s.item.clone(),
                gives: if s.flag { Gives::Flag } else { Gives::Item },
                words: more.is_empty().then(|| s.expr.clone()),
                need: match more.is_empty() {
                    true => rule,
                    false => Need::All([rule].into_iter().chain(more).collect()),
                },
            });
        }
        Ok(sources)
    }

    /// The token of each Gold Skulltula the seed doesn't shuffle, which it
    /// drops as the game has it: a source at each place its check would
    /// stand, with what the check needs there. One Skulltula's copies share
    /// a name, so a play takes its token once.
    pub(super) fn tokens(&self, tools: &mut Tools) -> Result<Vec<Source>> {
        if self.ctx.on.has(Setting::GoldSkulltulas) {
            return Ok(Vec::new());
        }
        let skulltulas = pickups::SKULLTULAS.checks(tools.romfs())?;
        let name = |hash: u64| {
            let check = skulltulas.iter().find(|c| c.hash == hash)?;
            Some(&self.book.check(check.placement())?.name)
        };
        let copies = self.locations(&skulltulas, tools)?.into_iter();
        let source = |l: Location| Source {
            name: match name(l.hash) {
                Some(name) => format!("{name} token"),
                None => format!("Gold Skulltula {} token", l.hash),
            },
            places: vec![l.place],
            item: item::TOKEN_GOLD.get().to_owned(),
            gives: Gives::Item,
            need: l.need,
            // The need is the rule and its kind's.
            words: None,
        };
        Ok(copies.map(source).collect())
    }

    /// A room's flag, set once Link reaches its room and meets its needs,
    /// and a soil's bean, planted the same way, and a silver rupee, taken.
    pub(super) fn room_flags(&self) -> Result<Vec<Source>> {
        let mut sources = Vec::new();
        for room in self.book.rooms.iter().filter(|r| r.live) {
            let flags =
                (room.file.flag.iter()).map(|f| (f.name.clone(), f.part, f.word(), &f.expr));
            let beans = (room.file.bean.iter()).map(|b| {
                (
                    format!("Bean in soil {}", b.id()),
                    b.part,
                    b.word(),
                    &b.expr,
                )
            });
            let rupees = (room.file.rupee.iter()).map(|r| {
                (
                    format!("Silver rupee {}", r.rupee),
                    r.part,
                    r.word(),
                    &r.expr,
                )
            });
            let levels = self.rooms.levels(&room.node);
            for (name, part, item, expr) in flags.chain(beans).chain(rupees) {
                let part = (room.file.room, crate::rules::rooms::part_of(part));
                // A flag set at one water level is a source at each level's
                // copy; any other is one source over every copy.
                let each: Vec<Vec<Option<&str>>> = match names_water(expr) {
                    true => levels.iter().map(|&l| vec![l]).collect(),
                    false => vec![levels.clone()],
                };
                for at in each {
                    let need = match at[..] {
                        [level] => self.book.need(expr, self.ctx_at(level))?,
                        _ => self.book.need(expr, self.ctx)?,
                    };
                    let mut places = vec![];
                    for level in at {
                        let node = self.rooms.node_at(&room.node, part, level);
                        for era in eras_of(&self.scan.places, &room.node) {
                            if !self.dropped(&node, &need, era) {
                                places.push(self.at(&node, era)?);
                            }
                        }
                    }
                    if places.is_empty() {
                        continue;
                    }
                    sources.push(Source {
                        name: name.clone(),
                        places,
                        item: item.clone(),
                        gives: Gives::Flag,
                        need,
                        words: Some(expr.clone()),
                    });
                }
            }
        }
        Ok(sources)
    }
    /// The dogs logic asks for, found once Link reaches where each is: every
    /// one with the Dog Hunt, and Richard once he's moved anywhere. He waits
    /// for the gate too, and each for its soul.
    pub(super) fn dogs(&self) -> Result<Vec<Source>> {
        let asked = |d: &Dog| self.ctx.dog_hunt || *d == Dog::Richard;
        let one = |&dog: &Dog| -> Result<Option<Source>> {
            let places = match self.ctx.dogs.get(&dog) {
                Some(spot) => self.spot_places(spot)?,
                None if self.ctx.dog_hunt => vec![self.at(map::MARKET_CHILD, Era::Child)?],
                None => return Ok(None),
            };
            let soul = dog.soul().word;
            let words = crate::rules::parse(&match dog {
                Dog::Richard => format!("{} and {soul}", Ability::KakarikoGateOpen),
                _ => soul.to_string(),
            })?;
            Ok(Some(Source {
                name: format!("{} found", dog.name()),
                places,
                item: dog_spots::found(dog),
                gives: Gives::Flag,
                need: self.book.need(&words, self.ctx)?,
                words: Some(words),
            }))
        };
        let dogs = Dog::ALL.iter().filter(|d| asked(d));
        dogs.filter_map(|d| one(d).transpose()).collect()
    }

    /// Every place `spot` is at, at each age its maps are.
    fn spot_places(&self, spot: &Spot) -> Result<Vec<usize>> {
        let mut places = vec![];
        for stand in &spot.stands {
            let (map, _) = dog_spots::place(stand)?;
            for node in dog_spots::nodes(&self.rooms, stand)? {
                for era in eras_of(&self.scan.places, &map) {
                    places.push(self.at(&node, era)?);
                }
            }
        }
        Ok(places)
    }
}
