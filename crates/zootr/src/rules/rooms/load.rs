//! Room files loaded: at each leaf, your entries laid over its derived
//! ones, each rule parsed, each part and flag a file names checked.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};

use super::layer::{Found, lay_leaf};
use super::tree::{self, Place, Tree};
use super::{Entry, Expr, MAIN, Overruled, Room, RoomFile, Spots, areas, folder, part_of};
use crate::rules::{defeat, parse, vocab};

pub(in crate::rules) fn unique<T: Entry>(list: &[T]) -> Result<()> {
    let mut seen = BTreeMap::new();
    for e in list {
        if let Some(other) = seen.insert(e.key(), e.origin()) {
            bail!("two entries for {}, at {other} and {}", e.key(), e.origin());
        }
    }
    Ok(())
}

/// Each part `file` names is one of its room's parts, and each link's
/// far part one of its far room's.
fn check_parts(rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
    for ((node, n), (file, _)) in rooms {
        let own = file.parts();
        let at = || format!("{node} room {n}");
        ensure!(
            own.len() == file.part.len() + 1,
            "{}: a part key twice, or `{MAIN}`, the main part's",
            at()
        );
        let named = (file.check.iter().map(|c| (c.key(), c.part)))
            .chain(file.flag.iter().map(|f| (f.key(), f.part)))
            .chain(file.bean.iter().map(|b| (b.key(), b.part)))
            .chain(file.rupee.iter().map(|r| (r.key(), r.part)))
            .chain(file.level.iter().map(|l| (l.key(), l.part)))
            .chain(
                file.exit
                    .iter()
                    .chain(&file.arrival)
                    .map(|s| (s.key(), s.part)),
            )
            .chain((file.grotto.iter()).flat_map(|g| {
                (g.parts.iter()).map(|&p| (format!("grotto at {}", g.mouth), Some(p)))
            }));
        for (key, part) in named {
            let p = part_of(part);
            ensure!(
                own.contains(&p),
                "{}: {key} is in part {p}, which the room doesn't have",
                at()
            );
        }
        for l in &file.link {
            ensure!(
                own.contains(&l.from),
                "{}: {} leaves part {}, which the room doesn't have",
                at(),
                l.key(),
                l.from
            );
            if let Some((far, _)) = rooms.get(&(node.clone(), l.to)) {
                ensure!(
                    far.parts().contains(&l.to_part),
                    "{}: {} goes to a part room {} doesn't have",
                    at(),
                    l.key(),
                    l.to
                );
            }
        }
    }
    Ok(())
}

pub(in crate::rules) fn rule(needs: &str) -> Result<Expr> {
    let mut expr = parse(needs)?;
    vocab::words(&mut expr)?;
    super::locks::shaped(&expr)?;
    Ok(expr)
}

/// Check `file`'s keys are unique and its knowledge well shaped, and parse
/// each of its rules.
pub(super) fn parse_rules(file: &mut RoomFile) -> Result<()> {
    unique(&file.link)?;
    unique(&file.spot_link)?;
    // A check may stand in several parts, once in each.
    let mut seen = BTreeSet::new();
    for c in &file.check {
        ensure!(
            seen.insert((c.hash, c.part)),
            "{}: two entries for {}",
            c.origin,
            c.key()
        );
    }
    unique(&file.flag)?;
    unique(&file.knowledge)?;
    unique(&file.bean)?;
    unique(&file.rupee)?;
    unique(&file.level)?;
    fn at<T: Entry>(e: &T) -> String {
        format!("{}: {}", e.origin(), e.key())
    }
    for k in &file.knowledge {
        k.shaped().with_context(|| at(k))?;
    }
    for p in &file.part {
        p.outlined().with_context(|| p.origin.to_string())?;
    }
    for l in &mut file.link {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
        if l.off {
            l.expr = Expr::Word(crate::rules::NEVER.to_owned());
        }
    }
    for l in &mut file.spot_link {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
    }
    for c in &mut file.check {
        ensure!(
            c.own() == !c.why.is_empty(),
            "{}: `needs` and `why` come together, or neither for its kind's need",
            at(c)
        );
        if !c.own() {
            continue;
        }
        c.expr = rule(&c.needs).with_context(|| at(c))?;
        defeat::scope(&mut c.expr, &c.hash.to_string());
    }
    for f in &mut file.flag {
        f.expr = rule(&f.needs).with_context(|| at(f))?;
        let asks = defeat::scope(&mut f.expr, &defeat::flag_scope(f.hash));
        ensure!(
            asks || f.defeats.is_empty(),
            "{}: `defeats` without `defeat`",
            at(f)
        );
    }
    for b in &mut file.bean {
        b.expr = rule(&b.needs).with_context(|| at(b))?;
    }
    for r in &mut file.rupee {
        r.expr = rule(&r.needs).with_context(|| at(r))?;
    }
    for l in &mut file.level {
        l.expr = rule(&l.needs).with_context(|| at(l))?;
    }
    Ok(())
}

/// Every check of `file` has a rule of its own: only a moved place's
/// drawn file leaves one to its kind (hand-owned places spec, A1).
pub(super) fn own_rules(file: &RoomFile) -> Result<()> {
    match file.check.iter().find(|c| !c.own()) {
        Some(c) => bail!(
            "{}: {} has no `needs`: only a moved place's drawn check takes its kind's",
            c.origin,
            c.key()
        ),
        None => Ok(()),
    }
}

/// Every room, yours over derived, each rule parsed, and the places
/// they're in. "Yours beats derived. Deeper beats shallower": at a leaf,
/// each key holds the deepest of your entries from the leaf up to its
/// place, else the leaf's derived entry (logic layout spec).
pub(in crate::rules) fn load(files: &[(&str, &str)]) -> Result<(Vec<Room>, Vec<Place>)> {
    let tree = Tree::read(files)?;
    let mut rooms: BTreeMap<(String, u32), (RoomFile, Spots)> = BTreeMap::new();
    let mut numbered = vec![];
    for leaf in &tree.leaves {
        let at = || leaf.path.clone();
        let derived = tree.derived(&leaf.path);
        ensure!(
            derived.iter().any(|(_, _, kind)| *kind == "spots"),
            "{}: no baseline spots ({}, or {} in a drawn place), which every room has",
            leaf.path,
            tree::DERIVED,
            tree::DRAWN
        );
        let (_, mut file) = tree::room(leaf.number, &derived).with_context(at)?;
        file.name = tree::room_name(&leaf.path, Some(&leaf.node));
        // Derive never writes a name: it's in a checks.toml, or a label.
        if let Some(c) = file.check.iter().find(|c| !c.name.is_empty()) {
            bail!(
                "{}: check {} has a name, which derive doesn't write",
                c.origin,
                c.hash
            );
        }
        parse_rules(&mut file).with_context(at)?;
        if !tree.places[leaf.place].drawn {
            own_rules(&file).with_context(at)?;
        }
        let spotted = !file.spot_link.is_empty()
            || !file.floor.is_empty()
            || !file.wall.is_empty()
            || file.flag.iter().any(|f| f.at.is_some());
        ensure!(
            !spotted,
            "{}: a spot entry is yours, derive writes what it makes",
            leaf.path
        );
        ensure!(
            file.pushable.is_empty(),
            "{}: a pushable is yours, recorded by hand",
            leaf.path
        );
        let number = file.room;
        let twice = (rooms.insert((leaf.node.clone(), number), (file, Spots::default()))).is_some();
        ensure!(!twice, "{}: a second leaf for room {number}", leaf.path);
        numbered.push((leaf, number));
    }
    // Each flag an entry of yours names, to check something sets it.
    let mut named: Vec<(String, String, u32)> = vec![];
    let mut found = Found::default();
    let mut overruled: BTreeMap<(String, u32), Vec<Overruled>> = BTreeMap::new();
    for &(leaf, number) in &numbered {
        let key = (leaf.node.clone(), number);
        let (base, spots) = rooms.get_mut(&key).context("a leaf's room")?;
        let here = overruled.entry(key).or_default();
        lay_leaf(&tree, leaf, base, spots, &mut named, &mut found, here)?;
    }
    found.check()?;
    // Each check by its players' name, else a holder's by its label.
    let labels = super::labels::read(files)?;
    for (file, _) in rooms.values_mut() {
        for c in &mut file.check {
            if let Some(name) =
                crate::check_names::of(c.hash).or(labels.get(&c.hash).map(String::as_str))
            {
                name.clone_into(&mut c.name);
            }
        }
    }
    super::heat::ask(&mut rooms)?;
    super::named::check_named(&rooms, named)?;
    super::named::check_beans(&rooms)?;
    super::named::check_water(&rooms, &tree.places)?;
    super::locks::check(&rooms)?;
    super::pins::check(&rooms)?;
    check_parts(&rooms)?;
    for (file, _) in rooms.values() {
        for f in file.flag.iter().filter(|f| defeat::asks(&f.expr)) {
            ensure!(
                !f.defeats.is_empty(),
                "{}: {}: `defeat` names no enemy",
                f.origin,
                f.key()
            );
        }
    }
    let mut leaves: BTreeMap<(String, u32), (&str, &Place)> = BTreeMap::new();
    for &(leaf, number) in &numbered {
        let place = &tree.places[leaf.place];
        leaves.insert((leaf.node.clone(), number), (leaf.path.as_str(), place));
    }
    let rooms: Vec<Room> = (rooms.into_iter())
        .map(|((node, n), (file, spots))| {
            let (leaf, place) = leaves[&(node.clone(), n)];
            let folder = match place.rooms {
                Some(_) => folder(&node),
                None => areas::area(&node),
            };
            Room {
                live: place.derived,
                drawn: place.drawn,
                overruled: overruled.remove(&(node.clone(), n)).unwrap_or_default(),
                leaf: leaf.to_owned(),
                node,
                folder,
                file,
                spots,
            }
        })
        .collect();
    // A check both of an area's age maps place is in each map's room, and
    // in each part of one it's taken from.
    let mut checks: BTreeMap<u64, (&Room, &super::Check)> = BTreeMap::new();
    for r in &rooms {
        for c in &r.file.check {
            if let Some((other, o)) = checks.insert(c.hash, (r, c)) {
                let maps =
                    other.folder == r.folder && (other.node != r.node || std::ptr::eq(other, r));
                ensure!(
                    maps,
                    "check {} is in two rooms, at {} and {}",
                    c.hash,
                    o.origin,
                    c.origin
                );
            }
        }
    }
    Ok((rooms, tree.places))
}

#[cfg(test)]
pub(in crate::rules) mod tests {
    /// A part key, as a file writes it.
    pub(in crate::rules::rooms) fn k(s: &str) -> super::super::Key {
        s.parse().unwrap()
    }

    /// Past `z`, part keys run on as two letters: `aa`, `ab`.
    #[test]
    fn a_part_key_runs_past_z() {
        let keys: Vec<String> = [0, 1, 25, 26, 27, 81, 701, 702]
            .map(|n| super::super::Key(n).to_string())
            .into();
        assert_eq!(keys, ["a", "b", "z", "aa", "ab", "cd", "zz", "aaa"]);
        assert!(keys.iter().all(|s| k(s).to_string() == *s));
        assert!("B".parse::<super::super::Key>().is_err());
    }

    use super::*;
    use crate::entrances::DUNGEONS;
    use crate::known::map;
    use crate::rules::Book;
    use crate::rules::data::pairs;
    use crate::rules::rooms::tree::tests::split;
    use crate::rules::rooms::{Knowledge, Point, Via, place_of};

    /// The hand rule files built in.
    pub(in crate::rules) fn hand() -> Vec<(&'static str, &'static str)> {
        static HAND: std::sync::LazyLock<Vec<(String, String)>> = std::sync::LazyLock::new(|| {
            crate::rules::files::hand_files(crate::rules::data::BUILT_IN).unwrap()
        });
        crate::rules::data::pairs(&HAND)
    }

    /// `files` and the built-in room files of every place they leave out,
    /// whose maps the hand rules' folder exits name.
    pub(in crate::rules) fn placed(files: &[(String, String)]) -> Vec<(&str, &str)> {
        static ROOMS: std::sync::LazyLock<Vec<(String, String)>> = std::sync::LazyLock::new(|| {
            let real = |hash| crate::check_names::of(hash).is_some();
            (crate::rules::halves::split(crate::rules::data::BUILT_IN, real).unwrap()).rooms
        });
        let folder = |p: &str| p.split('/').nth(1).unwrap_or_default().to_owned();
        let given: Vec<String> = files.iter().map(|(p, _)| folder(p)).collect();
        let mut out = pairs(files);
        out.extend(
            pairs(&ROOMS)
                .into_iter()
                .filter(|(p, _)| !given.contains(&folder(p))),
        );
        out
    }

    /// The Deku Tree's place, its rooms made up.
    pub(in crate::rules) fn deku_place() -> (String, String) {
        let text = "name = \"Deku Tree\"\nderived = true\nrooms = \"deku-tree\"\n";
        ("areas/deku-tree/place.toml".into(), text.into())
    }

    /// Room `n`'s leaf in the Deku Tree.
    fn leaf(n: u32) -> String {
        format!("areas/deku-tree/room-{n:02}")
    }

    /// Room 4's derived files, from one whole room's text.
    pub(in crate::rules::rooms) fn base(text: &str) -> Vec<(String, String)> {
        split(&leaf(4), true, text)
    }

    /// Room 4's files of yours, from one whole room's text.
    pub(in crate::rules::rooms) fn mine(text: &str) -> Vec<(String, String)> {
        split(&leaf(4), false, text)
    }

    /// The Deku Tree's rooms from `sets` of files.
    pub(in crate::rules::rooms) fn loaded(sets: &[Vec<(String, String)>]) -> Result<Vec<Room>> {
        let mut files = vec![deku_place()];
        files.extend(sets.concat());
        load(&pairs(&files)).map(|(rooms, _)| rooms)
    }

    /// An area's place: its folder, whether it's derived, and its maps.
    pub(in crate::rules::rooms) fn area_place(
        folder: &str,
        derived: bool,
        maps: &[(&str, &str)],
    ) -> (String, String) {
        let mut text = format!("name = \"Fake\"\nderived = {derived}\n\n[maps]\n");
        for (leaf, word) in maps {
            text += &format!("{leaf:?} = {word:?}\n");
        }
        (format!("areas/{folder}/place.toml"), text)
    }

    pub(in crate::rules::rooms) const BASE: &str = r#"
        room = 4
        name = "Room04"
        [[link]]
        to = 0
        needs = "always"
        via = "climb"
        why = "climb wall"
        [[check]]
        hash = 1
        needs = "slingshot"
        why = "superset"
        guess = true
        [[flag]]
        hash = 0x1a2b3c4d
        name = "Fake Room Unlocked"
        needs = "slingshot"
        why = "eye switch writes it"
    "#;

    #[test]
    fn a_confirmed_entry_replaces_the_baseline_entry_with_its_key() {
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 1
            needs = "bombs"
            why = "web: Bomb 100"
            evidence = ["fake-trace"]
        "#;
        let rooms = loaded(&[base(BASE), mine(confirmed)]).unwrap();
        let [room] = &rooms[..] else {
            panic!("{rooms:?}")
        };
        assert_eq!(room.node, map::INSIDE_THE_DEKU_TREE.get());
        let [check] = &room.file.check[..] else {
            panic!()
        };
        assert_eq!((check.needs.as_str(), check.guess), ("bombs", false));
        // What the confirmed file left out stays as the baseline has it.
        assert_eq!(room.file.link.len(), 1);
        assert_eq!(room.file.flag[0].word(), "#1a2b3c4d");
    }

    /// Room parts spec: a room of two parts, a check in the second, and
    /// links naming parts as `b` and `0c`.
    pub(in crate::rules::rooms) const PARTS: &str = r#"
        room = 4
        name = "Room04"
        [[part]]
        key = "b"
        at = "1,2,3"
        why = "fake ledge"
        [[link]]
        to = "b"
        needs = "hookshot"
        via = "hookshot"
        why = "up to the ledge"
        [[link]]
        from = "b"
        to = 4
        needs = "always"
        via = "drop"
        why = "drop 3.0 m"
        [[link]]
        from = "b"
        to = "0c"
        needs = "always"
        via = "walk"
        why = "out the ledge's door"
        [[check]]
        hash = 1
        part = "b"
        needs = "always"
        why = "on the ledge"
    "#;

    #[test]
    fn links_and_checks_name_parts() {
        let rooms = loaded(&[base(PARTS)]).unwrap();
        let file = &rooms[0].file;
        assert_eq!(file.parts(), BTreeSet::from([MAIN, k("b")]));
        let ends: Vec<_> = (file.link.iter())
            .map(|l| (l.from, l.to, l.to_part))
            .collect();
        assert_eq!(
            ends,
            [
                (k("a"), 4, k("b")),
                (k("b"), 4, k("a")),
                (k("b"), 0, k("c"))
            ]
        );
        assert_eq!(file.check[0].part, Some(k("b")));
        assert_eq!(file.link[2].key(), "link from b to 0c by Walk");
    }

    /// A link switched off loads as `never` and keeps its own rule in
    /// the file, which must still read (hand-owned places spec, A3).
    #[test]
    fn a_link_switched_off_needs_never_and_keeps_its_rule() {
        let off = PARTS.replacen(
            "needs = \"hookshot\"\n        via = \"hookshot\"",
            "needs = \"hookshot\"\n        off = true\n        via = \"hookshot\"",
            1,
        );
        let rooms = loaded(&[base(&off)]).unwrap();
        let link = &rooms[0].file.link[0];
        assert!(link.off);
        assert_eq!((link.needs.as_str(), link.expr.to_string()), ("hookshot", "never".into()));
        assert!(!rooms[0].file.link[1].off);
        assert_eq!(rooms[0].file.link[1].expr.to_string(), "always");
        let unread = off.replacen("needs = \"hookshot\"", "needs = \"(hookshot\"", 1);
        assert!(loaded(&[base(&unread)]).is_err());
    }

    /// A zone's outline and its floor come together, and logic reads
    /// neither (hand-owned places spec, A4).
    #[test]
    fn a_parts_outline_names_its_floor() {
        let with = |lines: &str| PARTS.replacen("why = \"fake ledge\"", &format!("why = \"fake ledge\"\n{lines}"), 1);
        let drawn = with("outline = [[0, 0], [4, 0], [4, 5]]\nfloor = \"B1\"");
        let rooms = loaded(&[base(&drawn)]).unwrap();
        let part = &rooms[0].file.part[0];
        assert_eq!((part.outline.len(), part.floor.as_deref()), (3, Some("B1")));
        assert!(loaded(&[base(PARTS)]).unwrap()[0].file.part[0].outline.is_empty());
        for bad in [
            "outline = [[0, 0], [4, 0], [4, 5]]",
            "floor = \"B1\"",
            "outline = [[0, 0], [4, 0]]\nfloor = \"B1\"",
        ] {
            assert!(loaded(&[base(&with(bad))]).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_part_the_room_lacks_is_an_error() {
        let stray = PARTS.replace("part = \"b\"", "part = \"d\"");
        let err = loaded(&[base(&stray)]).unwrap_err();
        assert!(format!("{err:#}").contains("part d"), "{err:#}");
        let twice = PARTS.replace("key = \"b\"", "key = \"a\"");
        assert!(loaded(&[base(&twice)]).is_err());
    }

    /// A confirmed file names parts by spot, never by letter, so its room
    /// link replaces the baseline link to that room by that way, wherever
    /// in the room it leaves from.
    #[test]
    fn a_confirmed_room_link_takes_its_baseline_links_parts() {
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[link]]
            to = 0
            needs = "longshot"
            via = "walk"
            why = "a playtest"
            evidence = ["fake-playtest"]
        "#;
        let rooms = loaded(&[base(PARTS), mine(confirmed)]).unwrap();
        let out = &rooms[0].file.link[2];
        assert_eq!(
            (out.from, out.to_part, out.needs.as_str()),
            (k("b"), k("c"), "longshot")
        );
        // With a second part's walk to room 0, it stands for both.
        let two = format!(
            "{PARTS}\n[[link]]\nto = 0\nneeds = \"always\"\nvia = \"walk\"\nwhy = \"out the main door\"\n"
        );
        let rooms = loaded(&[base(&two), mine(confirmed)]).unwrap();
        let outs: Vec<_> = (rooms[0].file.link.iter())
            .filter(|l| l.to == 0)
            .map(|l| (l.from, l.to_part, l.needs.as_str()))
            .collect();
        assert_eq!(
            outs,
            [(k("b"), k("c"), "longshot"), (k("a"), k("a"), "longshot")]
        );
    }

    #[test]
    fn an_entry_of_yours_no_derived_entry_has_is_an_error() {
        let orphan = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 2
            needs = "bombs"
            why = "gone"
            evidence = ["fake-trace"]
        "#;
        let err = loaded(&[base(BASE), mine(orphan)]).unwrap_err();
        assert!(
            format!("{err:#}").contains("matches no derived entry"),
            "{err:#}"
        );
    }

    /// The maintainer's call (puzzle links spec): an entry no playtest
    /// backs is a guess until one does.
    #[test]
    fn a_confirmed_entry_without_evidence_is_a_guess() {
        let bare = BASE.replace("guess = true", "");
        let rooms = loaded(&[base(BASE), mine(&bare)]).unwrap();
        let file = &rooms[0].file;
        assert!(file.link[0].guess && file.check[0].guess && file.flag[0].guess);
        // An exit or arrival has nothing to guess: it still needs evidence.
        let spot = format!("{BASE}\n[[exit]]\nhash = 7\nname = \"Fake Exit\"\n");
        let err = loaded(&[base(&spot), mine(&spot)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
    }

    pub(in crate::rules::rooms) const SPOTS: &str = r#"
        room = 4
        name = "Room04"
        [[link]]
        from = "-33.5,109.8,10.7"
        to = "-45,104.9,11"
        needs = "always"
        via = "fall"
        why = "the plank breaks"
        evidence = ["fake-playtest"]
        [[link]]
        from = "-45,104.9,11"
        to = "-31.5,109.8,10.2"
        needs = "flag:#1a2b3c4d"
        via = "climb"
        why = "the ladder falls"
        [[flag]]
        hash = 0x5e5e5e5e
        name = "Fake Room Cleared"
        at = "1,2,3"
        needs = "always"
        why = "a fake fight"
        [[floor]]
        at = "4,5,6"
        why = "fake pit"
    "#;

    #[test]
    fn spot_entries_go_to_derive_not_over_the_derived_ones() {
        let rooms = loaded(&[base(BASE), mine(SPOTS)]).unwrap();
        let room = &rooms[0];
        assert_eq!((room.file.link.len(), room.file.flag.len()), (1, 1));
        let [fall, ladder] = &room.spots.link[..] else {
            panic!("{:?}", room.spots)
        };
        assert_eq!((fall.via, fall.guess), (Via::Fall, false));
        assert_eq!(fall.from, Point([-33.5, 109.8, 10.7]));
        assert!(ladder.guess, "no evidence");
        assert_eq!(room.spots.flag[0].at, Some(Point([1.0, 2.0, 3.0])));
        assert!(room.spots.flag[0].guess);
        assert_eq!(room.spots.floor[0].at, Point([4.0, 5.0, 6.0]));
        let err = loaded(&[base(SPOTS)]).unwrap_err();
        assert!(
            format!("{err:#}").contains("a spot entry is yours"),
            "{err:#}"
        );
    }

    #[test]
    fn a_spot_link_names_two_spots() {
        let bad = |from: &str, to: &str| {
            let text = SPOTS
                .replacen("from = \"-33.5,109.8,10.7\"", from, 1)
                .replacen("to = \"-45,104.9,11\"", to, 1);
            format!("{:#}", loaded(&[base(BASE), mine(&text)]).unwrap_err())
        };
        assert!(bad("", "to = \"1,2,3\"").contains("no `from`"));
        assert!(bad("from = \"1,2,3\"", "to = 0").contains("names a spot `to`"));
        assert!(bad("from = \"1,2\"", "to = \"1,2,3\"").contains("isn't x,y,z"));
        assert!(bad("from = \"1,2,3\"", "to = \"1,2\"").contains("isn't x,y,z"));
    }

    #[test]
    fn confirmed_knowledge_adds_a_route_or_a_check_with_evidence() {
        let known = r#"
            room = 4
            name = "Room04"
            [[knowledge]]
            check = 1
            why = "fake bombchus up the wall"
            evidence = ["fake-playtest"]
            [[knowledge]]
            to = 0
            via = "jump"
            why = "fake long jump"
            evidence = ["fake-trace"]
        "#;
        let rooms = loaded(&[base(BASE), mine(known)]).unwrap();
        let what: Vec<String> = rooms[0]
            .file
            .knowledge
            .iter()
            .map(Knowledge::what)
            .collect();
        assert_eq!(what, ["check 1", "to 0 (jump)"]);
        let bare = known.replace("evidence = [\"fake-playtest\"]", "");
        let err = loaded(&[base(BASE), mine(&bare)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
        let both = known.replace("check = 1", "check = 1\nto = 0");
        let err = loaded(&[base(BASE), mine(&both)]).unwrap_err();
        assert!(format!("{err:#}").contains("or `check`"), "{err:#}");
    }

    /// A pushable is recorded only by hand, moved or only in the way,
    /// with evidence (blocks and webs spec, revision 1).
    #[test]
    fn a_confirmed_pushable_says_whether_it_moves_with_evidence() {
        let pushed = r#"
            room = 4
            name = "Room04"
            [[pushable]]
            hash = 9
            moved = false
            why = "a fake block beside the fake path"
            evidence = ["fake-guide 12"]
        "#;
        let rooms = loaded(&[base(BASE), mine(pushed)]).unwrap();
        let p = &rooms[0].file.pushable;
        assert_eq!((p.len(), p[0].hash, p[0].moved), (1, 9, false));
        let bare = pushed.replace("evidence = [\"fake-guide 12\"]", "evidence = []");
        let err = loaded(&[base(BASE), mine(&bare)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
        let in_base = format!("{BASE}{}", &pushed[pushed.find("[[pushable]]").unwrap()..]);
        let err = loaded(&[base(&in_base)]).unwrap_err();
        assert!(format!("{err:#}").contains("pushable"), "{err:#}");
    }

    #[test]
    fn a_room_is_numbered_by_its_folder_in_a_real_place() {
        let wrong: Vec<(String, String)> = (base(BASE).into_iter())
            .map(|(p, t)| match p.ends_with("spots.derived.toml") {
                true => (p, format!("room = 5\n{t}")),
                false => (p, t),
            })
            .collect();
        let err = loaded(&[wrong]).unwrap_err();
        assert!(
            format!("{err:#}").contains("the folder numbers a room"),
            "{err:#}"
        );
        let fake = "name = \"Fake Cave\"\nderived = true\nrooms = \"fake-cave\"\n";
        assert!(load(&[("areas/fake-cave/place.toml", fake)]).is_err());
        let stray = split("areas/fake-cave/room-04", true, BASE);
        let err = loaded(&[stray]).unwrap_err();
        assert!(format!("{err:#}").contains("has no place.toml"), "{err:#}");
        let odd = split("areas/deku-tree/hall-04", true, BASE);
        assert!(loaded(&[odd]).is_err());
    }

    /// A check players have a name for is named once, in a checks file of
    /// yours, and a holder that is no check by its label: derive writes
    /// neither, and loading gives each its one.
    #[test]
    fn a_derived_check_takes_the_players_name_and_never_writes_it() {
        needs_names!();
        let (&hash, name) = crate::check_names::all().first_key_value().unwrap();
        let check = format!("[[check]]\nhash = {hash}\nneeds = \"always\"\nwhy = \"x\"\n");
        let rooms = loaded(&[base(&format!("room = 4\n{check}"))]).unwrap();
        assert_eq!(&rooms[0].file.check[0].name, name);
        assert_eq!(rooms[0].file.name, "Room 04");
        let named = check.replace("needs", &format!("name = {name:?}\nneeds"));
        let err = loaded(&[base(&format!("room = 4\n{named}"))]).unwrap_err();
        assert!(
            format!("{err:#}").contains("which derive doesn't write"),
            "{err:#}"
        );
        let holder = check.replace(&hash.to_string(), "1");
        let label = "[[holder]]\nhash = 1\nlabel = \"Fake Pot\"\n";
        let labels = vec![(super::super::labels::FILE.to_owned(), label.to_owned())];
        let rooms = loaded(&[base(&format!("room = 4\n{holder}")), labels]).unwrap();
        assert_eq!(rooms[0].file.check[0].name, "Fake Pot");
    }

    /// Renaming a room keeps your entries beside it: only NN keys a room.
    #[test]
    fn a_room_name_in_its_folder_is_only_for_people() {
        let named = "areas/deku-tree/room-04-fake-basement";
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 1
            needs = "bombs"
            why = "web: Bomb 100"
            evidence = ["fake-trace"]
        "#;
        let rooms = loaded(&[split(named, true, BASE), split(named, false, confirmed)]).unwrap();
        assert_eq!((rooms[0].file.room, rooms[0].leaf.as_str()), (4, named));
        assert_eq!(rooms[0].file.check[0].needs, "bombs");
        let twice = loaded(&[split(named, true, BASE), base(BASE)]).unwrap_err();
        assert!(format!("{twice:#}").contains("second leaf"), "{twice:#}");
    }

    /// Every dungeon's place drives logic, and the areas taken live.
    #[test]
    fn every_dungeon_is_derived_and_the_live_areas() {
        needs_names!();
        let book = Book::load().unwrap();
        for d in &DUNGEONS {
            let place = place_of(&book.places, d.node.get()).unwrap();
            assert!(place.derived && place.rooms.is_some(), "{}", place.folder);
        }
        let areas: Vec<&str> = (book.places.iter())
            .filter(|p| p.derived && p.rooms.is_none())
            .map(|p| p.folder.as_str())
            .collect();
        assert_eq!(
            areas,
            [
                "death-mountain-crater",
                "death-mountain-trail",
                "desert-colossus",
                "ganons-castle",
                "gerudo-fortress",
                "gerudo-valley",
                "goron-city",
                "graveyard",
                "haunted-wasteland",
                "hyrule-castle",
                "hyrule-field",
                "kakariko-village",
                "kokiri-forest",
                "lost-woods",
                "market",
                "sacred-forest-meadow",
                "zora-domain",
                "zora-fountain",
                "zora-river"
            ]
        );
        assert!(
            book.rooms
                .iter()
                .all(|r| r.live == place_of(&book.places, &r.node).unwrap().derived)
        );
    }

    /// An area's map is a room, numbered in its spots, and waits for its
    /// place to be derived: until then the hand rules stand, as if the
    /// place had no map files at all.
    #[test]
    fn a_map_check_waits_for_its_place_to_be_derived() {
        needs_names!();
        let child = map::HOUNTED_WASTELAND_CHILD.get();
        let area = areas::area(child);
        let place = area_place(
            "haunted-wasteland",
            false,
            &[("map-child", "haunted-wasteland-child")],
        );
        let mut files = vec![place];
        files.extend(split("areas/haunted-wasteland/map-child", true, BASE));
        let book = Book::from_parts(&hand(), &placed(&files)).unwrap();
        let ours = |book: &Book| book.rooms.iter().find(|r| r.node == child).unwrap().live;
        let room = book.rooms.iter().find(|r| r.node == child).unwrap();
        assert_eq!(room.file.room, 4);
        assert!(!ours(&book), "the Haunted Wasteland isn't derived");
        let bare = area_place("haunted-wasteland", false, &[]);
        let hand = Book::from_parts(&hand(), &placed(&[bare])).unwrap();
        assert_eq!(
            book.checks().map(|(h, _)| h).collect::<Vec<_>>(),
            hand.checks().map(|(h, _)| h).collect::<Vec<_>>(),
        );
        assert!(ours(&book.with_live(&area)));
        // Files of a map the place doesn't list sit in no leaf.
        let mut stray = files.clone();
        stray.extend(split("areas/haunted-wasteland/map-fake", false, BASE));
        let err = load(&pairs(&stray)).unwrap_err();
        assert!(format!("{err:#}").contains("no leaf"), "{err:#}");
        // A map's spots name its number.
        let unnumbered: Vec<(String, String)> = (files.iter().cloned())
            .map(|(p, t)| (p, t.replace("room = 4\n", "")))
            .collect();
        assert!(load(&pairs(&unnumbered)).is_err());
    }

    /// A drawn place's baseline is its `.drawn.toml` files, laid under
    /// yours as derive's are (drawn rooms spec). A derived file is refused
    /// there, as a drawn one is in a place that isn't drawn.
    #[test]
    fn a_drawn_place_reads_its_drawn_files_as_its_baseline() {
        needs_names!();
        let place = |drawn: bool| {
            let maps = [("map-child", "haunted-wasteland-child")];
            let (path, text) = area_place("haunted-wasteland", true, &maps);
            (
                path,
                text.replace(
                    "derived = true\n",
                    &format!("derived = true\ndrawn = {drawn}\n"),
                ),
            )
        };
        let leaf = "areas/haunted-wasteland/map-child";
        let drawn: Vec<(String, String)> = (split(leaf, true, BASE).into_iter())
            .map(|(p, t)| (p.replace(tree::DERIVED, tree::DRAWN), t))
            .collect();
        let files = [vec![place(true)], drawn.clone()].concat();
        let (rooms, places) = load(&pairs(&files)).unwrap();
        assert!(places[0].drawn && !places[0].derives());
        let room = &rooms[0];
        assert!(room.live, "a drawn place's rooms drive logic");
        assert!(
            room.file.check[0]
                .origin
                .path
                .ends_with("checks.drawn.toml")
        );
        let refused =
            |files: Vec<(String, String)>| format!("{:#}", load(&pairs(&files)).unwrap_err());
        let derived = [vec![place(true)], split(leaf, true, BASE)].concat();
        assert!(refused(derived).contains("end .drawn.toml"));
        let undrawn = [vec![place(false)], drawn].concat();
        assert!(refused(undrawn).contains("end .derived.toml"));
    }

    /// A check both of an area's age maps place stands in each map's room,
    /// under each map's rule in that map's era. Two rooms of one map
    /// still can't share one.
    #[test]
    fn an_area_check_in_both_age_maps_takes_each_maps_rule() {
        needs_names!();
        let (child, adult) = (
            map::KOKIRI_FOREST_CHILD.get(),
            map::KOKIRI_FOREST_ADULT.get(),
        );
        let area = areas::area(child);
        let place = area_place(
            "kokiri-forest",
            false,
            &[
                ("map-child", "kokiri-forest-child"),
                ("map-adult", "kokiri-forest-adult"),
            ],
        );
        let adult_room = BASE
            .replace("room = 4", "room = 3")
            .replace("to = 0", "to = 3")
            .replace(
                "needs = \"slingshot\"\n        why = \"superset\"",
                "needs = \"bow\"\n        why = \"superset\"",
            );
        let mut files = vec![place];
        files.extend(split("areas/kokiri-forest/map-child", true, BASE));
        files.extend(split("areas/kokiri-forest/map-adult", true, &adult_room));
        let book = (Book::from_parts(&hand(), &placed(&files)).unwrap()).with_live(&area);
        let nodes: Vec<&str> = book.rooms.iter().map(|r| r.node.as_str()).collect();
        assert!(
            nodes.contains(&child) && nodes.contains(&adult),
            "{nodes:?}"
        );
        let needs = book.check(1).unwrap().needs.to_string();
        assert!(
            needs.contains("adult") && needs.contains("child") && needs.contains("bow"),
            "{needs}"
        );
        let twice = (BASE.replace("hash = 0x1a2b3c4d", "hash = 0x1a2b3c4e"))
            .replace("room = 4", "room = 5");
        let err = loaded(&[base(BASE), split(&leaf(5), true, &twice)]).unwrap_err();
        assert!(format!("{err:#}").contains("two rooms"), "{err:#}");
    }

    /// A gold skulltula two parts of one map reach stands in each, under
    /// one rule; a confirmed entry naming no part stands for every copy.
    #[test]
    fn a_check_in_two_parts_of_one_map_keeps_one_rule() {
        needs_names!();
        let child = map::KOKIRI_FOREST_CHILD.get();
        let area = areas::area(child);
        let map = "areas/kokiri-forest/map-child";
        let place = area_place(
            "kokiri-forest",
            false,
            &[("map-child", "kokiri-forest-child")],
        );
        let with = |sets: &[Vec<(String, String)>]| {
            let mut files = vec![place.clone()];
            files.extend(sets.concat());
            files
        };
        let two =
            format!("{PARTS}\n[[check]]\nhash = 1\nneeds = \"always\"\nwhy = \"from below\"\n");
        let files = with(&[split(map, true, &two)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        let parts: Vec<_> = rooms[0].file.check.iter().map(|c| c.part).collect();
        assert_eq!(parts, [Some(k("b")), None]);
        let book = (Book::from_parts(&hand(), &placed(&files)).unwrap()).with_live(&area);
        assert_eq!(book.check(1).unwrap().needs.to_string(), "always");
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 1
            needs = "bombs"
            why = "played"
            evidence = ["fake-trace"]
        "#;
        let files = with(&[split(map, true, &two), split(map, false, confirmed)]);
        let (rooms, _) = load(&pairs(&files)).unwrap();
        let checks = &rooms[0].file.check;
        assert_eq!(checks.len(), 2);
        assert!(checks.iter().all(|c| c.needs == "bombs"), "{checks:?}");
        assert_eq!(checks.iter().map(|c| c.part).collect::<Vec<_>>(), parts);
    }

    #[test]
    fn a_bad_rule_fails_at_load() {
        needs_names!();
        let bad = BASE.replace(
            "needs = \"slingshot\"\n        why = \"superset\"",
            "needs = \"fake-word\"\n        why = \"superset\"",
        );
        // Words resolve in the book, which checks every room rule at load.
        let book = |text: &str| {
            let files = [vec![deku_place()], base(text)].concat();
            Book::from_parts(&hand(), &placed(&files))
        };
        assert!(book(BASE).is_ok());
        assert!(book(&bad).is_err());
    }
}
