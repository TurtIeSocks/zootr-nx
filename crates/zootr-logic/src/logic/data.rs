//! What the world reads from the game, once for every seed with the same
//! checks.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use anyhow::Result;
use ounce_romfs::Romfs;

use super::exits;
use super::rooms::RoomPlaces;
use super::scan::Scan;
use crate::checks::ItemCheck;
use crate::gates;
use crate::holders::{cows, shops};
use crate::known::{MapName, actor, map};
use crate::rules::Book;
use crate::tools::Tools;
use crate::world::{self, Era};

/// What the world reads from the game: the same for every seed with the
/// same checks, so a seed that rolls new doors reads it once.
#[derive(Clone)]
pub struct Data<'a> {
    pub(super) tools: Tools<'a>,
    /// Shared by every copy [`Data::only`] makes: nothing changes it.
    pub(super) scan: Arc<Scan>,
    /// Each map with an alternative, and the flag that swaps it in.
    pub(super) alternatives: BTreeMap<MapName, String>,
    /// The game's, and the boss doors' and grottos' made ones.
    pub(super) exits: BTreeSet<world::Exit>,
    pub(super) table: crate::entrances::Table,
    pub(super) gates: BTreeMap<u64, String>,
    pub(super) creation_ages: HashMap<String, HashMap<u64, Era>>,
    pub(super) shop_slots: Vec<shops::Slot>,
    pub(super) cows: Vec<cows::Cow>,
}

impl<'a> Data<'a> {
    /// For each target of the table, the ages whose map has the arrival an
    /// exit of their own era taking it lands them at: logic leads every
    /// other age nowhere.
    pub fn arrives(&self) -> Vec<Vec<Era>> {
        let arrivals = exits::arrivals(&self.exits);
        let ages = |t| {
            (Era::BOTH.into_iter())
                .filter(|&era| exits::arrival(t, era, era, &arrivals).is_some())
                .collect()
        };
        self.table.exits().iter().map(ages).collect()
    }

    /// Where each live room's parts stand, by the exits that land in them.
    pub fn rooms(&self, book: &Book) -> Result<RoomPlaces> {
        RoomPlaces::new(&book.rooms, &book.places, &self.exits)
    }

    pub fn read(romfs: &'a Romfs, checks: &[ItemCheck]) -> Result<Self> {
        let (shops, cows) = kinds(checks);
        Self::read_kinds(romfs, shops, cows)
    }

    /// The data for any checks, for many seeds to share through
    /// [`Data::only`].
    pub fn every(romfs: &'a Romfs) -> Result<Self> {
        Self::read_kinds(romfs, true, true)
    }

    /// This data as [`Data::read`] gives it for `checks`.
    pub fn only(&self, checks: &[ItemCheck]) -> Self {
        let mut out = self.clone();
        let (shops, cows) = kinds(checks);
        if !shops {
            out.shop_slots.clear();
        }
        if !cows {
            out.cows.clear();
        }
        out
    }

    fn read_kinds(romfs: &'a Romfs, shops: bool, cows: bool) -> Result<Self> {
        let mut tools = Tools::new(romfs);
        let scan = Scan::read(romfs, &mut tools)?;
        let spirit = map::SPIRIT_TEMPLE;
        let spirit_file = crate::placed::static_file(spirit, spirit);
        let lobby_pots = gates::creation_ages(romfs, &spirit_file, actor::OBJ_POT_A_05)?;
        let table = crate::entrances::Table::read(romfs)?;
        let alternatives = world::alternatives(romfs)?;
        let data = Self {
            tools,
            scan: Arc::new(scan),
            exits: (world::exits(romfs)?.into_iter())
                .chain(crate::entrances::boss::exits())
                .chain(made_exits(&table, &alternatives))
                .collect(),
            alternatives,
            table,
            gates: gates::gates(romfs)?,
            creation_ages: HashMap::from([(spirit_file, lobby_pots)]),
            shop_slots: match shops {
                true => shops::slots(romfs)?,
                false => Vec::new(),
            },
            cows: match cows {
                true => cows::find(romfs)?,
                false => Vec::new(),
            },
        };
        data.lands_by_age()?;
        Ok(data)
    }

    /// Refuses a target that lands an era nowhere, or in the other era's
    /// map, where every door after reads the wrong age (landing by age):
    /// its arrival needs a counterpart.
    fn lands_by_age(&self) -> Result<()> {
        use crate::entrances::Kind;
        let mut wrong = Vec::new();
        for (t, arrives) in self.table.exits().iter().zip(self.arrives()) {
            // A grotto lands Link only in the maps whose files place it.
            if matches!(t.kind, Kind::Fixed | Kind::Grotto(_)) {
                continue;
            }
            for era in Era::BOTH {
                let lands = t.lands_at(era, era).filter(|_| arrives.contains(&era));
                let Some((map, _)) = lands else {
                    wrong.push(format!("{} lands {era} Link nowhere", t.id));
                    continue;
                };
                if !world::eras_of(&map).contains(&era) {
                    wrong.push(format!(
                        "{} lands {era} Link in {map}, the other age's map",
                        t.id
                    ));
                }
            }
        }
        anyhow::ensure!(
            wrong.is_empty(),
            "give each a counterpart: {}",
            wrong.join(", ")
        );
        Ok(())
    }
}

/// Each door the writer makes, a grotto's hole and leaf and a house's two
/// ways, as the exits the game's data would have for them: in each era's map
/// of its folder and that map's `_Alternative`, leading where the table's
/// exit does. A house one age's map lacks has them there too, for the spot
/// outside its door: its room file places no door to take.
fn made_exits<'t>(
    table: &'t crate::entrances::Table,
    alternatives: &'t BTreeMap<MapName, String>,
) -> impl Iterator<Item = world::Exit> + 't {
    let made = (table.exits().iter()).filter(|e| super::rooms::is_made(e.kind));
    made.flat_map(move |exit| {
        let leads = Era::BOTH
            .into_iter()
            .filter_map(move |era| Some((era, exit.leads(era)?)));
        leads.flat_map(move |(era, (to, start))| {
            let alternative = alternatives
                .contains_key(&to)
                .then(|| world::alternative_map(&to));
            let from = std::iter::once(to).chain(alternative);
            from.map(move |from| world::Exit {
                from,
                era,
                to,
                to_start: start.to_owned(),
                name: Some(exit.name.clone()),
                presence: None,
            })
        })
    })
}

/// Whether `checks` hold a shop's and a cow's, whose data the world reads
/// only then.
fn kinds(checks: &[ItemCheck]) -> (bool, bool) {
    (
        checks.iter().any(shops::is_shop),
        checks.iter().any(cows::is_cow),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entrances::Kind;
    use crate::known::{Name, field};

    /// Landings an era's map lacks that need no borrowed one. Jabu-Jabu's
    /// way out for adult: the Adult Jabu-Jabu setting writes that arrival
    /// into the adult fountain, and with it off the game lands adult at the
    /// one from Zora's Domain, in the same part of the map. A borrowed
    /// landing is fixed for every seed, so it would hide the setting's.
    const UNBORROWED: [(&Name, Era); 1] =
        [(field::ZORA_FOUNTAIN_FROM_INSIDE_JABU_JABU_BELLY, Era::Adult)];

    /// Every target a shuffle can move lands each age at a spot its map
    /// has, or borrows a counterpart's (`entrances::table::by_age`): the
    /// child fountain has no arrival from the Ice Cavern.
    #[test]
    fn every_target_lands_each_age_at_a_spot_its_map_has() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let data = Data::every(&romfs).unwrap();
        let made: BTreeSet<_> = (crate::entrances::boss::exits())
            .chain(made_exits(&data.table, &data.alternatives))
            .map(|e| (e.to.to_string(), e.to_start))
            .collect();
        let mut missing = Vec::new();
        // A grotto lands Link only in the maps whose files place it.
        let shuffles = |kind| !matches!(kind, Kind::Fixed | Kind::Grotto(_));
        for t in data.table.exits().iter().filter(|t| shuffles(t.kind)) {
            for era in Era::BOTH {
                let (map, spot) = t.lands_at(era, era).unwrap();
                let spot_at = (map.to_string(), spot.to_owned());
                if !data.scan.starts.contains(&spot_at) && !made.contains(&spot_at) {
                    missing.push((t.start().to_owned(), era));
                }
            }
        }
        let unborrowed = UNBORROWED.map(|(t, era)| (t.get().to_owned(), era));
        assert_eq!(missing, unborrowed);
    }
}
