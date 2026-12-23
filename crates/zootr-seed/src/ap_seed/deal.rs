//! One Archipelago slot's deal: the checks its settings shuffle, the items
//! they deal, and the actor each AP id gives.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use ounce_romfs::Romfs;
use serde_json::Value;

use super::ids::Ids;
use super::options::{SPLIT, exposed};
use crate::checks::ItemCheck;
use crate::english::same;
use crate::settings::{
    IceTraps, Id, Kind, NewGame, Pick, Scrubs, Setting, Settings, Sizes, schema,
};
use crate::shuffle::{self, Fixed};
use crate::{ice_traps, item_names};

/// Every item the world names, by its AP ids.
pub fn named_by_id(ids: &Ids) -> HashMap<u64, &'static str> {
    ids.actors(item_names::named().map(same))
}

/// One seed's deal as the export sees it: the checks AP places, and the
/// items it places there.
pub struct Dealt {
    pub new_game: NewGame,
    pub checks: Vec<ItemCheck>,
    /// The checks the deal shuffles.
    pub free: BTreeSet<u64>,
    /// The item each other check keeps.
    pub kept: HashMap<u64, String>,
    pub pool: Vec<String>,
    /// The pool before settings' added items took their rupees: `pool`
    /// with each traded one turned back. What the world sums before it
    /// trades them in, as `pool::swap_in` does.
    pub before: Vec<String>,
    /// What settings add to the pool, in `pool::added`'s order, at
    /// the level the pool holds each.
    pub added: Vec<String>,
}

impl Dealt {
    /// The actors AP ids can name for this slot: the pool's, and the trap
    /// the room may send when the seed has traps.
    pub fn actors(&self) -> Vec<&str> {
        let pool = self.pool.iter().map(|a| same(a));
        let trap = (self.new_game.ice_traps != IceTraps::Off).then_some(ice_traps::POOLED);
        pool.chain(trap).collect()
    }

    /// The actor Link gets for each AP id this slot's items go by: the
    /// pool's and the trap's. With progressive items on, a line goes by
    /// its key level's id (`item_names::line`) and gives this seed's first level
    /// of it, which the hook climbs from: the Nut Bag (20) with its shuffle
    /// on, the (30) without, Double Magic alone with magic from the first
    /// magic item.
    pub fn by_id(&self, ids: &Ids) -> Result<HashMap<u64, &str>> {
        let mut out = ids.actors(self.actors());
        if !self.new_game.on.has(Setting::ProgressiveItems) {
            return Ok(out);
        }
        for actor in self.actors() {
            if let Some((_, key)) = item_names::line(actor)?
                && let Some(id) = ids.item_id(key)
            {
                out.insert(id, actor);
            }
        }
        Ok(out)
    }

    /// [`Dealt::by_id`] over every item the world names: the room can
    /// send one this slot never deals (a host's `/send`, AP's start
    /// inventory), and Link gets it as itself.
    pub fn any_by_id(&self, ids: &Ids) -> Result<HashMap<u64, &str>> {
        let mut out: HashMap<u64, &str> = named_by_id(ids);
        out.extend(self.by_id(ids)?);
        Ok(out)
    }

    pub fn new(romfs: &Romfs, settings: &Settings) -> Result<Self> {
        Self::of(romfs, crate::holders::roster::all(romfs)?, settings)
    }

    /// [`Dealt::new`] from every check, as [`crate::holders::roster::all`] gives them.
    pub fn of(romfs: &Romfs, all: Vec<ItemCheck>, settings: &Settings) -> Result<Self> {
        // Every world has Saria's and Zelda's ocarinas as locations,
        // whatever NPC Gifts says.
        let new_game = NewGame {
            keep_gifts: false,
            ..crate::start_edits::new_game(settings)?
        };
        let checks = crate::holders::roster::dealt_of(romfs, all, &new_game)?;
        let fixed = Fixed::new();
        let deal = shuffle::deal(&checks, &fixed, &new_game)?;
        let pool: Vec<String> = deal.items.iter().map(|i| i.to_string()).collect();
        let mut before = pool.clone();
        for (item, rupee) in &deal.traded {
            let at = before.iter().position(|i| i == item);
            let at = at.with_context(|| format!("{item} was traded in but isn't dealt"))?;
            before[at] = rupee.to_string();
        }
        let added = deal.added.iter().map(|i| i.to_string()).collect();
        let free: BTreeSet<u64> = deal.free.iter().map(|c| c.hash).collect();
        let mut kept: HashMap<u64, String> = (deal.placed.iter())
            .map(|p| (p.check.hash, p.item.to_owned()))
            .collect();
        for c in checks.iter().filter(|c| !free.contains(&c.hash)) {
            kept.entry(c.hash)
                .or_insert_with(|| crate::keys::held(c).to_owned());
        }
        Ok(Self {
            new_game,
            checks,
            free,
            kept,
            pool,
            before,
            added,
        })
    }
}

/// Settings the base holds at their own value, whatever the app's default,
/// so a seed from an older world still opens: chests, Business Scrubs and the running
/// man's race are locations those worlds always held, and Link starts with
/// nothing.
pub fn pinned() -> Settings {
    Settings::from([
        (Setting::Chests, Value::Bool(true)),
        (Setting::Scrubs, Scrubs::All.into()),
        (Setting::RunningRace, Value::Bool(true)),
        (Setting::PackSizes, Sizes::Vanilla.into()),
        (Setting::StartInventory, Value::Object(Default::default())),
    ])
}

/// The base settings: the pinned ones, then every other exposed toggle off
/// and every split's parts at their first value, so a seed at the split's
/// option deals the same each build.
pub fn base() -> Settings {
    let defs = schema();
    let mut s = pinned();
    for id in exposed() {
        if let Some(d) = defs.iter().find(|d| d.id == id)
            && let Kind::Toggle { .. } = d.kind
        {
            s.or_set(id, false);
        }
    }
    for (id, among) in parts() {
        s.set(id, among[0]);
    }
    s
}

/// Each [`SPLIT`]'s parts, with what each takes.
pub fn parts() -> impl Iterator<Item = (Id, &'static [&'static str])> {
    (SPLIT.iter())
        .flat_map(|&(Pick(id, _), parts, among)| (1..=parts).map(move |n| (Id::Part(id, n), among)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With every option at its base, the world still shuffles chests.
    #[test]
    fn every_archipelago_seed_is_a_randomizer() {
        assert!(crate::settings::randomized(&base()));
    }

    /// With progressive items on, a received line gives the seed's own
    /// first level of it, which the hook climbs from.
    #[test]
    fn a_line_s_id_gives_the_seed_s_first_level() {
        use crate::known::{Name, item};

        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let ids = Ids::load().unwrap();
        let gives = |on: &[Setting], key: &Name| {
            let mut settings = base();
            for &id in [Setting::ProgressiveItems, Setting::NpcGifts]
                .iter()
                .chain(on)
            {
                settings.set(id, true);
            }
            let dealt = Dealt::new(&romfs, &settings).unwrap();
            let id = ids.item_id(key.get()).unwrap();
            dealt.by_id(&ids).unwrap()[&id].to_owned()
        };
        let (nuts, meter) = (item::NUT_BAG_MEDIUM, crate::magic::meter::METER);
        assert_eq!(gives(&[], nuts), nuts.get());
        assert_eq!(
            gives(&[Setting::ShuffleNutBag], nuts),
            item::NUT_BAG_SMALL.get()
        );
        assert_eq!(gives(&[], meter), meter.get());
        // Progressive items keep the meter in the line even with the
        // setting on, so the line's first level is the meter.
        assert_eq!(gives(&[Setting::ShuffleMagicMeter], meter), meter.get());
    }
}
