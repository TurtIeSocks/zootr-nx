//! A marked breakable that drops as Link lifts it: the bug rock and the
//! bug grass, which let a bug out on the lift when Link has a bottle, and
//! otherwise drop something on the break. The game drops a placement's
//! `Drop__DropActor` on every drop it asks for, before it reads any table
//! (`research/drops.md`), so a dealt one dropped its item on the lift. And
//! a holder drops once: after a bug on the lift, its break drops nothing.
//! Its copy lists two tables for each actor the seed deals it, both named
//! for that actor: the lift's, which drops nothing (a dealt one lets no
//! bug out, the maintainer's call), and the break's, dropping the actor.
//! Its placement names the actor as its `Drop__DropTable`, which picks,
//! among the tables for the drop's reason, the one of that name, as a
//! vanilla pot's does. Each file is the copy's own, renamed for it, since
//! packs sharing a file share whichever loaded first.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, BymlMap, murmur3};
use ounce_romfs::{ActorPack, pack_path};

use crate::checks::{self, DYNAMIC, GYAML};
use crate::known::{Name, actor, field};
use crate::standins::chain::each_row;
use crate::standins::{actor_path, component, doc, raw, renamed, resolved, with_ref, work};

/// The hosts that drop as they're lifted. A test holds it to the game's
/// data.
const LIFTERS: [&Name; 2] = [actor::OBJ_LIFT_ROCK_A_03, actor::OBJ_PLANT_GRASS_A_03];

/// The placement field that names a lifter's drop.
pub const TABLE: &str = "Dynamic.Drop__DropTable";

/// The actors each lifter is dealt, by host.
pub type Dealt = BTreeMap<String, BTreeSet<String>>;

/// A file a copy adds: its path, its doc and the host file it's sized like.
type File = (String, BymlDoc, String);

/// Whether `holder` drops as it's lifted, so its drop goes in its copy's
/// tables, named in its placement's [`TABLE`].
pub fn lifts(holder: &str) -> bool {
    LIFTERS.iter().any(|l| l.get() == holder)
}

/// The actor `placement` drops: its `Drop__DropActor`, or the
/// `Drop__DropTable` of a lifter's copy, which names it.
pub fn dropped(placement: &Byml) -> Option<&str> {
    let dynamic = placement.as_map().ok()?.get(DYNAMIC)?;
    let copy = checks::str_field(placement, GYAML)
        .is_some_and(|g| (LIFTERS.iter()).any(|l| super::marked(l.get()).is_ok_and(|m| m == g)));
    checks::str_field(dynamic, checks::DROP_ACTOR).or_else(|| {
        copy.then(|| checks::str_field(dynamic, field::DROP_DROP_TABLE))
            .flatten()
    })
}

/// `actor`, the ActorParam of `host`'s copy `name`, pointed at drops of
/// its own holding a lift table and a break table for each of `dealt`,
/// when `host` drops anything on the lift, and the files those drops add.
/// Otherwise `actor` as it was, and none.
pub(super) fn own_drops(
    host: &ActorPack,
    name: &str,
    actor: File,
    dealt: &BTreeSet<String>,
) -> Result<(File, Vec<File>)> {
    let param = (host.actor_param()?).with_context(|| format!("{} has no actor", host.name))?;
    let Some(drop_like) = component(&param, field::DROP_REF).map(|r| pack_path(&r)) else {
        return Ok((actor, Vec::new()));
    };
    let list = field::DROP_TABLE_RESOURCE_LIST.get();
    let tables = match resolved(host, &drop_like)?.get(list) {
        Some(tables) if !dealt.is_empty() => tables.as_array()?.to_vec(),
        _ => return Ok((actor, Vec::new())),
    };
    let mut lift = None;
    let mut broken = None;
    for table in &tables {
        let path = pack_path(table.as_string()?);
        let slot = match lifted(&resolved(host, &path)?) {
            true => &mut lift,
            false => &mut broken,
        };
        slot.get_or_insert(path);
    }
    let (Some(lift), Some(broken)) = (lift, broken) else {
        return Ok((actor, Vec::new()));
    };
    let sub_like = (resolved(host, &broken)?.get(field::SUB_TABLE_LIST.get()))
        .and_then(|s| s.as_array().ok()?.first()?.as_string().ok())
        .map(|s| pack_path(s))
        .with_context(|| format!("{}'s break drops from no sub-table", host.name))?;
    let mut files: Vec<File> = Vec::new();
    let mut listed = tables;
    for dropped in dealt {
        let own = |like: &str, end: &str| renamed(like, &format!("{name}_{dropped}{end}"));
        let named = (field::DROP_TABLE_NAME.get(), text(dropped));

        let at = own(&lift, "_Lift");
        files.push((
            at.clone(),
            edited(
                host,
                &lift,
                [
                    named.clone(),
                    (field::SUB_TABLE_LIST.get(), Byml::Array(vec![])),
                ],
            )?,
            lift.clone(),
        ));
        listed.push(text(&work(&at)));

        let sub = own(&sub_like, "");
        let subs = (
            field::SUB_TABLE_LIST.get(),
            Byml::Array(vec![text(&work(&sub))]),
        );
        let at = own(&broken, "");
        files.push((
            at.clone(),
            edited(host, &broken, [named, subs])?,
            broken.clone(),
        ));
        listed.push(text(&work(&at)));
        files.push((sub, dropping(host, &sub_like, dropped)?, sub_like.clone()));
    }
    let at = renamed(&drop_like, name);
    let drops = edited(host, &drop_like, [(list, Byml::Array(listed))])?;
    files.push((at.clone(), drops, drop_like));
    let (path, actor, like) = actor;
    let actor = doc(
        with_ref(actor.root.as_map()?, field::DROP_REF, &at)?,
        &actor,
    );
    Ok(((path, actor, like), files))
}

/// Whether drop table `table` drops as its actor is lifted.
fn lifted(table: &BymlMap) -> bool {
    let lifted = murmur3(field::LIFTED.get().as_bytes());
    match table.get(field::DROP_REASON.get()) {
        Some(Byml::U32(reason)) => *reason == lifted,
        Some(Byml::I32(reason)) => *reason as u32 == lifted,
        _ => false,
    }
}

fn text(s: &str) -> Byml {
    Byml::String(s.into())
}

/// `host`'s file at `path` with each key set to its value, over its own
/// values so a `$parent` it names stays.
fn edited<const N: usize>(host: &ActorPack, path: &str, set: [(&str, Byml); N]) -> Result<BymlDoc> {
    let mut doc = BymlDoc::parse(&raw(host, path)?)?;
    let own = doc.root.as_mut_map()?;
    for (key, value) in set {
        own.insert(key.into(), value);
    }
    Ok(doc)
}

/// `host`'s drop sub-table at `path` with each row dropping its count of
/// `actor`, as the kind of row a pot's Red Rupee drop is, which drops
/// what it names (`standins::chain`).
fn dropping(host: &ActorPack, path: &str, actor: &str) -> Result<BymlDoc> {
    let key = field::ITEMS.get();
    let rows =
        (resolved(host, path)?.get(key).cloned()).with_context(|| format!("{path} has no rows"))?;
    let mut doc = BymlDoc::parse(&raw(host, path)?)?;
    let own = doc.root.as_mut_map()?;
    own.insert(key.into(), rows);
    let kind = Byml::U32(murmur3(field::RUPEE.get().as_bytes()));
    let named = text(&work(&actor_path(actor)));
    each_row(own, |row| {
        let row = row.as_mut_map()?;
        row.insert(field::DROP_ACTOR_NAME.get().into(), named.clone());
        row.insert(field::TYPE.get().into(), kind.clone());
        Ok(())
    })?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ounce_formats::{Byml, BymlMap, murmur3};
    use ounce_romfs::{ActorPack, pack_path};

    use super::super::{GRASS, MARKED, Model, ROCK, copy_files, marked};
    use super::LIFTERS;
    use crate::checks::{DYNAMIC, GYAML};
    use crate::known::{Name, actor, field};
    use crate::standins::{clone_pack, component, resolved};

    const FAKE: &str = "Obj_FakeStandIn_001";

    /// `host`'s marked copy dealt `dealt`, as `write` writes it.
    fn copy_of(host: &ActorPack, model: &Model, dealt: &BTreeSet<String>) -> ActorPack {
        let name = marked(&host.name).unwrap();
        clone_pack(host, &name, copy_files(host, model, dealt).unwrap()).unwrap()
    }

    fn fakes(n: usize) -> BTreeSet<String> {
        (1..=n).map(|i| format!("Obj_FakeStandIn_{i:03}")).collect()
    }

    fn strings(b: &Byml) -> Vec<String> {
        let list = b.as_array().unwrap().iter();
        list.map(|s| s.as_string().unwrap().to_string()).collect()
    }

    fn at(m: &BymlMap, key: &Name) -> Option<Byml> {
        m.get(key.get()).cloned()
    }

    /// Each drop table `pack` drops from: whether it's the lift's, the
    /// name a placement picks it by, and the actors its rows name. A host
    /// with no drop of its own (a fern, a sign) has none.
    fn drops(pack: &ActorPack) -> Vec<(bool, String, Vec<String>)> {
        let param = pack.actor_param().unwrap().unwrap();
        let Some(drop) = component(&param, field::DROP_REF) else {
            return Vec::new();
        };
        let drop = resolved(pack, &pack_path(&drop)).unwrap();
        let tables = strings(&at(&drop, field::DROP_TABLE_RESOURCE_LIST).unwrap());
        let one = |table: &String| {
            let table = resolved(pack, &pack_path(table)).unwrap();
            let name = at(&table, field::DROP_TABLE_NAME)
                .map_or(String::new(), |n| n.as_string().unwrap().to_string());
            let subs = strings(&at(&table, field::SUB_TABLE_LIST).unwrap());
            let rows = subs.iter().flat_map(|s| {
                let sub = resolved(pack, &pack_path(s)).unwrap();
                let rows = at(&sub, field::ITEMS).map(|r| r.as_array().unwrap().to_vec());
                rows.unwrap_or_default().into_iter().map(|r| {
                    let named = at(r.as_map().unwrap(), field::DROP_ACTOR_NAME);
                    named.map_or(String::new(), |n| n.as_string().unwrap().to_string())
                })
            });
            (super::lifted(&table), name, rows.collect())
        };
        tables.iter().map(one).collect()
    }

    #[test]
    fn a_lifter_s_copy_drops_nothing_on_the_lift_and_its_actor_on_the_break() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dealt = fakes(2);
        for (host, model) in [
            (actor::OBJ_LIFT_ROCK_A_03, &ROCK),
            (actor::OBJ_PLANT_GRASS_A_03, &GRASS),
        ] {
            let host = ActorPack::load(&romfs, host).unwrap();
            let theirs = drops(&host);
            let ours = drops(&copy_of(&host, model, &dealt));
            assert_eq!(ours[..theirs.len()], theirs[..], "{}", host.name);
            for name in &dealt {
                let picked: Vec<_> = ours.iter().filter(|(_, n, _)| n == name).collect();
                let named = format!("Work/Actor/{name}.engine__actor__ActorParam.gyml");
                let mut found: Vec<_> = picked.iter().map(|(l, _, r)| (*l, r.clone())).collect();
                found.sort();
                assert_eq!(
                    found,
                    [(false, vec![named]), (true, vec![])],
                    "{}",
                    host.name
                );
            }
        }
    }

    #[test]
    fn a_lifter_s_named_row_drops_as_a_pot_s_red_rupee_does() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let host = ActorPack::load(&romfs, actor::OBJ_LIFT_ROCK_A_03).unwrap();
        let copy = copy_of(&host, &ROCK, &fakes(1));
        let name = marked(&host.name).unwrap();
        let sub = format!("Drop/DropSubTable/{name}_{FAKE}.game__drop__DropSubTable.bgyml");
        let sub = resolved(&copy, &sub).unwrap();
        let row = sub[field::ITEMS.get()].as_array().unwrap()[0].clone();
        let row = row.as_map().unwrap().clone();
        let rupee = murmur3(field::RUPEE.get().as_bytes());
        assert_eq!(row[field::TYPE.get()], Byml::U32(rupee));
    }

    #[test]
    fn the_lifters_are_the_marked_hosts_dropping_on_the_lift() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (host, _) in MARKED {
            let pack = ActorPack::load(&romfs, host).unwrap();
            let lifts = drops(&pack).iter().any(|(lift, ..)| *lift);
            assert_eq!(lifts, LIFTERS.contains(&host), "{host}");
        }
    }

    #[test]
    fn a_copy_dealt_nothing_or_without_a_lift_drop_adds_no_drop_files() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for (host, dealt) in [
            (actor::OBJ_LIFT_ROCK_A_01, fakes(1)),
            (actor::OBJ_LIFT_ROCK_A_03, fakes(0)),
        ] {
            let host = ActorPack::load(&romfs, host).unwrap();
            let files = copy_files(&host, &ROCK, &dealt).unwrap();
            assert_eq!(files.len(), 2, "its actor and its ModelInfo");
        }
        // And no copy changes a file its host's pack has.
        for (host, model) in MARKED {
            let host = ActorPack::load(&romfs, host).unwrap();
            let copy = copy_of(&host, model, &fakes(1));
            for file in host.files() {
                assert_eq!(copy.raw(&file), host.raw(&file), "{}: {file}", host.name);
            }
        }
    }

    #[test]
    fn a_lifter_s_copy_drops_what_its_table_names() {
        if crate::game::dev_dump().is_none() {
            return;
        }
        let placed = |gyaml: &str| {
            let dynamic = Byml::from_iter([(field::DROP_DROP_TABLE.get(), Byml::from(FAKE))]);
            Byml::from_iter([(GYAML, Byml::from(gyaml)), (DYNAMIC, dynamic)])
        };
        let copy = marked(actor::OBJ_LIFT_ROCK_A_03.get()).unwrap();
        assert_eq!(super::dropped(&placed(&copy)), Some(FAKE));
        // A pot's table names a table, not what it drops.
        assert_eq!(super::dropped(&placed(actor::OBJ_POT_A_01.get())), None);
    }
}
