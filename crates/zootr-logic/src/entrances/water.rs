//! Zora's River's water beside its land. The river meets Hyrule Field at one
//! place, but the game gives the water a door of its own there, on each side.
//! A player sees one entrance, so the water leads where the land does.

use super::{Kind, Table};
use crate::known::{Name, field};

/// Where each water exit lands, and where the land exit beside it does.
const WATER: [(&Name, &Name); 2] = [
    (
        field::ZORA_RIVER_ENTRANCE_UNDER_WATER,
        field::ZORA_RIVER_ENTRANCE,
    ),
    (
        field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER_UNDER_WATER,
        field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER,
    ),
];

/// Where the land exit beside a water exit landing at `start` lands.
pub(super) fn dry(start: &str) -> Option<&'static str> {
    let (_, land) = WATER.iter().find(|(water, _)| water.get() == start)?;
    Some(land.get())
}

impl Table {
    /// The water exit beside exit `i`.
    pub fn water_beside(&self, i: usize) -> Option<usize> {
        self.of_kind(Kind::Water)
            .find(|&w| self.beside_water(w) == Some(i))
    }

    /// The land exit beside water exit `w`, `None` for any other exit.
    pub fn beside_water(&self, w: usize) -> Option<usize> {
        let water = self.exit(w);
        let land = dry(water.start())?;
        (self.of_kind(Kind::Overworld)).find(|&i| {
            let e = self.exit(i);
            e.from == water.from && e.start() == land
        })
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::{Byml, Fields};

    use super::super::roll::tests::overworld;
    use super::super::table::field_of;
    use super::super::{
        BLOCK, Entrances, Exit, Shuffle, door_of_actor, fixture::files, public, rewrite,
    };
    use super::*;
    use crate::checks::{actors, load_banc, str_field};
    use crate::known::map;
    use crate::rng::Rng;
    use crate::world::Era;

    fn table() -> Option<Table> {
        Some(Table::read(&crate::game::dev_dump()?).unwrap())
    }

    #[test]
    fn the_river_has_water_beside_its_land_each_way() {
        let Some(table) = table() else { return };
        let water: Vec<usize> = table.of_kind(Kind::Water).collect();
        assert_eq!(water.len(), 2);
        let back = |i: usize| table.exit(i).pair.unwrap();
        for w in water {
            let land = table.beside_water(w).unwrap();
            assert_eq!(table.water_beside(land), Some(w));
            assert_eq!(table.water_beside(back(land)), Some(back(w)));
            for era in Era::BOTH {
                assert_eq!(table.exit(w).map(era), table.exit(land).map(era));
            }
        }
    }

    #[test]
    fn the_water_leads_where_the_land_does() {
        let Some(table) = table() else { return };
        for decoupled in [false, true] {
            let shuffle = overworld(decoupled);
            let shuffled = shuffle.shuffled(&table).unwrap();
            for seed in 0..20 {
                let e = Entrances::roll(&table, shuffle, &[], &mut Rng::new(seed)).unwrap();
                for w in table.of_kind(Kind::Water) {
                    let land = &table.exit(table.beside_water(w).unwrap()).id;
                    let water = &table.exit(w).id;
                    assert_eq!(e.target(water), e.target(land));
                    assert!(!shuffled.contains(&w), "{water} is no way of its own");
                    let unknown = Entrances::known(&table, &shuffle, &[]).unwrap();
                    assert!(unknown.hidden(water) && unknown.hidden(land));
                    let open = Entrances::opened(&table, shuffle).unwrap();
                    assert_eq!(open.targets(water), open.targets(land));
                }
                let pins = e.pins(&table, shuffle).unwrap();
                assert_eq!(Entrances::all_pinned(&table, shuffle, &pins).unwrap(), e);
            }
        }
    }

    /// A seed made when the water rolled by itself is built again as it was.
    #[test]
    fn a_layout_that_names_the_water_keeps_it_apart() {
        let Some(table) = table() else { return };
        for decoupled in [false, true] {
            let old = Shuffle {
                water_apart: true,
                ..overworld(decoupled)
            };
            let e = Entrances::roll(&table, old, &[], &mut Rng::new(3)).unwrap();
            let now = overworld(decoupled);
            let every = old.shuffled(&table).unwrap();
            let id = |i: usize| table.exit(i).id.as_str();
            let pins: Vec<String> = (every.iter())
                .map(|&i| format!("{}={}", public(id(i)), public(e.target(id(i)))))
                .collect();
            let pinned = Entrances::all_pinned(&table, now, &pins).unwrap();
            let rows: Vec<_> = every.iter().map(|&i| (id(i), e.target(id(i)))).collect();
            let known = Entrances::known(&table, &now, &rows).unwrap();
            for (&i, (exit, target)) in every.iter().zip(&rows) {
                assert_eq!(pinned.target(exit), *target);
                assert_eq!(known.target(exit), *target);
                assert!(!known.hidden(exit), "{i}");
            }
            assert_eq!(
                pinned.pins(&table, now).unwrap(),
                e.pins(&table, old).unwrap()
            );
        }
    }

    /// The game lands a swimmer at the spot's name with this after it.
    const SURFACE: &str = "_Air";

    #[test]
    fn a_door_lands_a_swimmer_at_the_surface_only_where_there_is_one() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let table = Table::read(&romfs).unwrap();
        let spots = zootr_raw::arrivals::arrivals(&romfs).unwrap();
        let air = BLOCK.iter().position(|k| *k == field::IS_CHANGABLE_AIR_POS);
        let mut surfaces = 0;
        let moves = |e: &&Exit| e.kind != Kind::Fixed;
        for exit in table.exits().iter().filter(moves) {
            for era in Era::BOTH {
                let block = exit.landing(era);
                if block[air.unwrap()].is_none() {
                    continue;
                }
                let spot = field_of(block, field::NEXT_START_POS_NAME).unwrap();
                let map = exit.lands_at(era, era).unwrap().0;
                let surface = format!("{spot}{SURFACE}");
                assert!(spots[map.get()].contains_key(&surface), "{}", exit.id);
                surfaces += 1;
            }
        }
        assert!(surfaces > 0);

        // Doors left where they are keep it.
        let airs = |root: &Byml| -> Vec<bool> {
            let doors = actors(root).unwrap().iter().filter_map(door_of_actor);
            (doors.map(|d| d.look(field::IS_CHANGABLE_AIR_POS).is_some())).collect()
        };
        for file in crate::checks::banc_files(&romfs).unwrap() {
            let mut doc = load_banc(&romfs, &file).unwrap();
            let was = airs(&doc.root);
            rewrite(&file, &mut doc.root, &Entrances::default(), &table).unwrap();
            assert_eq!(airs(&doc.root), was, "{file}");
        }

        // The river's way out, led to the Market, drops it.
        let river = table.of_kind(Kind::Water).find(|&w| {
            table.exit(w).start() == field::HYRULE_FIELD_FRONT_OF_ZORA_RIVER_UNDER_WATER.get()
        });
        let land = table.exit(table.beside_water(river.unwrap()).unwrap());
        let led = Entrances::led(&table, &[(land.id.as_str(), "hyrule-field>market")]);
        let market = table.exit(table.resolve("hyrule-field>market").unwrap());
        let mut doors = 0;
        for map in [map::ZORA_RIVER_CHILD, map::ZORA_RIVER_ADULT] {
            for file in files(&romfs, map) {
                let mut doc = load_banc(&romfs, &file).unwrap();
                rewrite(&file, &mut doc.root, &led, &table).unwrap();
                for d in actors(&doc.root).unwrap().iter().filter_map(door_of_actor) {
                    if str_field(d, field::NEXT_START_POS_NAME) == Some(market.start()) {
                        assert!(d.look(field::IS_CHANGABLE_AIR_POS).is_none());
                        doors += 1;
                    }
                }
            }
        }
        assert_eq!(doors, 4, "the land's door and the water's, at each age");
    }
}
