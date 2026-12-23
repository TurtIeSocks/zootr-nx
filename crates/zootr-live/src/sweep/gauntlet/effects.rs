//! What a passing `items` cell's get changed beside landing: each item
//! kind's [`Effect`]s, read through `Dev` before and after its cell.

use anyhow::{Context, Result};
use ounce_formats::murmur3;
use ounce_romfs::Romfs;
use serde::Serialize;

use super::grid::{Effect, ITEMS, ItemKind};
use crate::dev::Dev;
use crate::live;
use crate::sweep::watch::Watch;
use zootr_game::gamedata;
use zootr_game::gamedata::{GameData, got_flag};
use zootr_ids::pouch::Pouch;
use zootr_ids::progressive;
use zootr_logic::keys;

/// One effect and the GameData values it reads.
#[derive(Debug)]
struct Check {
    effect: Effect,
    hashes: Vec<u32>,
}

/// Every effect of one item kind, ready to read.
#[derive(Debug)]
pub struct Checks(Vec<Check>);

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
        (ITEMS.iter())
            .map(|k| Self::of(gd, romfs, &pouch, k).with_context(|| k.name))
            .collect()
    }

    fn of(gd: &GameData, romfs: &Romfs, pouch: &Pouch, kind: &ItemKind) -> Result<Self> {
        let item = kind.item();
        let checks = kind.effects.iter().map(|&effect| {
            let hashes = match effect {
                // A key copy has no flag of its own: its dungeon counts it.
                Effect::Owned => {
                    let watch = Watch::new(gd, romfs, &item)?;
                    let copy = keys::copy_flag(&item).map(|f| live::hash(&f)).transpose()?;
                    (watch.flags.iter().copied())
                        .chain(watch.stock)
                        .chain(copy)
                        .collect()
                }
                Effect::Capacity(bag) => {
                    let group = (pouch.group(bag.get()))
                        .with_context(|| format!("{bag} is no bag the pouch table caps"))?;
                    vec![murmur3(format!("CurrentExpansionActor_{group}"))]
                }
                Effect::Ammo(counted) => {
                    let stock = gamedata::stock(gd, counted.get())?;
                    vec![stock.with_context(|| format!("{counted} has no count"))?]
                }
                Effect::Level => (progressive::line(&item).into_iter().flatten())
                    .filter(|(_, pouch)| gamedata::has_flag(gd, pouch.get()))
                    .map(|(_, pouch)| live::hash(&got_flag(pouch)))
                    .collect::<Result<_>>()?,
            };
            anyhow::ensure!(!hashes.is_empty(), "nothing reads its {}", effect.name());
            Ok(Check { effect, hashes })
        });
        Ok(Self(checks.collect::<Result<_>>()?))
    }

    /// Every value its checks read, as the game holds them now.
    pub fn read(&self, dev: &Dev, gd: &GameData) -> Result<Reads> {
        let game = dev.game();
        (self.0.iter())
            .map(|c| c.hashes.iter().map(|&h| game.get(gd, h)).collect())
            .collect()
    }

    /// The effects `after` lacks, given `before`.
    pub fn missed(&self, before: &Reads, after: &Reads) -> Vec<Missed> {
        let checks = self.0.iter().zip(before.iter().zip(after));
        checks
            .filter_map(|(c, (was, now))| missed(c.effect, was, now))
            .collect()
    }
}

/// A read after the get that failed, as the effect it couldn't check.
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

/// How many of a line's levels read got.
fn level(reads: &[String]) -> usize {
    reads.iter().filter(|v| got(v)).count()
}

/// What `effect` read `now`, when it isn't what it should be after `was`.
fn missed(effect: Effect, was: &[String], now: &[String]) -> Option<Missed> {
    let (want, read, ok) = match effect {
        Effect::Owned => ("got".into(), now.join(", "), now.iter().any(|v| got(v))),
        Effect::Capacity(bag) => {
            let read = now.join(", ");
            let ok = now.iter().any(|v| v.trim_matches('"') == bag.get());
            (bag.to_string(), read, ok)
        }
        Effect::Ammo(counted) => (
            format!("some {counted}"),
            now.join(", "),
            now.iter().all(|v| got(v)),
        ),
        Effect::Level => {
            let (was, now) = (level(was), level(now));
            (
                format!("level {}", was + 1),
                format!("level {now}"),
                now == was + 1,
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
    use zootr_game::known::item;

    fn reads(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn an_owned_item_reads_a_flag_set_or_some_held() {
        assert_eq!(missed(Effect::Owned, &[], &reads(&["false", "1"])), None);
        assert_eq!(missed(Effect::Owned, &[], &reads(&["true", "0"])), None);
        let lost = missed(Effect::Owned, &[], &reads(&["false", "0"])).unwrap();
        assert_eq!((lost.effect, lost.read.as_str()), ("owned", "false, 0"));
    }

    #[test]
    fn a_bag_reads_its_name_and_ammo_a_count() {
        let bag = Effect::Capacity(item::BULLET_BAG_SMALL);
        let named = format!("{:?}", item::BULLET_BAG_SMALL.get());
        assert_eq!(missed(bag, &[], &[named]), None);
        let none = missed(bag, &[], &reads(&["\"\""])).unwrap();
        assert_eq!(
            (none.effect, none.want),
            ("capacity", item::BULLET_BAG_SMALL.to_string())
        );
        let seeds = Effect::Ammo(item::DEKU_SEED);
        assert_eq!(missed(seeds, &[], &reads(&["30"])), None);
        assert_eq!(missed(seeds, &[], &reads(&["0"])).unwrap().read, "0");
    }

    #[test]
    fn a_line_climbs_one_level_a_get() {
        let (none, one, two) = (
            reads(&["false", "false"]),
            reads(&["true", "false"]),
            reads(&["true", "true"]),
        );
        assert_eq!(missed(Effect::Level, &none, &one), None);
        assert_eq!(missed(Effect::Level, &one, &two), None);
        let twice = missed(Effect::Level, &none, &two).unwrap();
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
        let gd = GameData::load(&romfs).unwrap();
        let all = Checks::all(&gd, &romfs).unwrap();
        assert_eq!(all.len(), ITEMS.len());
        for (k, checks) in ITEMS.iter().zip(&all) {
            assert_eq!(checks.0.len(), k.effects.len(), "{}", k.name);
        }
    }
}
