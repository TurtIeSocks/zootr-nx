//! The world's sources: what the rule files give outside the checks,
//! less what a dealt check or a shop stands for, and each live room's
//! flags, beans and silver rupees.

use std::collections::HashSet;

use anyhow::{Context, Result};

use super::{Build, Gives, Source, added, eras_of};
use crate::checks::ItemCheck;
use crate::holders::gifts;
use crate::holders::shops;
use crate::rules::Need;
use crate::rules::rooms::names_water;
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
                let places = match book.check(c.hash).and_then(|e| e.place.as_ref()) {
                    Some((place, _)) => vec![place.as_str()],
                    // A live room's check stands in its map's node.
                    None => (self.rooms.check(c.hash).into_iter())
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
            // The carpenters' keys, and a Great Fairy's offering: she asks
            // it whether her gift is a check or her own.
            let keys = super::carpenters::source_need(book, ctx, &s.item)?;
            let pay = added::fairy_pay(book, ctx, s)?;
            let more: Vec<Need> = keys.into_iter().chain(pay).collect();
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::world;
    use crate::settings::{At, Setting};

    #[test]
    fn a_dealt_check_takes_over_from_its_source() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sources = |on: &[Setting]| {
            let on: Vec<At> = on.iter().map(|s| At::On(*s)).collect();
            let world = world(&romfs, &on);
            world
                .graph
                .sources
                .into_iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
        };
        let off = sources(&[]);
        let on = sources(&[Setting::NpcGifts]);
        for name in ["Light Arrows", "Fire Arrows", "Ruto's Letter", "Cucco"] {
            assert!(off.iter().any(|n| n == name), "{name} without the gifts");
            assert!(!on.iter().any(|n| n == name), "{name} with the gifts");
        }
        // Dampe's race is a check whatever the settings, so the Hookshot is
        // never a source.
        assert!(!off.iter().chain(&on).any(|n| n == "Hookshot"));
        // The bean seller still sells beans after his first sale.
        let sold = sources(&[Setting::Merchants]);
        for list in [&off, &on, &sold] {
            assert!(list.iter().any(|n| n == "Magic Beans"));
        }
        // The trade chain's Biggoron check gives the Claim Check. The world
        // builds, so every trade check has a place.
        let traded = sources(&[Setting::NpcGifts, Setting::TradeChain]);
        assert!(on.iter().any(|n| n == "Claim Check"));
        assert!(!traded.iter().any(|n| n == "Claim Check"));
    }
}
