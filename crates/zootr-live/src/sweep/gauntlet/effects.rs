//! What a passing cell's get changed beside landing: each item kind's
//! [`Effect`]s, read through `Dev` before and after its cell.

use std::collections::HashMap;

use anyhow::{Context, Result};
use ounce_formats::BymlDoc;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::grid::{Effect, ITEMS, ItemKind};
use crate::dev::Dev;
use crate::live;
use crate::sweep::watch::{Watch, counter, flagless, now, pouch_table};
use zootr_game::gamedata;
use zootr_game::gamedata::{GameData, got_flag};
use zootr_game::known::ItemName;
use zootr_ids::pouch::{Cap, Pouch};
use zootr_ids::progressive;

/// One effect and the GameData values it reads.
#[derive(Debug)]
struct EffectRead {
    effect: Effect,
    hashes: Vec<u32>,
}

/// Every effect of one item kind, ready to read.
#[derive(Debug)]
pub struct Checks {
    effects: Vec<EffectRead>,
    pouch: Pouch,
}

/// The get whose effects are read.
#[derive(Clone, Copy)]
pub struct Got<'a> {
    /// The item, as the seed names it: a line's bottom for a stepped one.
    pub item: &'a ItemName,
    /// Whether Link was at every limit, where a count sets no flag.
    pub full: bool,
}

/// What each check read, in [`Checks`]' order.
pub type Reads = Vec<Vec<String>>;

/// An effect the get didn't have, as a fail row names it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Missed {
    pub effect: &'static str,
    pub want: String,
    pub read: String,
}

impl Checks {
    /// Each item kind's checks, in [`ITEMS`]' order.
    pub fn all(gd: &GameData, romfs: &Romfs) -> Result<Vec<Self>> {
        let pouch = Pouch::load(romfs)?;
        let table = pouch_table(romfs)?;
        (ITEMS.iter())
            .map(|k| Self::of(gd, &table, &pouch, k).with_context(|| k.name))
            .collect()
    }

    /// `kind`'s checks, by the pouch `table` and the caps `pouch` read
    /// from it.
    fn of(gd: &GameData, table: &BymlDoc, pouch: &Pouch, kind: &ItemKind) -> Result<Self> {
        let item = kind.item();
        let watch = Watch::new(gd, table, &item)?;
        let checks = kind.effects.iter().map(|&effect| {
            let hashes = match effect {
                Effect::Owned => watch.flags.iter().copied().chain(watch.stock).collect(),
                Effect::Adds(_) => (counter(&item).iter())
                    .map(|count| live::hash(count))
                    .collect::<Result<_>>()?,
                Effect::Capacity(bag) => {
                    let group = (pouch.group(bag))
                        .with_context(|| format!("{bag} is no bag the pouch table caps"))?;
                    vec![Pouch::expansion(group)]
                }
                // The count, then the bag that caps it, for one a bag caps.
                Effect::Ammo(counted) => {
                    let stock = gamedata::stock(gd, counted)?;
                    let stock = stock.with_context(|| format!("{counted} has no count"))?;
                    let bag = match pouch.cap_from(counted) {
                        Some(Cap::Bag(group)) => Some(Pouch::expansion(group)),
                        _ => None,
                    };
                    std::iter::once(stock).chain(bag).collect()
                }
                Effect::Level => (progressive::line(&item).into_iter().flatten())
                    .filter(|(_, pouch)| gamedata::has_got_flag(gd, pouch))
                    .map(|(_, pouch)| live::hash(&got_flag(pouch)))
                    .collect::<Result<_>>()?,
            };
            anyhow::ensure!(!hashes.is_empty(), "nothing reads its {}", effect.name());
            Ok(EffectRead { effect, hashes })
        });
        Ok(Self {
            effects: checks.collect::<Result<_>>()?,
            pouch: pouch.clone(),
        })
    }

    /// Every value its checks read, as `now` gives them.
    fn each(&self, now: impl Fn(u32) -> Result<String>) -> Result<Reads> {
        (self.effects.iter())
            .map(|c| c.hashes.iter().map(|&h| now(h)).collect())
            .collect()
    }

    /// Every value its checks read, as the game holds them now.
    pub fn read(&self, dev: &Dev, gd: &GameData) -> Result<Reads> {
        self.each(|h| now(dev, gd, h))
    }

    /// The effects of `got` that `after` lacks, given `before`.
    pub fn missed(&self, got: Got, before: &Reads, after: &Reads) -> Vec<Missed> {
        let checks = self.effects.iter().zip(before.iter().zip(after));
        checks
            .filter(|(c, _)| !(c.effect == Effect::Owned && got.full && flagless(got.item)))
            .filter_map(|(c, (was, now))| {
                let effect = match c.effect {
                    Effect::Capacity(bag) => Effect::Capacity(bottom(bag, got.item)),
                    effect => effect,
                };
                missed(effect, &self.pouch, was, now)
            })
            .collect()
    }
}

/// A read before or after the get that failed, as the effect it couldn't check.
pub fn unread(e: &anyhow::Error) -> Missed {
    Missed {
        effect: "read",
        want: "a value".into(),
        read: format!("{e:#}"),
    }
}

/// Whether a read value says got: a flag set, or a count above 0.
pub(super) fn got(value: &str) -> bool {
    value == "true" || value.parse::<i64>().is_ok_and(|n| n > 0)
}

/// The bag Link gets where `bag` was dealt as `item`: a seed that shuffles
/// the Kokiri Wallet starts the line of wallets lower.
fn bottom(bag: &'static ItemName, item: &ItemName) -> &'static ItemName {
    let line = progressive::line(bag).into_iter().flatten();
    line.map(|&(_, pouch)| pouch)
        .find(|&pouch| pouch == item)
        .unwrap_or(bag)
}

/// How far up its line the levels that read got go: a bag dealt at its
/// biggest never had the ones under it.
fn level(reads: &[String]) -> usize {
    reads.iter().rposition(|v| got(v)).map_or(0, |top| top + 1)
}

/// The count a read value says, none for one that isn't a number.
fn held(reads: &[String]) -> Option<i64> {
    reads.first()?.parse().ok()
}

/// The cap of `counted`, given what its [`EffectRead`] read.
fn cap(pouch: &Pouch, counted: &ItemName, reads: &[String]) -> Option<i64> {
    let bag = reads.get(1).map(|b| b.trim_matches('"').to_owned());
    let mut texts = HashMap::new();
    if let (Some(Cap::Bag(group)), Some(bag)) = (pouch.cap_from(counted), bag) {
        texts.insert(Pouch::expansion(group), bag);
    }
    let cap = pouch.cap(counted, &texts)?;
    (cap > 0).then_some(cap.into())
}

/// What `effect` read `now`, when it isn't what it should be after `was`.
fn missed(effect: Effect, pouch: &Pouch, was: &[String], now: &[String]) -> Option<Missed> {
    let (want, read, ok) = match effect {
        Effect::Owned => ("got".into(), now.join(", "), now.iter().any(|v| got(v))),
        Effect::Capacity(bag) => {
            let read = now.join(", ");
            let cap = |bag: &str| pouch.bag_cap(&ItemName::of(bag));
            // A bigger one stays on, whatever comes.
            let kept = |v: &str| was.contains(&format!("{v:?}")) && cap(v) > cap(bag);
            let ok = (now.iter().map(|v| v.trim_matches('"'))).any(|v| v == bag.get() || kept(v));
            (bag.to_string(), read, ok)
        }
        Effect::Ammo(counted) => {
            let full = cap(pouch, counted, now).is_some_and(|c| held(now) >= Some(c));
            (
                format!("more {counted}"),
                now.join(", "),
                held(now) > held(was) || full,
            )
        }
        Effect::Adds(more) => {
            let (was, now) = (held(was), held(now));
            let want = was.map(|was| was + i64::from(more));
            let said = |n: Option<i64>| n.map_or("no count".into(), |n| n.to_string());
            (said(want), said(now), want.is_some() && now == want)
        }
        Effect::Level => {
            // Less the levels this seed doesn't hold.
            let held = |reads: &[String]| -> Vec<String> {
                reads.iter().filter(|v| *v != "?").cloned().collect()
            };
            let (was, now) = (held(was), held(now));
            let top = was.len();
            let (was, now) = (level(&was), level(&now));
            (
                format!("level {}", top.min(was + 1)),
                format!("level {now}"),
                now == top.min(was + 1),
            )
        }
    };
    (!ok).then(|| Missed {
        effect: effect.name(),
        want,
        read,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep::with_ours;
    use zootr_game::known::item;
    use zootr_game::known::ours::name as ours;
    use zootr_ids::pouch::fake;

    fn reads(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn an_owned_item_reads_a_flag_set_or_some_held() {
        assert_eq!(
            missed(Effect::Owned, &fake(), &[], &reads(&["false", "1"])),
            None
        );
        assert_eq!(
            missed(Effect::Owned, &fake(), &[], &reads(&["true", "0"])),
            None
        );
        let lost = missed(Effect::Owned, &fake(), &[], &reads(&["false", "0"])).unwrap();
        assert_eq!((lost.effect, lost.read.as_str()), ("owned", "false, 0"));
    }

    #[test]
    fn a_bag_reads_its_name() {
        let bag = Effect::Capacity(item::BULLET_BAG_SMALL);
        let named = format!("{:?}", item::BULLET_BAG_SMALL.get());
        assert_eq!(missed(bag, &fake(), &[], &[named]), None);
        let none = missed(bag, &fake(), &[], &reads(&["\"\""])).unwrap();
        assert_eq!(
            (none.effect, none.want),
            ("capacity", item::BULLET_BAG_SMALL.to_string())
        );
    }

    #[test]
    fn a_small_bag_leaves_a_bigger_one_on() {
        let bag = Effect::Capacity(item::BULLET_BAG_SMALL);
        let held = |name: &ItemName| vec![format!("{:?}", name.get())];
        let (small, medium) = (item::BULLET_BAG_SMALL, item::BULLET_BAG_MEDIUM);
        let on = |was: &ItemName, now: &ItemName| missed(bag, &fake(), &held(was), &held(now));
        assert_eq!(on(medium, medium), None);
        assert!(on(small, medium).is_some(), "it never had the bigger one");
    }

    #[test]
    fn a_seed_without_a_wallet_gives_the_first_one() {
        let first = ours::KOKIRI_WALLET;
        assert_eq!(bottom(item::WALLET_MEDIUM, first), first);
        let adult = item::WALLET_MEDIUM;
        assert_eq!(bottom(adult, adult), adult);
    }

    #[test]
    fn ammo_must_rise_or_be_full() {
        let seeds = Effect::Ammo(item::DEKU_SEED);
        let bag = format!("{:?}", item::BULLET_BAG_SMALL.get());
        let lost = |was: &str, now: &str| {
            let (was, now) = (reads(&[was, &bag]), reads(&[now, &bag]));
            missed(seeds, &fake(), &was, &now).map(|m| m.read)
        };
        assert_eq!(lost("0", "30"), None);
        assert_eq!(lost("5", "10"), None);
        assert_eq!(lost("30", "30"), None, "a full bag");
        assert_eq!(lost("5", "5"), Some(format!("5, {bag}")));
        assert!(lost("0", "0").is_some());
    }

    #[test]
    fn a_count_rises_by_what_the_item_adds() {
        let five = |was: &str, now: &str| {
            missed(Effect::Adds(5), &fake(), &reads(&[was]), &reads(&[now])).map(|m| m.read)
        };
        assert_eq!(five("0", "5"), None);
        assert_eq!(five("1", "6"), None);
        assert_eq!(five("0", "1"), Some("1".into()));
        assert_eq!(five("0", "10"), Some("10".into()));
        assert_eq!(five("?", "?"), Some("no count".into()));
    }

    #[test]
    fn a_line_climbs_one_level_a_get() {
        let (none, one, two) = (
            reads(&["false", "false"]),
            reads(&["true", "false"]),
            reads(&["true", "true"]),
        );
        assert_eq!(missed(Effect::Level, &fake(), &none, &one), None);
        assert_eq!(missed(Effect::Level, &fake(), &one, &two), None);
        let top = reads(&["false", "true"]);
        assert_eq!(missed(Effect::Level, &fake(), &top, &top), None);
        let unheld = |rest: &[&str]| reads(&[&["?"], rest].concat());
        let (none_held, one_held) = (unheld(&["false", "false"]), unheld(&["true", "false"]));
        assert_eq!(missed(Effect::Level, &fake(), &none_held, &one_held), None);
        let twice = missed(Effect::Level, &fake(), &none, &two).unwrap();
        assert_eq!(
            (twice.want.as_str(), twice.read.as_str()),
            ("level 1", "level 2")
        );
    }

    #[test]
    fn every_item_kind_s_effects_read_something() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let gd = with_ours(GameData::load(&romfs).unwrap(), &romfs).unwrap();
        let all = Checks::all(&gd, &romfs).unwrap();
        assert_eq!(all.len(), ITEMS.len());
        for (k, checks) in ITEMS.iter().zip(&all) {
            assert_eq!(checks.effects.len(), k.effects.len(), "{}", k.name);
        }
    }
}
