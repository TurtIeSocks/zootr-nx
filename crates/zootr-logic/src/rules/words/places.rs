//! Places as people name them: a room by its own name, a hand region by
//! its area's and its own, an event by where this seed has it happen.

use super::super::rooms::{place_of, read_room_part};
use super::{Need, Words};
use crate::known::MapName;
use crate::logic::regions::{bare_map, map_of};
use crate::vocab::Deed;
use crate::world::alternative_map;

impl Words {
    /// The water level the part's copy `node` stands at, and its place's
    /// levels, in a place with water levels.
    pub fn water<'n>(&'n self, node: &'n str) -> Option<(&'n str, &'n [String])> {
        let map = map_of(node);
        let water = place_of(&self.book.places, map)?.water.as_ref()?;
        let level = node.split_once(crate::logic::LEVEL);
        Some((
            level.map_or(water.start.as_str(), |(_, l)| l),
            &water.levels,
        ))
    }

    /// What swaps in the map the place `node` stands in: the bosses beaten
    /// before Kakariko burns. None for a map that's always there.
    pub fn swapped_in(&self, node: &str) -> Option<Need> {
        let map = map_of(node);
        let rule = (self.book.alternatives.iter())
            .find(|a| alternative_map(&MapName::of(&a.place)).get() == map)?;
        self.book.need(&rule.expr, &self.ctx).ok()
    }

    /// A place as the check panel names it: a dungeon room by its own
    /// name (`Scrub Before Slingshot`), with the water's level in a place
    /// with water levels (`Map Room (the water at low)`), a named zone of
    /// an overworld map by its name ([`Words::zone`]), anything else by its
    /// area's.
    pub fn place(&self, node: &str) -> String {
        let (map, part) = node
            .split_once('#')
            .map_or((node, None), |(m, p)| (m, Some(p)));
        let number = part.and_then(|p| p.get(..2)?.parse::<u32>().ok());
        let room = number.and_then(|n| {
            (self.book.rooms.iter())
                .find(|r| r.node == map && r.file.room == n && !r.file.name.is_empty())
        });
        match room {
            Some(room) if room.is_map() => self.zone(node).unwrap_or_else(|| self.area(node)),
            Some(room) => match self.water(node) {
                Some((level, _)) => format!("{} ({})", room.file.name, water_word(level)),
                None => room.file.name.clone(),
            },
            None => self.area(node),
        }
    }

    /// The name an overworld map gives the zone the place `node` is, as a
    /// title: `The Lab's Pool`. None for a zone with no name, and for a
    /// dungeon's room, which goes by its own.
    pub fn zone(&self, node: &str) -> Option<String> {
        let (map, part) = node.split_once('#')?;
        let (number, key) = read_room_part(part)?;
        let room = (self.book.rooms.iter()).find(|r| r.node == map && r.file.room == number)?;
        let names = room.is_map().then(|| room.file.part_names())?;
        names.get(&key).map(|name| super::title(name))
    }

    /// The area a place stands in, by its `areas/<area>` folder's name:
    /// `Dodongo's Cavern` for any of its rooms. A place no map lists reads
    /// by the ledger's id for it, its folder and an age:
    /// `hyrule-field-adult`.
    pub fn area(&self, node: &str) -> String {
        let map = map_of(node);
        self.area_of(node)
            .unwrap_or_else(|| crate::vocab::place_path(map))
    }

    /// [`Words::area`], None for a place no area holds: a boss's room,
    /// which stands wherever its door is.
    pub fn area_of(&self, node: &str) -> Option<String> {
        let map = map_of(node);
        if let Some(place) = place_of(&self.book.places, map) {
            return Some(place.name.clone());
        }
        let id = crate::vocab::place_path(map);
        let folder = bare_map(&id);
        (self.book.places.iter())
            .find(|p| p.folder == folder)
            .map(|p| p.name.clone())
    }

    /// Names each event and boss defeat by its word and where this seed's
    /// world has it happen: `Beat King Dodongo (Dodongo's Cavern)`. `at`
    /// gives each one's item id and the areas it happens in.
    pub fn place_events(&mut self, at: impl IntoIterator<Item = (String, Vec<String>)>) {
        for (item, areas) in at {
            let Some(deed) = Deed::from_id(&item) else {
                continue;
            };
            let deed = self.label(&deed.to_string());
            let label = format!("{deed} ({})", areas.join(" or "));
            self.labels.insert(item, label);
        }
    }
}

/// A `water:<level>` word as a player says it: `the water at low`.
pub fn water_word(level: &str) -> String {
    format!("the water at {level}")
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ITEMS, words};
    use super::*;
    use crate::rule_shapes::PlaceRule;
    use crate::rules::files::ABILITIES;
    use crate::rules::parse;
    use crate::world::Era;

    #[test]
    fn a_swapped_map_asks_for_what_swaps_it_in() {
        needs_names!();
        let mut w = words(&[(ABILITIES, ITEMS)]);
        let rule = PlaceRule {
            place: "FakeHill".into(),
            needs: String::new(),
            expr: parse("bow").unwrap(),
            origin: Default::default(),
        };
        let book = std::sync::Arc::get_mut(&mut w.book).unwrap();
        book.alternatives.push(rule);
        let hill = alternative_map(&MapName::of("FakeHill"));
        let swap = w.swapped_in(&format!("{hill}#02a")).unwrap();
        assert_eq!(w.items_at(&swap, Era::Adult).as_deref(), Some("Bow"));
        assert_eq!(w.swapped_in("FakeHill#02a"), None);
    }

    #[test]
    fn a_water_word_reads_as_the_water_at_its_level() {
        assert_eq!(water_word("low"), "the water at low");
    }
}
