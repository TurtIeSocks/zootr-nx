//! The words a room's rules name that something else in the rooms has
//! to give: a flag a `[[flag]]` sets, a ride a `[[bean]]` plants, and the
//! water a place's `[water]` has the level of.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};

use super::tree::{Place, place_of};
use super::{BEAN, Entry, Expr, RoomFile, Spots, WATER};

/// The flags `expr` names, by hash.
pub(super) fn flags_named(expr: &Expr, out: &mut Vec<u32>) {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| flags_named(e, out)),
        Expr::Word(w) => out.extend(
            w.strip_prefix("flag:")
                .and_then(crate::rules::lang::flag_hash),
        ),
    }
}

/// Each `(node, what, hash)` an entry of yours names: some flag entry in
/// its dungeon, placed or not, sets it.
pub(super) fn check_named(
    rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>,
    named: Vec<(String, String, u32)>,
) -> Result<()> {
    for (node, what, hash) in named {
        let set = (rooms.range((node.clone(), 0)..=(node, u32::MAX)))
            .flat_map(|(_, (file, spots))| file.flag.iter().chain(&spots.flag))
            .any(|f| f.hash == hash);
        ensure!(
            set,
            "{what} needs flag #{hash:08x}, which no [[flag]] in its dungeon sets"
        );
    }
    Ok(())
}

/// The `bean:` words `expr` names.
fn beans_named<'e>(expr: &'e Expr, out: &mut Vec<&'e str>) {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| beans_named(e, out)),
        Expr::Word(w) if w.starts_with(BEAN) => out.push(w),
        Expr::Word(_) => {}
    }
}

/// Each ride a link names grows from a soil some `[[bean]]` plants: the
/// soil in the child's map, the ride in the adult's. No two soils share a
/// name.
pub(super) fn check_beans(rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
    let mut planted: BTreeMap<String, u64> = BTreeMap::new();
    for bean in rooms.values().flat_map(|(file, _)| &file.bean) {
        let soil = *planted.entry(bean.word()).or_insert(bean.soil);
        ensure!(
            soil == bean.soil,
            "soils {soil} and {} are both {}",
            bean.soil,
            bean.word()
        );
    }
    for ((node, n), (file, _)) in rooms {
        for l in &file.link {
            let mut named = vec![];
            beans_named(&l.expr, &mut named);
            for word in named {
                ensure!(
                    planted.contains_key(word),
                    "{node} room {n}: {} needs {word}, which no [[bean]] plants",
                    l.key()
                );
            }
        }
    }
    Ok(())
}

/// The `water:` words `expr` names, by level.
/// Each `water:` word in an exit, a ride, an inside, an alternative, a
/// source or a region's link names a level of the water of the place
/// holding the map it stands in.
pub(in crate::rules) fn check_book_water(book: &crate::rules::Book) -> Result<()> {
    let node = |word: &str| crate::rules::vocab::node(word).unwrap_or_else(|_| word.to_owned());
    let regions = (book.regions.iter()).flat_map(|r| {
        let map = node(&r.map);
        (r.link.iter()).map(move |l| (map.clone(), &l.expr, &l.origin))
    });
    let places = (book.insides.iter().chain(&book.alternatives))
        .map(|p| (p.place.clone(), &p.expr, &p.origin));
    let rules = (book
        .exits
        .iter()
        .map(|e| (e.from.clone(), &e.expr, &e.origin)))
    .chain(
        book.rides
            .iter()
            .map(|r| (r.from.clone(), &r.expr, &r.origin)),
    )
    .chain(
        book.sources
            .iter()
            .map(|s| (s.place.clone(), &s.expr, &s.origin)),
    )
    .chain(places)
    .chain(regions);
    for (map, expr, origin) in rules {
        let levels = (place_of(&book.places, &map).and_then(|p| p.water.as_ref()))
            .map_or(&[][..], |w| &w.levels[..]);
        let mut named = vec![];
        waters_named(expr, &mut named);
        for level in named {
            ensure!(
                levels.iter().any(|l| l == level),
                "{origin}: needs {WATER}{level}, a level the water of {map}'s place lacks"
            );
        }
    }
    Ok(())
}

fn waters_named<'e>(expr: &'e Expr, out: &mut Vec<&'e str>) {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| waters_named(e, out)),
        Expr::Word(w) => out.extend(w.strip_prefix(WATER)),
    }
}

/// Whether `expr` names a `water:` word: met at some levels alone.
pub fn names_water(expr: &Expr) -> bool {
    let mut named = vec![];
    waters_named(expr, &mut named);
    !named.is_empty()
}

/// Each `water:` word a room's rules name, and each `[[level]]` it holds,
/// names a level of its own place's `[water]`: none outside a place with
/// one, and no level it lacks.
pub(super) fn check_water(
    rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>,
    places: &[Place],
) -> Result<()> {
    for ((node, n), (file, spots)) in rooms {
        let levels = (place_of(places, node).and_then(|p| p.water.as_ref()))
            .map_or(&[][..], |w| &w.levels[..]);
        let has = |level: &str| levels.iter().any(|l| l == level);
        let rules = (file.link.iter().map(|e| (e.key(), &e.expr)))
            .chain(file.check.iter().map(|e| (e.key(), &e.expr)))
            .chain(file.flag.iter().map(|e| (e.key(), &e.expr)))
            .chain(file.bean.iter().map(|e| (e.key(), &e.expr)))
            .chain(file.rupee.iter().map(|e| (e.key(), &e.expr)))
            .chain(file.level.iter().map(|e| (e.key(), &e.expr)))
            .chain(spots.link.iter().map(|e| (e.key(), &e.expr)))
            .chain(spots.flag.iter().map(|e| (e.key(), &e.expr)));
        for (key, expr) in rules {
            let mut named = vec![];
            waters_named(expr, &mut named);
            for level in named {
                ensure!(
                    has(level),
                    "{node} room {n}: {key} needs {WATER}{level}, a level its place's water lacks"
                );
            }
        }
        for l in &file.level {
            ensure!(
                has(&l.level),
                "{}: {} sets the water to `{}`, a level its place's water lacks",
                l.origin,
                l.key(),
                l.level
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::load::load;
    use super::super::load::tests::{BASE, PARTS, SPOTS, base, hand, k, loaded, mine, placed};
    use super::super::tree::tests::split;
    use super::check_book_water;
    use crate::rules::Book;
    use crate::rules::data::pairs;

    #[test]
    fn a_confirmed_entry_names_only_flags_its_dungeon_sets() {
        let unset = SPOTS.replace("flag:#1a2b3c4d", "flag:#0badf1a6");
        let err = loaded(&[base(BASE), mine(&unset)]).unwrap_err();
        assert!(
            format!("{err:#}").contains("no [[flag]] in its dungeon sets"),
            "{err:#}"
        );
        // A flag a confirmed entry places counts as set.
        let placed = SPOTS.replace("flag:#1a2b3c4d", "flag:#5e5e5e5e");
        loaded(&[base(BASE), mine(&placed)]).unwrap();
    }

    /// A ride's `bean:<name>` needs a soil some room plants, and the book
    /// reads it as the flag that planting gives. A soil goes by its name
    /// alone once it has one, and no other may take it.
    #[test]
    fn a_bean_ride_needs_its_soil_planted() {
        let ride = PARTS.replace("needs = \"hookshot\"", "needs = \"bean:fake-lake\"");
        let err = loaded(&[base(&ride)]).unwrap_err();
        assert!(format!("{err:#}").contains("no [[bean]] plants"), "{err:#}");
        let planted = format!(
            "{ride}\n[[bean]]\nsoil = 77\nname = \"fake-lake\"\npart = \"b\"\nneeds = \"magic-beans\"\nwhy = \"fake soil\"\n"
        );
        let rooms = loaded(&[base(&planted)]).unwrap();
        let bean = &rooms[0].file.bean[0];
        assert_eq!(
            (bean.word().as_str(), bean.part),
            ("bean:fake-lake", Some(k("b")))
        );
        assert_eq!(bean.place(), "Fake Lake");
        let twice = "\n[[bean]]\nsoil = 78\nname = \"fake-lake\"\nneeds = \"magic-beans\"\nwhy = \"fake soil\"\n";
        let err = loaded(&[base(&(planted + twice))]).unwrap_err();
        assert!(
            format!("{err:#}").contains("are both bean:fake-lake"),
            "{err:#}"
        );
        needs_names!();
        let mut book = Book::from_parts(&hand(), &placed(&[])).unwrap();
        book.rooms = rooms;
        let ctx = crate::rules::Ctx::for_checks();
        assert_eq!(
            book.resolve("bean:fake-lake", &ctx).unwrap(),
            crate::rules::Need::Flag("bean:fake-lake".into())
        );
        for typo in ["bean:77", "bean:fake-lak"] {
            assert!(book.resolve(typo, &ctx).is_err(), "{typo}");
        }
        assert_eq!(book.bean_in(77), "bean:fake-lake");
        assert_eq!(book.bean_in(79), "bean:79");
    }

    /// A fake dungeon with water at two levels, and `text` as room 4's
    /// derived files.
    fn watered(text: &str) -> anyhow::Result<Vec<super::super::Room>> {
        let place = "name = \"Deku Tree\"\nderived = true\nrooms = \"deku-tree\"\n\
                     [water]\nlevels = [\"low\", \"high\"]\nstart = \"high\"\n";
        let mut files = vec![("areas/deku-tree/place.toml".to_owned(), place.to_owned())];
        files.extend(split("areas/deku-tree/room-04", true, text));
        load(&pairs(&files)).map(|(rooms, _)| rooms)
    }

    /// A `water:` word names a level of its own place's water: none in a
    /// place with no `[water]`, and no level the place lacks.
    #[test]
    fn a_water_word_names_a_level_of_its_places_water() {
        let low = BASE.replace("needs = \"always\"", "needs = \"water:low\"");
        watered(&low).unwrap();
        let err = loaded(&[base(&low)]).unwrap_err();
        assert!(format!("{err:#}").contains("water:low"), "{err:#}");
        let shallow = BASE.replace("needs = \"always\"", "needs = \"water:shallow\"");
        let err = watered(&shallow).unwrap_err();
        assert!(format!("{err:#}").contains("water:shallow"), "{err:#}");
    }

    /// A `[[level]]` sets one of its place's levels, and names its part.
    #[test]
    fn a_level_marker_sets_one_of_its_places_levels() {
        let marker = |level: &str| {
            format!(
                "{PARTS}\n[[level]]\nlevel = \"{level}\"\nmarker = 9\npart = \"b\"\n\
                 needs = \"zeldas-lullaby\"\nwhy = \"a fake tablet\"\n"
            )
        };
        let rooms = watered(&marker("low")).unwrap();
        let l = &rooms[0].file.level[0];
        assert_eq!(
            (l.level.as_str(), l.marker, l.part),
            ("low", 9, Some(k("b")))
        );
        let err = watered(&marker("middle")).unwrap_err();
        assert!(format!("{err:#}").contains("`middle`"), "{err:#}");
        assert!(loaded(&[base(&marker("low"))]).is_err());
    }

    /// An exit's `water:` word names a level of its own map's place's
    /// water: one in the Water Temple may, one anywhere else may not.
    #[test]
    fn a_book_rules_water_word_names_a_level_of_its_maps_place() {
        use crate::rules::ExitRule;
        needs_names!();
        let mut book = Book::load().unwrap();
        check_book_water(&book).unwrap();
        let exit = |from: &str| ExitRule {
            from: from.into(),
            to: from.into(),
            added: false,
            needs: "water:low".into(),
            quest_gate_ok: None,
            expr: crate::rules::parse("water:low").unwrap(),
            origin: Default::default(),
        };
        book.exits.push(exit(crate::known::map::WATER_TEMPLE.get()));
        check_book_water(&book).unwrap();
        book.exits
            .push(exit(crate::known::map::INSIDE_THE_DEKU_TREE.get()));
        let err = check_book_water(&book).unwrap_err();
        assert!(format!("{err:#}").contains("water:low"), "{err:#}");
    }

    /// The book reads `water:<level>` as met in that level's copy alone,
    /// and unmet where no level is set; a level no place has fails.
    #[test]
    fn the_water_at_a_level_is_met_only_there() {
        use crate::rules::{Ctx, Need};
        needs_names!();
        let book = Book::load().unwrap();
        let ctx = Ctx::for_checks();
        assert_eq!(book.resolve("water:low", &ctx).unwrap(), Need::Never);
        let low = ctx.at_water(Some("low"));
        assert_eq!(book.resolve("water:low", &low).unwrap(), Need::Always);
        assert_eq!(book.resolve("water:middle", &low).unwrap(), Need::Never);
        assert!(book.resolve("water:shallow", &low).is_err());
    }
}
