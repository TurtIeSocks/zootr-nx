//! Your entries laid over a leaf's derived ones (logic layout spec,
//! "Layering"): yours beats derived, deeper beats shallower. At a leaf,
//! each key holds the deepest of your entries from the leaf up to its
//! place, else the leaf's own derived entry. Derived entries never
//! inherit: derive writes only at the leaves.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};

use super::named::flags_named;
use super::parse::{parse_rules, unique};
use super::tree::{self, Leaf, Tree};
use super::{Entry, Expr, Flag, Knowledge, Level, Overruled, RoomFile, Spots, mapped};
use crate::rules::data::Origin;
use crate::rules::defeat;

/// Each entry of yours, by where it's written: its key, and whether it
/// found a derived entry in some leaf below it.
#[derive(Default)]
pub(super) struct Found(BTreeMap<(String, u32), (Origin, String, bool)>);

impl Found {
    fn note(&mut self, origin: Origin, key: String, hit: bool) {
        let slot = (origin.path.clone(), origin.line);
        self.0.entry(slot).or_insert((origin, key, false)).2 |= hit;
    }

    /// One of yours that no leaf below it derives is a typo, or a derived
    /// entry a new derive dropped: each is named, one a line.
    pub(super) fn check(&self) -> Result<()> {
        let missed: Vec<String> = (self.0.values())
            .filter(|(_, _, hit)| !hit)
            .map(|(origin, key, _)| {
                format!("{origin}: {key} of yours matches no derived entry in any leaf below it")
            })
            .collect();
        if !missed.is_empty() {
            bail!("{}", missed.join("\n"));
        }
        Ok(())
    }
}

/// The derived rules entries of yours replaced in one list, by slot.
type Swapped = Vec<(usize, String, Expr)>;

/// Your files from `leaf` up to its place laid over its derived room
/// `base`, shallowest first, so the deepest is laid last and wins. What
/// names a spot goes to `spots`, for derive. Each flag an entry names
/// goes in `named`, each entry's match in `found`, and each derived rule
/// one of yours replaced in `overruled`.
pub(super) fn lay_leaf(
    tree: &Tree,
    leaf: &Leaf,
    base: &mut RoomFile,
    spots: &mut Spots,
    named: &mut Vec<(String, String, u32)>,
    found: &mut Found,
    overruled: &mut Vec<Overruled>,
) -> Result<()> {
    let (mut by_link, mut by_check, mut by_flag) = (Swapped::new(), Swapped::new(), Swapped::new());
    let mut by_rupee = Swapped::new();
    // Shallowest first, so the deepest is laid last and wins.
    for layer in tree.yours(leaf).into_iter().rev() {
        let Some(&(path, ..)) = layer.first() else {
            continue;
        };
        let at = || path.rsplit_once('/').map_or(path, |(d, _)| d).to_owned();
        let (top, mut file) = tree::room(Some(base.room), &layer).with_context(at)?;
        parse_rules(&mut file).with_context(at)?;
        super::parse::own_rules(&file).with_context(at)?;
        super::pins::required(&file).with_context(at)?;
        if let Some(hot) = top.hot {
            base.hot = hot;
        }
        if let Some(parts) = top.hot_parts {
            base.hot_parts = parts;
        }
        let mut lay = || -> Result<Vec<(Origin, String, bool)>> {
            for (expr, key, origin) in file.rules() {
                let what = format!("{origin}: {key}");
                named.extend(flags_named(expr).map(|h| (leaf.node.clone(), what.clone(), h)));
            }
            let (mut placed, flags): (Vec<Flag>, Vec<Flag>) = std::mem::take(&mut file.flag)
                .into_iter()
                .partition(|f| f.at.is_some());
            let mut links = std::mem::take(&mut file.spot_link);
            links.iter_mut().try_for_each(Entry::settle)?;
            lay_spots(&mut spots.link, links, |l| (l.from, l.to, l.via));
            placed.iter_mut().try_for_each(Entry::settle)?;
            lay_spots(&mut spots.flag, placed, |f| f.hash);
            lay_spots(&mut spots.floor, std::mem::take(&mut file.floor), |f| f.at);
            for p in &file.part {
                ensure!(
                    !p.evidence.is_empty(),
                    "{}: part {} of yours has no evidence",
                    p.origin,
                    p.key
                );
            }
            lay_spots(&mut spots.part, std::mem::take(&mut file.part), |p| p.key);
            for n in std::mem::take(&mut file.part_name) {
                ensure!(
                    !n.name.trim().is_empty(),
                    "{}: part {} of yours is named nothing",
                    n.origin,
                    n.part
                );
                // The deepest layer's name wins.
                base.part_name.retain(|m| (m.part, m.at) != (n.part, n.at));
                base.part_name.push(n);
            }
            for w in &file.wall {
                ensure!(
                    !w.evidence.is_empty(),
                    "{}: wall from {} of yours has no evidence",
                    w.origin,
                    w.from
                );
            }
            lay_spots(&mut spots.wall, std::mem::take(&mut file.wall), |w| {
                (w.from, w.to)
            });
            if let Some(g) = file.grotto.first() {
                bail!(
                    "{}: a grotto is derive's: a wrong one is a derive fix",
                    g.origin
                );
            }
            for p in std::mem::take(&mut file.pushable) {
                ensure!(
                    !p.evidence.is_empty(),
                    "{}: pushable {} has no evidence",
                    p.origin,
                    p.hash
                );
                let twice = (base.pushable.iter()).any(|q| q.hash == p.hash);
                ensure!(
                    !twice,
                    "{}: pushable {} is recorded twice",
                    p.origin,
                    p.hash
                );
                base.pushable.push(p);
            }
            mapped::lay(&mut base.mapped, std::mem::take(&mut file.mapped))?;
            file.check.iter_mut().for_each(|c| c.confirmed = true);
            let mut out = lay_over(&mut base.link, std::mem::take(&mut file.link), &mut by_link)?;
            out.extend(lay_over(
                &mut base.check,
                std::mem::take(&mut file.check),
                &mut by_check,
            )?);
            for f in &flags {
                let drawn = (base.flag.iter()).any(|b| b.hash == f.hash && !b.defeats.is_empty());
                ensure!(
                    !drawn || defeat::asks(&f.expr),
                    "{}: enemies the seed may draw anew set {}, so its rule of yours says `defeat`",
                    f.origin,
                    f.key()
                );
            }
            out.extend(lay_over(&mut base.flag, flags, &mut by_flag)?);
            out.extend(lay_over(
                &mut base.rupee,
                std::mem::take(&mut file.rupee),
                &mut by_rupee,
            )?);
            let mut none = Swapped::new();
            out.extend(lay_over(
                &mut base.bean,
                std::mem::take(&mut file.bean),
                &mut none,
            )?);
            add(&mut base.knowledge, std::mem::take(&mut file.knowledge))?;
            add_levels(&mut base.level, std::mem::take(&mut file.level))?;
            out.extend(lay_over(
                &mut base.exit,
                std::mem::take(&mut file.exit),
                &mut none,
            )?);
            out.extend(lay_over(
                &mut base.arrival,
                std::mem::take(&mut file.arrival),
                &mut none,
            )?);
            Ok(out)
        };
        for (origin, key, hit) in lay().with_context(at)? {
            found.note(origin, key, hit);
        }
    }
    overruled.extend(pair(&base.link, by_link));
    overruled.extend(pair(&base.check, by_check));
    overruled.extend(pair(&base.flag, by_flag));
    overruled.extend(pair(&base.rupee, by_rupee));
    Ok(())
}

/// `deeper` laid over `all`, each in place of the shallower entries with
/// its `key`.
fn lay_spots<T, K: PartialEq>(all: &mut Vec<T>, deeper: Vec<T>, key: impl Fn(&T) -> K) {
    all.retain(|a| !deeper.iter().any(|d| key(d) == key(a)));
    all.extend(deeper);
}

/// Each entry of yours in `laid` beside the derived rule it replaced.
fn pair<T: Entry>(laid: &[T], swapped: Swapped) -> impl Iterator<Item = Overruled> + '_ {
    swapped.into_iter().filter_map(|(i, needs, expr)| {
        let hand = &laid[i];
        let (hand_needs, hand_expr) = hand.rule()?;
        Some(Overruled {
            key: hand.key(),
            needs: hand_needs.to_owned(),
            expr: hand_expr.clone(),
            evidence: hand.evidence().to_vec(),
            origin: hand.origin().clone(),
            derived: (needs, expr),
        })
    })
}

/// Each of your entries in place of the derived entry with its key, or
/// of every derived entry its key names loosely: a room link of yours
/// that names no part stands for the room's every link to that room by
/// that way, whatever part each leaves from (room parts spec: yours
/// names parts by spot). Says of each whether it found one, and puts
/// each derived rule it replaces in `swapped`.
fn lay_over<T: Entry>(
    base: &mut [T],
    yours: Vec<T>,
    swapped: &mut Swapped,
) -> Result<Vec<(Origin, String, bool)>> {
    unique(&yours)?;
    let mut out = vec![];
    for mut c in yours {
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
            out.push((c.origin().clone(), key, false));
            continue;
        };
        out.push((c.origin().clone(), key, true));
        for &i in &slots {
            let derived = tree::is_baseline(&base[i].origin().path);
            if let Some((needs, expr)) = base[i].rule().filter(|_| derived) {
                swapped.push((i, needs.to_owned(), expr.clone()));
            }
        }
        for &i in rest {
            let mut copy = c
                .copy()
                .context("one entry of yours for two derived entries")?;
            copy.adopt(&base[i]);
            base[i] = copy;
        }
        c.adopt(&base[last]);
        base[last] = c;
    }
    Ok(out)
}

/// [`lay_over`], where each confirmed entry has to find a baseline one.
pub(in crate::rules) fn overlay<T: Entry>(base: &mut [T], confirmed: Vec<T>) -> Result<()> {
    for (origin, key, found) in lay_over(base, confirmed, &mut Swapped::new())? {
        ensure!(found, "{origin}: confirmed {key} has no baseline entry");
    }
    Ok(())
}

/// Each level marker of yours in place of the derived one for its
/// marker, else added: derive doesn't write markers yet (Water Temple
/// levels spec, part 2), so one of yours needs no derived entry.
fn add_levels(base: &mut Vec<Level>, yours: Vec<Level>) -> Result<()> {
    unique(&yours)?;
    for mut l in yours {
        l.settle()?;
        match base.iter().position(|b| b.key() == l.key()) {
            Some(i) => {
                l.adopt(&base[i]);
                base[i] = l;
            }
            None => base.push(l),
        }
    }
    Ok(())
}

/// Knowledge only comes from playtests, so only yours adds it.
fn add(base: &mut Vec<Knowledge>, yours: Vec<Knowledge>) -> Result<()> {
    for k in yours {
        ensure!(
            !k.evidence.is_empty(),
            "{}: {} of yours has no evidence",
            k.origin,
            k.key()
        );
        ensure!(
            base.iter().all(|b| b.key() != k.key()),
            "{}: two entries for {}",
            k.origin,
            k.key()
        );
        base.push(k);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use oot_api::Area;

    use super::super::load::tests::{BASE, area_place, load};
    use super::super::tree::tests::split;
    use super::super::{Key, Point};
    use crate::rules::data::pairs;

    /// Kokiri Forest with both age maps derived from [`BASE`], check 1 in
    /// each, check 2 in the child's alone, and `yours` as `(folder, text)`.
    fn forest(yours: &[(&str, &str)]) -> Vec<(String, String)> {
        let place = area_place(
            Area::KokiriForest,
            true,
            &[
                ("map-child", "kokiri-forest-child"),
                ("map-adult", "kokiri-forest-adult"),
            ],
        );
        let child = format!("{BASE}\n[[check]]\nhash = 2\nneeds = \"always\"\nwhy = \"x\"\n");
        let adult = BASE
            .replace("room = 4", "room = 3")
            .replace("to = 0", "to = 3");
        let mut files = vec![place];
        files.extend(split("areas/kokiri-forest/map-child", true, &child));
        files.extend(split("areas/kokiri-forest/map-adult", true, &adult));
        for (dir, text) in yours {
            files.push((
                format!("areas/kokiri-forest/{dir}checks.toml"),
                (*text).to_owned(),
            ));
        }
        files
    }

    fn check(hash: u64, needs: &str) -> String {
        format!(
            "[[check]]\nhash = {hash}\nneeds = \"{needs}\"\nwhy = \"x\"\nevidence = [\"fake-trace\"]\n"
        )
    }

    /// Each map's check 1 and 2 needs, child first.
    fn needs(files: &[(String, String)]) -> Vec<Vec<(u64, String)>> {
        let (rooms, _) = load(&pairs(files)).unwrap();
        let mut by_room: Vec<(u32, Vec<(u64, String)>)> = (rooms.iter())
            .map(|r| {
                let checks = r.file.check.iter().map(|c| (c.hash, c.needs.clone()));
                (r.file.room, checks.collect())
            })
            .collect();
        by_room.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        by_room.into_iter().map(|(_, c)| c).collect()
    }

    #[test]
    fn a_fix_at_the_place_counts_below_and_deeper_beats_shallower() {
        needs_names!();
        let root = check(1, "bombs");
        let got = needs(&forest(&[("", &root)]));
        assert_eq!(got[0][0], (1, "bombs".into()));
        assert_eq!(got[1][0], (1, "bombs".into()));
        let adult = check(1, "hammer");
        let got = needs(&forest(&[("", &root), ("map-adult/", &adult)]));
        assert_eq!(
            got[0][0],
            (1, "bombs".into()),
            "the child's map keeps the place's"
        );
        assert_eq!(got[1][0], (1, "hammer".into()), "the adult's own wins");
    }

    /// The derive benchmark's pairs: under a deeper entry of yours too,
    /// what each leaf keeps is the derived rule.
    #[test]
    fn each_leaf_keeps_the_derived_rule_one_of_yours_replaced() {
        needs_names!();
        let files = forest(&[
            ("", &check(1, "bombs")),
            ("map-adult/", &check(1, "hammer")),
        ]);
        let (mut rooms, _) = load(&pairs(&files)).unwrap();
        rooms.sort_by_key(|r| std::cmp::Reverse(r.file.room));
        let got: Vec<Vec<(&str, &str, &str)>> = (rooms.iter())
            .map(|r| {
                (r.overruled.iter())
                    .map(|o| (o.key.as_str(), o.needs.as_str(), o.derived.0.as_str()))
                    .collect()
            })
            .collect();
        assert_eq!(
            got,
            [
                [("check 1", "bombs", "slingshot")],
                [("check 1", "hammer", "slingshot")],
            ]
        );
    }

    #[test]
    fn one_of_yours_needs_a_derived_entry_in_some_leaf_below() {
        needs_names!();
        // Check 2 is the child's alone: fine from the place.
        let root = format!("{}\n{}", check(1, "bombs"), check(2, "bow"));
        let got = needs(&forest(&[("", &root)]));
        assert_eq!(got[0][1], (2, "bow".into()));
        // In the adult's map, no leaf below derives it.
        let adult = format!("# A note.\n\n{}", check(2, "bow"));
        let err = load(&pairs(&forest(&[("map-adult/", &adult)]))).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "areas/kokiri-forest/map-adult/checks.toml:3: check 2 of yours matches no derived entry"
            ),
            "{err:#}"
        );
    }

    #[test]
    fn derive_writes_only_at_a_leaf() {
        needs_names!();
        let mut files = forest(&[]);
        files.extend(split("areas/kokiri-forest", true, BASE));
        let err = load(&pairs(&files)).unwrap_err();
        assert!(
            format!("{err:#}").contains("derive writes only at a leaf"),
            "{err:#}"
        );
    }

    /// Derive writes a map's grottos (grotto pins spec), each naming parts
    /// its map has. None is yours: a wrong grotto is a derive fix.
    #[test]
    fn a_grotto_is_derives_alone() {
        needs_names!();
        let part = "[[part]]\nkey = \"b\"\nat = \"1,2,3\"\nwhy = \"x\"\n";
        let grotto =
            "[[grotto]]\nmouth = \"1,12,3\"\nparts = [\"b\"]\nchecks = [1]\nstones = [7]\n";
        let leaf = "areas/kokiri-forest/map-child";
        let place = area_place(
            Area::KokiriForest,
            true,
            &[("map-child", "kokiri-forest-child")],
        );
        let files = |derived: &str, yours: Option<&str>| {
            let mut files = vec![place.clone()];
            files.extend(split(leaf, true, &format!("{BASE}\n{part}{derived}")));
            files.extend(yours.map(|t| (format!("{leaf}/spots.toml"), t.to_owned())));
            load(&pairs(&files))
        };
        let (rooms, _) = files(grotto, None).unwrap();
        let [g] = &rooms[0].file.grotto[..] else {
            panic!("{:?}", rooms[0].file.grotto)
        };
        assert_eq!(g.mouth, Point([1.0, 12.0, 3.0]));
        assert_eq!(g.checks, [1]);
        assert_eq!(
            (g.parts.as_slice(), g.stones.as_slice()),
            (&[Key(1)][..], &[7][..])
        );
        let stray = grotto.replace("[\"b\"]", "[\"c\"]");
        let err = files(&stray, None).unwrap_err();
        assert!(format!("{err:#}").contains("part c"), "{err:#}");
        let err = files(grotto, Some(grotto)).unwrap_err();
        assert!(
            format!("{err:#}").contains("a grotto is derive's"),
            "{err:#}"
        );
    }

    #[test]
    fn a_deeper_spot_entry_takes_the_shallower_ones_place() {
        needs_names!();
        let link = |needs: &str| {
            format!(
                "[[link]]\nfrom = \"1,2,3\"\nto = \"4,5,6\"\nvia = \"climb\"\n\
                 needs = \"{needs}\"\nwhy = \"x\"\n"
            )
        };
        let spots = |why: &str, tall: u32| {
            format!(
                "[[floor]]\nat = \"7,8,9\"\nwhy = \"{why}\"\n\
                 [[wall]]\nfrom = \"1,1,1\"\nto = \"2,2,2\"\ntall = {tall}\n\
                 why = \"x\"\nevidence = [\"fake-trace\"]\n"
            )
        };
        let mut files = forest(&[]);
        for (dir, needs, tall) in [("", "bombs", 3), ("map-adult/", "hammer", 5)] {
            let folder = format!("areas/kokiri-forest/{dir}");
            files.push((format!("{folder}links.toml"), link(needs)));
            files.push((format!("{folder}spots.toml"), spots(needs, tall)));
        }
        let (rooms, _) = load(&pairs(&files)).unwrap();
        let adult = &rooms.iter().find(|r| r.file.room == 3).unwrap().spots;
        let [link] = &adult.link[..] else {
            panic!("{:?}", adult.link)
        };
        assert_eq!(link.needs, "hammer");
        assert_eq!(
            (adult.floor.len(), adult.floor[0].why.as_str()),
            (1, "hammer")
        );
        assert_eq!((adult.wall.len(), adult.wall[0].tall), (1, 5.0));
    }
}
