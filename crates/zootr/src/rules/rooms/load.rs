//! Room files loaded: each confirmed entry laid over its baseline entry,
//! each rule parsed, each part and flag a file names checked.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail, ensure};

use super::{
    BEAN, Entry, Expr, Flag, Knowledge, LIVE, MAIN, Room, RoomFile, Spots, areas, folder, part_of,
};
use crate::entrances::DUNGEONS;
use crate::rules::{defeat, parse, vocab};

/// Which folder under `logic/` a room file sits in.
#[derive(Clone, Copy)]
enum Tier {
    Baseline,
    Confirmed,
}

/// Where a room file sits: its tier, its folder, its node, and its room
/// number when the file name carries one.
struct At {
    tier: Tier,
    folder: String,
    node: String,
    number: Option<u32>,
}

/// `tier/dungeon/room-NN-<name>.toml` (or `room-NN.toml`), or an area's
/// `tier/area/map-<map>.toml`, whose number is in the file.
fn path(path: &str) -> Result<At> {
    let parts: Vec<&str> = path.split('/').collect();
    let (tier, dir, file) = match parts[..] {
        ["baseline", dir, file] => (Tier::Baseline, dir, file),
        ["confirmed", dir, file] => (Tier::Confirmed, dir, file),
        _ => bail!("not tier/dungeon/room-NN-<name>.toml"),
    };
    let at = |node: String, number| At {
        tier,
        folder: dir.to_owned(),
        node,
        number,
    };
    if file.starts_with("map-") {
        let node = areas::node(dir, file)
            .with_context(|| format!("no map `{file}` in an area `{dir}`"))?;
        return Ok(at(node, None));
    }
    let node = (DUNGEONS.iter())
        .map(|d| d.node.get())
        .find(|n| folder(n) == dir)
        .with_context(|| format!("no dungeon `{dir}`"))?;
    let number = (file.strip_prefix("room-"))
        .and_then(|f| f.strip_suffix(".toml"))
        .and_then(|f| f.split('-').next())
        .and_then(|n| n.parse().ok())
        .context("not room-NN-<name>.toml")?;
    Ok(at(node.to_owned(), Some(number)))
}

pub(in crate::rules) fn unique<T: Entry>(list: &[T]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for e in list {
        ensure!(seen.insert(e.key()), "two entries for {}", e.key());
    }
    Ok(())
}

/// Each confirmed entry in place of the baseline entry with its key, or
/// of every baseline entry its key names loosely: a confirmed room link
/// that names no part stands for the room's every link to that room by
/// that way, whatever part each leaves from (room parts spec: confirmed
/// names parts by spot).
pub(in crate::rules) fn overlay<T: Entry>(base: &mut [T], confirmed: Vec<T>) -> Result<()> {
    unique(&confirmed)?;
    for mut c in confirmed {
        c.settle()?;
        let key = c.key();
        let slots: Vec<usize> = match c.loose().as_ref() == Some(&key) {
            true => (base.iter().enumerate())
                .filter(|(_, b)| b.loose().as_ref() == Some(&key))
                .map(|(i, _)| i)
                .collect(),
            false => base
                .iter()
                .position(|b| b.key() == key)
                .into_iter()
                .collect(),
        };
        let Some((&last, rest)) = slots.split_last() else {
            bail!("confirmed {key} has no baseline entry");
        };
        for &i in rest {
            let mut copy = c
                .copy()
                .context("one confirmed entry for two baseline entries")?;
            copy.adopt(&base[i]);
            base[i] = copy;
        }
        c.adopt(&base[last]);
        base[last] = c;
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
            .chain(
                file.exit
                    .iter()
                    .chain(&file.arrival)
                    .map(|s| (s.key(), s.part)),
            );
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

/// Knowledge only comes from playtests, so a confirmed file adds it.
fn add(base: &mut Vec<Knowledge>, confirmed: Vec<Knowledge>) -> Result<()> {
    for k in confirmed {
        ensure!(
            !k.evidence.is_empty(),
            "confirmed {} has no evidence",
            k.key()
        );
        ensure!(
            base.iter().all(|b| b.key() != k.key()),
            "two entries for {}",
            k.key()
        );
        base.push(k);
    }
    Ok(())
}

pub(in crate::rules) fn rule(needs: &str) -> Result<Expr> {
    let mut expr = parse(needs)?;
    vocab::words(&mut expr)?;
    Ok(expr)
}

/// The flags `expr` names, by hash.
fn flags_named(expr: &Expr, out: &mut Vec<u32>) {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().for_each(|e| flags_named(e, out)),
        Expr::Word(w) => out.extend(
            w.strip_prefix("flag:")
                .and_then(crate::rules::lang::flag_hash),
        ),
    }
}

/// Check `file`'s keys are unique and its knowledge well shaped, and parse
/// each of its rules.
fn parse_rules(file: &mut RoomFile) -> Result<()> {
    unique(&file.link)?;
    unique(&file.spot_link)?;
    // A check may stand in several parts, once in each.
    let mut seen = BTreeSet::new();
    for c in &file.check {
        ensure!(seen.insert((c.hash, c.part)), "two entries for {}", c.key());
    }
    unique(&file.flag)?;
    unique(&file.knowledge)?;
    unique(&file.bean)?;
    for k in &file.knowledge {
        k.shaped().with_context(|| k.key())?;
    }
    for l in &mut file.link {
        l.expr = rule(&l.needs).with_context(|| l.key())?;
    }
    for l in &mut file.spot_link {
        l.expr = rule(&l.needs).with_context(|| l.key())?;
    }
    for c in &mut file.check {
        c.expr = rule(&c.needs).with_context(|| c.key())?;
        defeat::scope(&mut c.expr, &c.hash.to_string());
    }
    for f in &mut file.flag {
        f.expr = rule(&f.needs).with_context(|| f.key())?;
        let asks = defeat::scope(&mut f.expr, &defeat::flag_scope(f.hash));
        ensure!(
            asks || f.defeats.is_empty(),
            "{}: `defeats` without `defeat`",
            f.key()
        );
    }
    for b in &mut file.bean {
        b.expr = rule(&b.needs).with_context(|| b.key())?;
    }
    Ok(())
}

/// Each `(node, what, hash)` a confirmed entry names: some flag entry in
/// its dungeon, placed or not, sets it.
fn check_named(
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
/// soil in the child's map, the ride in the adult's.
fn check_beans(rooms: &BTreeMap<(String, u32), (RoomFile, Spots)>) -> Result<()> {
    let planted: BTreeSet<String> = (rooms.values())
        .flat_map(|(file, _)| file.bean.iter().map(super::Bean::word))
        .collect();
    for ((node, n), (file, _)) in rooms {
        for l in &file.link {
            let mut named = vec![];
            beans_named(&l.expr, &mut named);
            for word in named {
                ensure!(
                    planted.contains(word),
                    "{node} room {n}: {} needs {word}, which no [[bean]] plants",
                    l.key()
                );
            }
        }
    }
    Ok(())
}

/// Every room, confirmed over baseline, each rule parsed.
pub(in crate::rules) fn load(files: &[(&str, &str)]) -> Result<Vec<Room>> {
    let mut rooms: BTreeMap<(String, u32), (RoomFile, Spots)> = BTreeMap::new();
    let mut folders: BTreeMap<String, String> = BTreeMap::new();
    let mut confirmed = Vec::new();
    for &(name, text) in files
        .iter()
        .filter(|(n, _)| !n.ends_with(crate::rules::kinds::FILE))
    {
        let at = || format!("logic/{name}");
        let At {
            tier,
            folder,
            node,
            number,
        } = path(name).with_context(at)?;
        let mut file: RoomFile = toml::from_str(text).with_context(at)?;
        let number = number.unwrap_or(file.room);
        ensure!(file.room == number, "{}: says room {}", at(), file.room);
        parse_rules(&mut file).with_context(at)?;
        folders.insert(node.clone(), folder);
        match tier {
            Tier::Baseline => {
                let spotted = !file.spot_link.is_empty()
                    || !file.floor.is_empty()
                    || !file.wall.is_empty()
                    || file.flag.iter().any(|f| f.at.is_some());
                ensure!(
                    !spotted,
                    "{}: a spot entry belongs in confirmed/, derive writes what it makes",
                    at()
                );
                ensure!(
                    file.pushable.is_empty(),
                    "{}: a pushable belongs in confirmed/, recorded by hand",
                    at()
                );
                let twice = rooms
                    .insert((node, number), (file, Spots::default()))
                    .is_some();
                ensure!(!twice, "{}: a second file for room {number}", at());
            }
            Tier::Confirmed => {
                ensure!(
                    !file.hot,
                    "{}: derive marks a hot room from the game's data, not a confirmed file",
                    at()
                );
                confirmed.push((name, node, file));
            }
        }
    }
    // Each flag a confirmed entry names, to check something sets it.
    let mut named: Vec<(String, String, u32)> = vec![];
    for (name, node, mut file) in confirmed {
        let at = || format!("logic/{name}");
        let (base, spots) = (rooms.get_mut(&(node.clone(), file.room)))
            .with_context(|| format!("{}: no baseline room", at()))?;
        let mut name_flags = |key: String, expr: &Expr| {
            let mut out = vec![];
            flags_named(expr, &mut out);
            named.extend(
                out.into_iter()
                    .map(|h| (node.clone(), format!("{}: {key}", at()), h)),
            );
        };
        for l in &file.link {
            name_flags(l.key(), &l.expr);
        }
        for l in &file.spot_link {
            name_flags(l.key(), &l.expr);
        }
        for c in &file.check {
            name_flags(c.key(), &c.expr);
        }
        for f in &file.flag {
            name_flags(f.key(), &f.expr);
        }
        let (placed, flags): (Vec<Flag>, Vec<Flag>) =
            file.flag.into_iter().partition(|f| f.at.is_some());
        file.flag = flags;
        let lay = || -> Result<()> {
            for mut l in std::mem::take(&mut file.spot_link) {
                l.settle()?;
                spots.link.push(l);
            }
            for mut f in placed {
                f.settle()?;
                spots.flag.push(f);
            }
            spots.floor.append(&mut file.floor);
            for p in &file.part {
                ensure!(
                    !p.evidence.is_empty(),
                    "confirmed part {} has no evidence",
                    p.key
                );
            }
            spots.part.append(&mut file.part);
            for w in &file.wall {
                ensure!(
                    !w.evidence.is_empty(),
                    "confirmed wall from {} has no evidence",
                    w.from
                );
            }
            spots.wall.append(&mut file.wall);
            for p in std::mem::take(&mut file.pushable) {
                ensure!(
                    !p.evidence.is_empty(),
                    "pushable {} has no evidence",
                    p.hash
                );
                let twice = (base.pushable.iter()).any(|q| q.hash == p.hash);
                ensure!(!twice, "pushable {} is recorded twice", p.hash);
                base.pushable.push(p);
            }
            overlay(&mut base.link, file.link)?;
            file.check.iter_mut().for_each(|c| c.confirmed = true);
            overlay(&mut base.check, file.check)?;
            for f in &file.flag {
                let drawn = (base.flag.iter()).any(|b| b.hash == f.hash && !b.defeats.is_empty());
                ensure!(
                    !drawn || defeat::asks(&f.expr),
                    "confirmed {}: enemies the seed may draw anew set it, so its rule says `defeat`",
                    f.key()
                );
            }
            overlay(&mut base.flag, file.flag)?;
            overlay(&mut base.bean, file.bean)?;
            add(&mut base.knowledge, file.knowledge)?;
            overlay(&mut base.exit, file.exit)?;
            overlay(&mut base.arrival, file.arrival)
        };
        lay().with_context(at)?;
    }
    super::heat::ask(&mut rooms)?;
    check_named(&rooms, named)?;
    check_beans(&rooms)?;
    check_parts(&rooms)?;
    for (file, _) in rooms.values() {
        for f in file.flag.iter().filter(|f| defeat::asks(&f.expr)) {
            ensure!(
                !f.defeats.is_empty(),
                "{}: `defeat` names no enemy",
                f.key()
            );
        }
    }
    let rooms: Vec<Room> = (rooms.into_iter())
        .map(|((node, _), (file, spots))| {
            let folder = folders.get(&node).cloned().unwrap_or_default();
            Room {
                live: LIVE.contains(&folder.as_str()) || areas::LIVE.contains(&folder.as_str()),
                node,
                folder,
                file,
                spots,
            }
        })
        .collect();
    // A check both of an area's age maps place is in each map's room, and
    // in each part of one it's taken from.
    let mut checks: BTreeMap<u64, &Room> = BTreeMap::new();
    for r in &rooms {
        for c in &r.file.check {
            if let Some(other) = checks.insert(c.hash, r) {
                let maps =
                    other.folder == r.folder && (other.node != r.node || std::ptr::eq(other, r));
                ensure!(maps, "check {} is in two rooms", c.hash);
            }
        }
    }
    Ok(rooms)
}

#[cfg(test)]
mod tests {
    /// A part key, as a file writes it.
    fn k(s: &str) -> super::super::Key {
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
    use crate::known::map;
    use crate::rules::rooms::{Point, Via, folder};

    fn deku() -> String {
        folder(map::INSIDE_THE_DEKU_TREE.get())
    }

    fn at(tier: &str) -> String {
        format!("{tier}/{}/room-04.toml", deku())
    }

    const BASE: &str = r#"
        room = 4
        name = "Room04"
        [[link]]
        to = 0
        needs = "always"
        via = "climb"
        why = "climb wall"
        [[check]]
        hash = 1
        name = "Fake Chest"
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
            name = "Fake Chest"
            needs = "bombs"
            why = "web: Bomb 100"
            evidence = ["fake-trace"]
        "#;
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, BASE), (&conf, confirmed)]).unwrap();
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
    const PARTS: &str = r#"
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
        name = "Fake Chest"
        part = "b"
        needs = "always"
        why = "on the ledge"
    "#;

    #[test]
    fn links_and_checks_name_parts() {
        let rooms = load(&[(&at("baseline"), PARTS)]).unwrap();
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

    #[test]
    fn a_part_the_room_lacks_is_an_error() {
        let stray = PARTS.replace("part = \"b\"", "part = \"d\"");
        let err = load(&[(&at("baseline"), &stray)]).unwrap_err();
        assert!(format!("{err:#}").contains("part d"), "{err:#}");
        let twice = PARTS.replace("key = \"b\"", "key = \"a\"");
        assert!(load(&[(&at("baseline"), &twice)]).is_err());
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
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, PARTS), (&conf, confirmed)]).unwrap();
        let out = &rooms[0].file.link[2];
        assert_eq!(
            (out.from, out.to_part, out.needs.as_str()),
            (k("b"), k("c"), "longshot")
        );
        // With a second part's walk to room 0, it stands for both.
        let two = format!(
            "{PARTS}\n[[link]]\nto = 0\nneeds = \"always\"\nvia = \"walk\"\nwhy = \"out the main door\"\n"
        );
        let rooms = load(&[(&base, &two), (&conf, confirmed)]).unwrap();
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
    fn a_confirmed_entry_the_baseline_lacks_is_an_error() {
        let orphan = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 2
            name = "Fake Gone"
            needs = "bombs"
            why = "gone"
            evidence = ["fake-trace"]
        "#;
        let (base, conf) = (at("baseline"), at("confirmed"));
        let err = load(&[(&base, BASE), (&conf, orphan)]).unwrap_err();
        assert!(format!("{err:#}").contains("no baseline entry"), "{err:#}");
    }

    /// The maintainer's call (puzzle links spec): an entry no playtest
    /// backs is a guess until one does.
    #[test]
    fn a_confirmed_entry_without_evidence_is_a_guess() {
        let bare = BASE.replace("guess = true", "");
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, BASE), (&conf, &bare)]).unwrap();
        let file = &rooms[0].file;
        assert!(file.link[0].guess && file.check[0].guess && file.flag[0].guess);
        // An exit or arrival has nothing to guess: it still needs evidence.
        let spot = format!("{BASE}\n[[exit]]\nhash = 7\nname = \"Fake Exit\"\n");
        let err = load(&[(&base, &spot), (&conf, &spot)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
    }

    const SPOTS: &str = r#"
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
    fn spot_entries_go_to_derive_not_over_the_baseline() {
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, BASE), (&conf, SPOTS)]).unwrap();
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
        let err = load(&[(&base, SPOTS)]).unwrap_err();
        assert!(
            format!("{err:#}").contains("belongs in confirmed"),
            "{err:#}"
        );
    }

    #[test]
    fn a_spot_link_names_two_spots() {
        let (base, conf) = (at("baseline"), at("confirmed"));
        let bad = |from: &str, to: &str| {
            let text = SPOTS
                .replacen("from = \"-33.5,109.8,10.7\"", from, 1)
                .replacen("to = \"-45,104.9,11\"", to, 1);
            format!("{:#}", load(&[(&base, BASE), (&conf, &text)]).unwrap_err())
        };
        assert!(bad("", "to = \"1,2,3\"").contains("no `from`"));
        assert!(bad("from = \"1,2,3\"", "to = 0").contains("names a spot `to`"));
        assert!(bad("from = \"1,2\"", "to = \"1,2,3\"").contains("isn't x,y,z"));
        assert!(bad("from = \"1,2,3\"", "to = \"1,2\"").contains("isn't x,y,z"));
    }

    #[test]
    fn a_confirmed_entry_names_only_flags_its_dungeon_sets() {
        let (base, conf) = (at("baseline"), at("confirmed"));
        let unset = SPOTS.replace("flag:#1a2b3c4d", "flag:#0badf1a6");
        let err = load(&[(&base, BASE), (&conf, &unset)]).unwrap_err();
        assert!(
            format!("{err:#}").contains("no [[flag]] in its dungeon sets"),
            "{err:#}"
        );
        // A flag a confirmed entry places counts as set.
        let placed = SPOTS.replace("flag:#1a2b3c4d", "flag:#5e5e5e5e");
        load(&[(&base, BASE), (&conf, &placed)]).unwrap();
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
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, BASE), (&conf, known)]).unwrap();
        let what: Vec<String> = rooms[0]
            .file
            .knowledge
            .iter()
            .map(Knowledge::what)
            .collect();
        assert_eq!(what, ["check 1", "to 0 (jump)"]);
        let bare = known.replace("evidence = [\"fake-playtest\"]", "");
        let err = load(&[(&base, BASE), (&conf, &bare)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
        let both = known.replace("check = 1", "check = 1\nto = 0");
        let err = load(&[(&base, BASE), (&conf, &both)]).unwrap_err();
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
        let (base, conf) = (at("baseline"), at("confirmed"));
        let rooms = load(&[(&base, BASE), (&conf, pushed)]).unwrap();
        let p = &rooms[0].file.pushable;
        assert_eq!((p.len(), p[0].hash, p[0].moved), (1, 9, false));
        let bare = pushed.replace("evidence = [\"fake-guide 12\"]", "evidence = []");
        let err = load(&[(&base, BASE), (&conf, &bare)]).unwrap_err();
        assert!(format!("{err:#}").contains("no evidence"), "{err:#}");
        let in_base = format!("{BASE}{}", &pushed[pushed.find("[[pushable]]").unwrap()..]);
        let err = load(&[(&base, &in_base)]).unwrap_err();
        assert!(format!("{err:#}").contains("pushable"), "{err:#}");
    }

    #[test]
    fn a_file_must_name_its_own_room_and_a_real_dungeon() {
        let wrong = format!("baseline/{}/room-05.toml", deku());
        assert!(load(&[(&wrong, BASE)]).is_err());
        assert!(load(&[("baseline/fake-cave/room-04.toml", BASE)]).is_err());
    }

    /// Renaming a room keeps its confirmed entries: only NN keys a file.
    #[test]
    fn a_room_name_in_the_file_name_is_only_for_people() {
        let named = format!("baseline/{}/room-04-fake-basement.toml", deku());
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 1
            name = "Fake Chest"
            needs = "bombs"
            why = "web: Bomb 100"
            evidence = ["fake-trace"]
        "#;
        let rooms = load(&[(&named, BASE), (&at("confirmed"), confirmed)]).unwrap();
        assert_eq!(rooms[0].file.room, 4);
        let twice = load(&[(&named, BASE), (&at("baseline"), BASE)]).unwrap_err();
        assert!(format!("{twice:#}").contains("second file"), "{twice:#}");
    }

    #[test]
    fn every_dungeon_is_live_and_nothing_else() {
        needs_names!();
        let folders: Vec<String> = DUNGEONS.iter().map(|d| folder(d.node.get())).collect();
        for live in LIVE {
            assert!(
                folders.iter().any(|f| f == live),
                "LIVE `{live}` is no dungeon's folder: {folders:?}"
            );
        }
        // Every dungeon reads its room logic: a room file is no longer a
        // hand rule's stand-in anywhere.
        for f in &folders {
            assert!(LIVE.contains(&f.as_str()), "`{f}` isn't LIVE");
        }
    }

    /// An area's map file is a room of its map, numbered in the file, and
    /// waits for its area to go live: until then the hand rules stand.
    #[test]
    fn a_map_check_waits_for_its_area_to_go_live() {
        needs_names!();
        let child = map::DEATH_MOUNTAIN_CRATER_CHILD.get();
        let area = areas::area(child);
        let at = |tier: &str| format!("{tier}/{area}/{}", areas::file(child));
        let book =
            crate::rules::Book::from_parts(crate::rules::files::FILES, &[(&at("baseline"), BASE)])
                .unwrap();
        let room = &book.rooms[0];
        assert_eq!((room.node.as_str(), room.file.room), (child, 4));
        assert!(!room.live, "Death Mountain Crater isn't live yet");
        let hand = crate::rules::Book::from_files(crate::rules::files::FILES).unwrap();
        assert_eq!(
            book.checks().map(|(h, _)| h).collect::<Vec<_>>(),
            hand.checks().map(|(h, _)| h).collect::<Vec<_>>(),
        );
        assert!(book.with_live(&area).rooms[0].live);
        // A confirmed file for the map names the baseline's room.
        let other = BASE.replace("room = 4", "room = 5");
        let err = load(&[(&at("baseline"), BASE), (&at("confirmed"), &other)]).unwrap_err();
        assert!(format!("{err:#}").contains("no baseline room"), "{err:#}");
        assert!(load(&[(&format!("baseline/{area}/map-fake-vale.toml"), BASE)]).is_err());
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
        let at = |node: &str| format!("baseline/{area}/{}", areas::file(node));
        let adult_room = BASE
            .replace("room = 4", "room = 3")
            .replace("to = 0", "to = 3")
            .replace(
                "needs = \"slingshot\"\n        why = \"superset\"",
                "needs = \"bow\"\n        why = \"superset\"",
            );
        let files = [(at(child), BASE.to_owned()), (at(adult), adult_room)];
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let book = crate::rules::Book::from_parts(crate::rules::files::FILES, &files)
            .unwrap()
            .with_live(&area);
        let needs = book.check(1).unwrap().needs.to_string();
        assert!(
            needs.contains("adult") && needs.contains("child") && needs.contains("bow"),
            "{needs}"
        );
        let twice = (BASE.replace("hash = 0x1a2b3c4d", "hash = 0x1a2b3c4e"))
            .replace("room = 4", "room = 5");
        let err = load(&[
            (&format!("baseline/{}/room-04.toml", deku()), BASE),
            (&format!("baseline/{}/room-05.toml", deku()), &twice),
        ])
        .unwrap_err();
        assert!(format!("{err:#}").contains("two rooms"), "{err:#}");
    }

    /// A gold skulltula two parts of one map reach stands in each, under
    /// one rule; a confirmed entry naming no part stands for every copy.
    #[test]
    fn a_check_in_two_parts_of_one_map_keeps_one_rule() {
        needs_names!();
        let child = map::KOKIRI_FOREST_CHILD.get();
        let area = areas::area(child);
        let at = |tier: &str| format!("{tier}/{area}/{}", areas::file(child));
        let two = format!(
            "{PARTS}\n[[check]]\nhash = 1\nname = \"Fake Chest\"\nneeds = \"always\"\nwhy = \"from below\"\n"
        );
        let rooms = load(&[(&at("baseline"), &two)]).unwrap();
        let parts: Vec<_> = rooms[0].file.check.iter().map(|c| c.part).collect();
        assert_eq!(parts, [Some(k("b")), None]);
        let book =
            crate::rules::Book::from_parts(crate::rules::files::FILES, &[(&at("baseline"), &two)])
                .unwrap()
                .with_live(&area);
        assert_eq!(book.check(1).unwrap().needs.to_string(), "always");
        let confirmed = r#"
            room = 4
            name = "Room04"
            [[check]]
            hash = 1
            name = "Fake Chest"
            needs = "bombs"
            why = "played"
            evidence = ["fake-trace"]
        "#;
        let rooms = load(&[(&at("baseline"), &two), (&at("confirmed"), confirmed)]).unwrap();
        let checks = &rooms[0].file.check;
        assert_eq!(checks.len(), 2);
        assert!(checks.iter().all(|c| c.needs == "bombs"), "{checks:?}");
        assert_eq!(checks.iter().map(|c| c.part).collect::<Vec<_>>(), parts);
    }

    /// A ride's `bean:<soil>` needs a soil some room plants, and the book
    /// reads it as the flag that planting gives.
    #[test]
    fn a_bean_ride_needs_its_soil_planted() {
        let ride = PARTS.replace("needs = \"hookshot\"", "needs = \"bean:77\"");
        let err = load(&[(&at("baseline"), &ride)]).unwrap_err();
        assert!(format!("{err:#}").contains("no [[bean]] plants"), "{err:#}");
        let planted = format!(
            "{ride}\n[[bean]]\nsoil = 77\npart = \"b\"\nneeds = \"magic-beans\"\nwhy = \"fake soil\"\n"
        );
        let rooms = load(&[(&at("baseline"), &planted)]).unwrap();
        let bean = &rooms[0].file.bean[0];
        assert_eq!((bean.word().as_str(), bean.part), ("bean:77", Some(k("b"))));
        needs_names!();
        let book = crate::rules::Book::from_files(crate::rules::files::FILES).unwrap();
        let ctx = crate::rules::Ctx::for_checks();
        assert_eq!(
            book.resolve("bean:77", &ctx).unwrap(),
            crate::rules::Need::Flag("bean:77".into())
        );
        assert!(book.resolve("bean:soil", &ctx).is_err());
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
            crate::rules::Book::from_parts(crate::rules::files::FILES, &[(&at("baseline"), text)])
        };
        assert!(book(BASE).is_ok());
        assert!(book(&bad).is_err());
    }
}
