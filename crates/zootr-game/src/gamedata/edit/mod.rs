//! Edits to the GameData document a seed writes: new Bools, Ints, keys,
//! BoolExps and Struct members.

use std::collections::HashSet;

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlMap, murmur3};

use super::*;
use crate::checks::hash_of;
use crate::known::{FlagName, ItemName};

mod exp;
mod unsaved;
pub use exp::*;
pub use unsaved::*;

/// Append a Bool named each of `names` to the GameData document's `Bool`
/// table, defaulting to false. Each is a copy of the table's first entry
/// with its own hash. The table isn't sorted, so the end will do, and a
/// save from before loads them at their default.
pub fn add_bools(root: &mut Byml, names: &[String]) -> Result<()> {
    add(root, "Bool", names, |_| true)
}

/// Give each new placement in `twins` (a placement's hash, then its
/// copy's) a key like the placement's: reset and area alike. A placement
/// with no key gives its copy none. The table stays sorted by hash, as
/// the game's is. Returns how many it added.
pub fn add_keys(root: &mut Byml, twins: &[(u64, u64)]) -> Result<usize> {
    let entries = table(root, KEYED)?;
    let mut added = Vec::new();
    for &(of, copy) in twins {
        let Ok(at) = entries.binary_search_by_key(&Some(of), hash_of) else {
            continue;
        };
        let mut entry = entries[at].as_map()?.clone();
        entry.insert("Hash".into(), Byml::U64(copy));
        added.push(Byml::Map(entry));
    }
    let n = added.len();
    for entry in added {
        let hash = hash_of(&entry).context("a key without a hash")?;
        match entries.binary_search_by_key(&Some(hash), hash_of) {
            Ok(_) => bail!("{} already has a key {hash}", field::GAME_DATA),
            Err(at) => entries.insert(at, entry),
        }
    }
    // A save keeps each key that's set, 8 bytes each.
    grow_saves(root, 0, n as i64, 0)?;
    Ok(n)
}

/// The reset type of a breakable's key (pot, crate, rock, grass, hive):
/// kept in the save, cleared by its area's own countdown (bit 64).
/// `docs/research/tracker-flags.md` §16.
pub const BREAKABLE: i64 = 88;
/// The reset bit that clears an entry on every map load, as a shop shelf's
/// key.
const ON_LOAD: i64 = 1;

/// Make every breakable's key clear on each map load as well, so broken
/// pots, crates, rocks, grass and hives come back whenever Link enters an
/// area. Run after [`add_keys`], so twins' keys change too. Returns how
/// many it changed.
pub fn respawn_on_load(root: &mut Byml) -> Result<usize> {
    let mut n = 0;
    for entry in table(root, KEYED)? {
        let entry = entry.as_mut_map()?;
        let Some(reset) = entry.get_mut(&**field::RESET_TYPE_VALUE) else {
            continue;
        };
        if int(reset).ok() == Some(BREAKABLE) {
            *reset = typed(Some(reset), (BREAKABLE | ON_LOAD) as u32)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Make the Bool `flag` go back to its default on every map load as well.
pub fn clear_on_load(root: &mut Byml, flag: &FlagName) -> Result<()> {
    let entry = entry_mut(root, "Bool", murmur3(flag), flag)?;
    let reset = reset_type(entry).with_context(|| format!("{flag} has no reset type"))?;
    set(
        entry,
        field::RESET_TYPE_VALUE.get(),
        (reset | ON_LOAD) as u32,
    )
}

/// [`add_bools`] for the `Int` table, defaulting to 0. Each copies the first
/// Int kept in the save the way Link's rupees and keys are.
pub fn add_ints(root: &mut Byml, names: &[String]) -> Result<()> {
    add(root, "Int", names, is_kept)
}

/// [`add_ints`], each `(name, value)` starting at its value.
pub fn add_valued_ints(root: &mut Byml, ints: &[(String, i64)]) -> Result<()> {
    let names: Vec<String> = ints.iter().map(|(n, _)| n.clone()).collect();
    add_ints(root, &names)?;
    for (name, value) in ints {
        let entry = entry_mut(root, "Int", murmur3(name), name)?;
        let was = entry.get(&**field::DEFAULT_VALUE);
        let value = like(was.context("an Int with no default")?, *value)?;
        set_default(entry, value);
    }
    Ok(())
}

/// [`add_string64s`], each `(name, text)` starting as its text.
pub fn add_valued_string64s(root: &mut Byml, texts: &[(String, &str)]) -> Result<()> {
    let names: Vec<String> = texts.iter().map(|(n, _)| n.clone()).collect();
    add_string64s(root, &names)?;
    for (name, text) in texts {
        let text = Byml::String((*text).into());
        set_default(entry_mut(root, STRING64, murmur3(name), name)?, text);
    }
    Ok(())
}

/// The entry of table `kind` with `hash`, which the error calls `named`,
/// searched from the end, where added ones are.
fn entry_mut<'a>(
    root: &'a mut Byml,
    kind: &str,
    hash: u32,
    named: &dyn Display,
) -> Result<&'a mut BymlMap> {
    let entry = (table(root, kind)?.iter_mut().rev())
        .find(|e| has_hash(e, hash))
        .with_context(|| format!("no {kind} {named}"))?;
    Ok(entry.as_mut_map()?)
}

/// The members a Struct `entry` holds.
fn members(entry: &mut BymlMap) -> Result<&mut Vec<Byml>> {
    let value = entry.get_mut(field::DEFAULT_VALUE.get());
    Ok(value.context("a Struct with no members")?.as_mut_array()?)
}

/// [`add_bools`] for the `String64` table, defaulting to empty. Each copies
/// the first String64 the save keeps, as it keeps a bag's size (the Deku
/// Nut slot's current expansion actor).
pub fn add_string64s(root: &mut Byml, names: &[String]) -> Result<()> {
    add(root, STRING64, names, is_kept)
}

/// The GameData table of 64-byte strings.
const STRING64: &str = "String64";

/// The bytes a save keeps for a String64's text, after its table pair.
const STRING64_TEXT: i64 = 64;

/// False, 0 or empty, typed as `like`.
fn zero(like: Option<&Byml>) -> Option<Byml> {
    Some(match like? {
        Byml::Bool(_) => Byml::Bool(false),
        Byml::I32(_) => Byml::I32(0),
        Byml::U32(_) => Byml::U32(0),
        Byml::I64(_) => Byml::I64(0),
        Byml::U64(_) => Byml::U64(0),
        Byml::String(_) => Byml::String("".into()),
        _ => return None,
    })
}

/// The reset type of a value the save keeps.
const KEPT: i64 = 8;

/// Whether the save keeps entry `e` the way it keeps Link's rupees.
fn is_kept(e: &BymlMap) -> bool {
    reset_type(e) == Some(KEPT)
}

/// Append a saved `UInt64Array` of `len` zeros named each of `names`.
pub fn add_u64_arrays(root: &mut Byml, names: &[String], len: usize) -> Result<()> {
    let text = ARRAY_COUNT + (len * U64_WIDTH) as i64;
    add_sized(root, U64_ARRAY.get(), names, is_kept, text)?;
    for name in names {
        let entry = entry_mut(root, U64_ARRAY.get(), murmur3(name), name)?;
        for key in [field::TOTAL_SIZE, field::ORIGINAL_SIZE] {
            let size = like(entry.get(&**key).context(key)?, len as i64)?;
            entry.insert(key.to_string().into(), size);
        }
    }
    Ok(())
}

/// A saved array's count, before its values.
const ARRAY_COUNT: i64 = 4;
const U64_WIDTH: usize = 8;
const U64_ARRAY: &Name = field::U_INT64_ARRAY;

/// Append an entry to table `kind` named each of `names`, copying the first
/// entry `like` takes, with its value at false or 0.
fn add(
    root: &mut Byml,
    kind: &str,
    names: &[String],
    like: impl Fn(&BymlMap) -> bool,
) -> Result<()> {
    add_sized(root, kind, names, like, text_size(kind)?)
}

/// The bytes of value an entry of table `kind` keeps after the save's
/// table. Fails on a kind whose size there we don't know, an array's say.
fn text_size(kind: &str) -> Result<i64> {
    Ok(match kind {
        "Bool" | "Int" | "UInt" | "Float" | "Enum" => 0,
        STRING64 => STRING64_TEXT,
        _ => bail!("what a saved {kind} takes in a save isn't known"),
    })
}

/// [`add`], each entry taking `text` bytes of value after the save's
/// table.
fn add_sized(
    root: &mut Byml,
    kind: &str,
    names: &[String],
    like: impl Fn(&BymlMap) -> bool,
    text: i64,
) -> Result<()> {
    let mut taken = taken(root)?;
    let entries = table(root, kind)?;
    let template = entries
        .iter()
        .filter_map(|e| e.as_map().ok())
        .find(|e| like(e))
        .with_context(|| format!("the {kind} table has no entry to copy"))?
        .clone();
    let file = save_file(&template)?;
    for name in names {
        let hash = new_hash(&mut taken, name)?;
        let mut entry = template.clone();
        set(&mut entry, "Hash", hash)?;
        let value = zero(template.get(&**field::DEFAULT_VALUE))
            .with_context(|| format!("a {kind}'s default isn't a Bool, an integer or a string"))?;
        set_default(&mut entry, value);
        entries.push(Byml::Map(entry));
    }
    grow_saves(root, file, names.len() as i64, text)
}

/// The bytes one entry takes in a save's table: its hash, then its value
/// or where its value is.
const SAVE_PAIR: i64 = 8;

/// Make room for `n` more entries in save file `file`'s table, each with
/// `text` bytes of value after the table (a String64's text). The game
/// lays a save out by these sizes, so left alone the longer table runs
/// into the values after it and clobbers the first arrays there. A negative
/// `n` takes that many entries' room back.
fn grow_saves(root: &mut Byml, file: i64, n: i64, text: i64) -> Result<()> {
    let table = n * SAVE_PAIR;
    let size = table + n * text;
    let meta = (root.as_mut_map()?)
        .get_mut(&**field::META_DATA)
        .context(field::META_DATA)?
        .as_mut_map()?;
    for (key, by) in [
        (field::ALL_DATA_SAVE_OFFSET, table),
        (field::ALL_DATA_SAVE_SIZE, size),
    ] {
        bump(meta.get_mut(&**key).context(key)?, by)?;
    }
    let Ok(file) = usize::try_from(file) else {
        return Ok(());
    };
    for (key, by) in [
        (field::SAVE_DATA_OFFSET_POS, table),
        (field::SAVE_DATA_SIZE, size),
    ] {
        let sizes = meta.get_mut(&**key).context(key)?.as_mut_array()?;
        bump(sizes.get_mut(file).context(key)?, by)?;
    }
    Ok(())
}

/// Add `by` to integer `v`, keeping its kind.
fn bump(v: &mut Byml, by: i64) -> Result<()> {
    *v = like(v, int(v)? + by)?;
    Ok(())
}

/// Make each of `names` a member of every Struct `like` is a member of
/// (`IsGet` and others), each member's value a new false Bool. The game
/// finds an item's entries through these member lists, and an item with
/// none can't be taken from the floor. `IsGet`'s value is named as the
/// game names one ([`got_flag`]), any other after its Struct's hash. Only
/// Bool values are copied: a Struct whose value for `like` is a count (the
/// bomb bags are in two) is left alone.
pub fn join_structs(root: &mut Byml, like: &ItemName, names: &[ItemName]) -> Result<()> {
    if names.is_empty() {
        return Ok(());
    }
    let like_hash = murmur3(like);
    let bools: HashSet<u64> = table(root, "Bool")?.iter().filter_map(hash_of).collect();
    let mut values = Vec::new();
    for s in table(root, "Struct")?.iter_mut() {
        let s = s.as_mut_map()?;
        let struct_hash = int_of(s, "Hash")? as u32;
        let members = members(s)?;
        let Some(member) = members.iter().find(|m| has_hash(m, like_hash)) else {
            continue;
        };
        let member = member.as_map()?.clone();
        let value = int_of(&member, "Value")? as u32;
        if !bools.contains(&value.into()) {
            continue;
        }
        let is_got = value == got_key(like);
        for name in names {
            let value = match is_got {
                true => got_flag(name),
                false => format!("#{struct_hash:08x}.{name}"),
            };
            let mut m = member.clone();
            set(&mut m, "Hash", murmur3(name))?;
            set(&mut m, "Value", murmur3(&value))?;
            members.push(Byml::Map(m));
            values.push(value);
        }
    }
    ensure!(!values.is_empty(), "{like} is in no Struct");
    add_bools(root, &values)
}

/// An item of our own, `name`, saved as `like` is: its `IsGet` and the
/// rest of `like`'s Bool entries, and its pouch count.
pub fn copy_item(root: &mut Byml, like: &ItemName, name: &ItemName) -> Result<()> {
    join_structs(root, like, &[*name])?;
    copy_member(
        root,
        crate::saved::POUCH_COUNTS.id(),
        like,
        name,
        &format!("{name}.Count"),
    )
}

/// Give Struct `of` a member `name` like its member `like`: the member's
/// value a copy of `like`'s entry, named `value`, kept in the save the same
/// way. The Struct of ammo caps holds one saved Int per pouch slot, and a
/// slot without one keeps no cap.
pub fn copy_member(root: &mut Byml, of: u32, like: &str, name: &str, value: &str) -> Result<()> {
    let was = add_member(root, of, like, name, Some(value))?;
    let mut taken = taken(root)?;
    copy_entry(root, was, value, &mut taken)
}

/// Give Struct `of` a member `name` that reads and writes the entry its
/// member `like` does.
pub fn share_member(root: &mut Byml, of: u32, like: &str, name: &str) -> Result<()> {
    add_member(root, of, like, name, None).map(drop)
}

/// Give Struct `of` a member `name` like its member `like`, pointing at
/// `value` or else at `like`'s entry. Returns that entry.
fn add_member(
    root: &mut Byml,
    of: u32,
    like: &str,
    name: &str,
    value: Option<&str>,
) -> Result<u32> {
    let mut member =
        member(root, of, like)?.with_context(|| format!("{like} isn't in Struct {of:#010x}"))?;
    let was = int_of(&member, "Value")? as u32;
    set(&mut member, "Hash", murmur3(name))?;
    if let Some(value) = value {
        set(&mut member, "Value", murmur3(value))?;
    }
    members_mut(root, of)?.push(Byml::Map(member));
    Ok(was)
}

/// Point every member of Struct `of` at entry `at`, so each reads and
/// writes that one. Returns how many members it holds.
pub fn point_members(root: &mut Byml, of: u32, at: u32) -> Result<usize> {
    let members = members_mut(root, of)?;
    for member in members.iter_mut() {
        set(member.as_mut_map()?, "Value", at)?;
    }
    Ok(members.len())
}

/// Have the save keep the Int at `path`, a member's name at each Struct from
/// `of` down, however the game cleared it. Returns whether there is one.
pub fn keep_int(root: &mut Byml, of: u32, path: &[&str]) -> Result<bool> {
    let mut at = of;
    for name in path {
        let Some(member) = member(root, at, name)? else {
            return Ok(false);
        };
        at = int_of(&member, "Value")? as u32;
    }
    let entry = entry_mut(root, "Int", at, &format_args!("{at:#010x}"))?;
    set(entry, field::RESET_TYPE_VALUE.get(), KEPT as u32)?;
    Ok(true)
}

/// Struct `of`'s member `name`, if it has one.
fn member(root: &mut Byml, of: u32, name: &str) -> Result<Option<BymlMap>> {
    let hash = murmur3(name);
    let found = members_mut(root, of)?.iter().find(|m| has_hash(m, hash));
    Ok(found.map(|m| m.as_map().cloned()).transpose()?)
}

/// Struct `of`'s members.
fn members_mut(root: &mut Byml, of: u32) -> Result<&mut Vec<Byml>> {
    members(entry_mut(root, "Struct", of, &format_args!("{of:#010x}"))?)
}

/// Copy entry `was` as `name`. A Struct's copy points at copies of its
/// members' entries, each named `name.` and its member's hash, so no two
/// items share a count. Only a saved entry takes room in the save.
fn copy_entry(root: &mut Byml, was: u32, name: &str, taken: &mut HashSet<u64>) -> Result<()> {
    let (kind, mut entry) = (tables(root)?.iter())
        .filter(|(kind, _)| kind.as_str() != KEYED)
        .find_map(|(kind, list)| {
            let found = list.as_array().ok()?.iter().find(|e| has_hash(e, was))?;
            Some((kind.to_string(), found.as_map().ok()?.clone()))
        })
        .with_context(|| format!("no entry {was:#010x}"))?;
    set(&mut entry, "Hash", new_hash(taken, name)?)?;
    let mut inner = Vec::new();
    if kind == "Struct" {
        for m in members(&mut entry)? {
            let m = m.as_mut_map()?;
            let key = int_of(m, "Hash")? as u32;
            let child = format!("{name}.{key:08x}");
            inner.push((int_of(m, "Value")? as u32, child.clone()));
            set(m, "Value", murmur3(child))?;
        }
    }
    let file = save_file(&entry)?;
    table(root, &kind)?.push(Byml::Map(entry));
    if file >= 0 {
        grow_saves(root, file, 1, text_size(&kind)?)?;
    }
    for (was, child) in inner {
        copy_entry(root, was, &child, taken)?;
    }
    Ok(())
}

/// `n` as the same BYML integer kind as `template`.
fn like(template: &Byml, n: i64) -> Result<Byml> {
    Ok(match template {
        Byml::I32(_) => Byml::I32(i32::try_from(n)?),
        Byml::U32(_) => Byml::U32(u32::try_from(n)?),
        Byml::I64(_) => Byml::I64(n),
        Byml::U64(_) => Byml::U64(u64::try_from(n)?),
        other => bail!("{other:?} isn't an integer"),
    })
}

/// Whether entry `e`'s hash is `hash`.
fn has_hash(e: &Byml, hash: u32) -> bool {
    hash_of(e) == Some(hash.into())
}

/// Every hash an entry of any table has, but the keys'. [`GameData`] holds
/// them all in one map by hash, so one taken in a table is taken in all.
fn taken(root: &mut Byml) -> Result<HashSet<u64>> {
    Ok((tables(root)?.iter())
        .filter(|(kind, _)| kind.as_str() != KEYED)
        .filter_map(|(_, list)| list.as_array().ok())
        .flatten()
        .filter_map(hash_of)
        .collect())
}

/// `name`'s hash, added to `taken`, refused if it's there already.
fn new_hash(taken: &mut HashSet<u64>, name: &str) -> Result<u32> {
    let hash = murmur3(name);
    let new = taken.insert(hash.into());
    ensure!(
        new,
        "{} already has an entry with {name}'s hash, {hash:#010x}",
        field::GAME_DATA
    );
    Ok(hash)
}

/// The save file entry `e` is kept in, -1 for none.
fn save_file(e: &BymlMap) -> Result<i64> {
    int_of(e, field::SAVE_FILE_INDEX)
}

/// Each table of `Data`, by its kind.
fn tables(root: &mut Byml) -> Result<&mut BymlMap> {
    let data = root.as_mut_map()?.get_mut("Data").context("no Data")?;
    Ok(data.as_mut_map()?)
}

/// `Data`'s table `kind`.
fn table<'a>(root: &'a mut Byml, kind: &str) -> Result<&'a mut Vec<Byml>> {
    Ok(tables(root)?
        .get_mut(kind)
        .with_context(|| format!("no {kind} table"))?
        .as_mut_array()?)
}

/// `n` (a hash, a reset type) as the same integer type as `template`, its
/// bits kept where that's an I32.
fn typed(template: Option<&Byml>, n: u32) -> Result<Byml> {
    match template {
        Some(Byml::I32(_)) => Ok(Byml::I32(n as i32)),
        Some(template) => like(template, n.into()),
        None => bail!("an integer field is missing"),
    }
}

/// Set `entry`'s integer field `key` to `n`, keeping its type.
fn set(entry: &mut BymlMap, key: &str, n: u32) -> Result<()> {
    let value = typed(entry.get(key), n)?;
    entry.insert(key.into(), value);
    Ok(())
}

/// Set what `entry` holds in a new game.
fn set_default(entry: &mut BymlMap, value: Byml) {
    entry.insert(field::DEFAULT_VALUE.to_string().into(), value);
}

#[cfg(test)]
mod tests {
    use oot_api::Check;

    use super::*;
    use crate::gamedata::got_key;
    use crate::known::field;
    use ounce_formats::BymlDoc;

    /// The dump's GameData document, to edit.
    pub(super) fn dump() -> Option<BymlDoc> {
        Some(document(&crate::game::dev_dump()?).unwrap())
    }

    #[test]
    fn a_twin_gets_a_key_like_its_holders_in_order() {
        let Some(mut doc) = dump() else { return };
        let size = |root: &Byml| {
            let meta = root.as_map().unwrap()[&**field::META_DATA]
                .as_map()
                .unwrap();
            int(&meta[&**field::ALL_DATA_SAVE_SIZE]).unwrap()
        };
        let was = size(&doc.root);
        // A rock's key resets with its area. A made-up placement has none.
        let (rock, fake) = (Check::KFRockCircleChildRock4.hash(), 3);
        let twins = [(rock, 1 << 62), (fake, 5)];
        assert_eq!(add_keys(&mut doc.root, &twins).unwrap(), 1);
        assert_eq!(size(&doc.root), was + SAVE_PAIR);
        let keys = table(&mut doc.root, KEYED).unwrap();
        let hashes: Vec<u64> = keys
            .iter()
            .map(|e| e.as_map().unwrap()["Hash"].as_int::<u64>().unwrap())
            .collect();
        assert!(hashes.is_sorted());
        let entry = |h: u64| keys[hashes.iter().position(|&x| x == h).unwrap()].clone();
        let (mut held, copy) = (entry(rock).as_map().unwrap().clone(), entry(1 << 62));
        held.insert("Hash".into(), Byml::U64(1 << 62));
        assert_eq!(Byml::Map(held), copy);
        assert!(!hashes.contains(&5));
        assert!(add_keys(&mut doc.root, &twins).is_err());
    }

    #[test]
    fn breakables_and_their_twins_respawn_on_load() {
        let Some(mut doc) = dump() else { return };
        let resets = |root: &mut Byml| -> Vec<(u64, i64)> {
            (table(root, KEYED).unwrap().iter())
                .map(|e| {
                    let e = e.as_map().unwrap();
                    let reset = int(&e[&**field::RESET_TYPE_VALUE]).unwrap();
                    (e["Hash"].as_int::<u64>().unwrap(), reset)
                })
                .collect()
        };
        // A rock's key, and its twin's copy of it.
        let (rock, twin) = (Check::KFRockCircleChildRock4.hash(), 1 << 62);
        add_keys(&mut doc.root, &[(rock, twin)]).unwrap();
        let was = resets(&mut doc.root);
        let breakables = was.iter().filter(|(_, r)| *r == BREAKABLE).count();
        assert!(breakables > 2000);
        assert_eq!(respawn_on_load(&mut doc.root).unwrap(), breakables);
        let now = resets(&mut doc.root);
        for ((hash, before), (_, after)) in was.iter().zip(&now) {
            let want = if *before == BREAKABLE {
                BREAKABLE | ON_LOAD
            } else {
                *before
            };
            assert_eq!(*after, want, "{hash}");
        }
        let of = |h: u64| now.iter().find(|(x, _)| *x == h).unwrap().1;
        assert_eq!((of(rock), of(twin)), (89, 89));
    }

    #[test]
    fn a_copied_member_has_a_saved_entry_of_its_own_like_its_likes() {
        let Some(mut doc) = dump() else { return };
        let caps = crate::saved::POUCH_CAPS.id();
        let before = GameData::parse(&doc.to_binary()).unwrap();
        let size = |root: &Byml| {
            int(&root.as_map().unwrap()[field::META_DATA.get()]
                .as_map()
                .unwrap()[field::ALL_DATA_SAVE_SIZE.get()])
            .unwrap()
        };
        let was = size(&doc.root);
        copy_member(&mut doc.root, caps, "DekuNut", "FakeAmmo", "FakeAmmo.Cap").unwrap();
        assert_eq!(size(&doc.root), was + SAVE_PAIR);
        let after = GameData::parse(&doc.to_binary()).unwrap();
        let members: HashMap<u32, u32> = after.members(caps).unwrap().into_iter().collect();
        let nut = members[&murmur3(b"DekuNut")];
        assert_eq!(members[&murmur3(b"FakeAmmo")], murmur3(b"FakeAmmo.Cap"));
        let info = |gd: &GameData, hash: u32| gd.entry(hash).unwrap().as_map().unwrap().clone();
        let (ours, theirs) = (info(&after, murmur3(b"FakeAmmo.Cap")), info(&after, nut));
        for key in [field::SAVE_FILE_INDEX.get(), field::RESET_TYPE_VALUE.get()] {
            assert_eq!(ours[key], theirs[key]);
        }
        assert_eq!(after.kind(murmur3(b"FakeAmmo.Cap")), before.kind(nut));
    }

    #[test]
    fn a_copied_struct_member_points_at_saved_entries_of_its_own() {
        let Some(mut doc) = dump() else { return };
        let (counts, like) = (
            crate::saved::POUCH_COUNTS.id(),
            crate::known::item::BOMB_BAG_SMALL.get(),
        );
        let size = |root: &Byml| {
            int(&root.as_map().unwrap()[field::META_DATA.get()]
                .as_map()
                .unwrap()[field::ALL_DATA_SAVE_SIZE.get()])
            .unwrap()
        };
        let was = size(&doc.root);
        copy_member(&mut doc.root, counts, like, "FakeBag", "FakeBag.Count").unwrap();
        // The Struct isn't saved, the Int it names is.
        assert_eq!(size(&doc.root), was + SAVE_PAIR);
        let gd = GameData::parse(&doc.to_binary()).unwrap();
        let of = |name: &[u8]| {
            let members: HashMap<u32, u32> = gd.members(counts).unwrap().into_iter().collect();
            let inner = members[&murmur3(name)];
            assert_eq!(gd.kind(inner), Some("Struct"));
            gd.members(inner).unwrap()
        };
        let (ours, theirs) = (of(b"FakeBag"), of(like.as_bytes()));
        assert_eq!(ours.len(), theirs.len());
        for ((key, mine), (their_key, its)) in ours.into_iter().zip(theirs) {
            assert_eq!(key, their_key);
            assert_ne!(mine, its);
            assert_eq!(gd.kind(mine), gd.kind(its));
            let info = |hash| gd.entry(hash).unwrap().as_map().unwrap().clone();
            assert_eq!(
                info(mine)[field::SAVE_FILE_INDEX.get()],
                info(its)[field::SAVE_FILE_INDEX.get()]
            );
        }
    }

    #[test]
    fn a_joined_item_is_in_every_struct_its_like_is_with_bools_of_its_own() {
        let Some(mut doc) = dump() else { return };
        let like = crate::known::item::DUNGEON_SMALL_KEY;
        let name = ItemName::of("Item_A");
        join_structs(&mut doc.root, like, std::slice::from_ref(&name)).unwrap();
        let members = |root: &mut Byml, item: &str| {
            let hash = murmur3(item);
            let structs = table(root, "Struct").unwrap();
            let mut found = Vec::new();
            for s in structs.iter() {
                let s = s.as_map().unwrap();
                for m in s[field::DEFAULT_VALUE.get()].as_array().unwrap() {
                    if has_hash(m, hash) {
                        found.push(int(&m.as_map().unwrap()["Value"]).unwrap() as u32);
                    }
                }
            }
            found
        };
        let theirs = members(&mut doc.root, like);
        let ours = members(&mut doc.root, &name);
        assert_eq!(theirs.len(), ours.len());
        assert!(ours.contains(&got_key(name)));
        let bools = table(&mut doc.root, "Bool").unwrap();
        assert!(ours.iter().all(|v| bools.iter().any(|b| has_hash(b, *v))));
    }

    #[test]
    fn an_added_int_is_kept_in_the_save_at_0_under_its_own_hash() {
        let Some(mut doc) = dump() else { return };
        let name = "Rando_FakeCount".to_owned();
        add_ints(&mut doc.root, std::slice::from_ref(&name)).unwrap();
        let back = BymlDoc::parse(&doc.to_binary()).unwrap();
        let ints = back.root.as_map().unwrap()["Data"].as_map().unwrap()["Int"]
            .as_array()
            .unwrap();
        let entry = ints.last().unwrap().as_map().unwrap();
        assert_eq!(int(&entry["Hash"]).unwrap(), i64::from(murmur3(&name)));
        assert_eq!(int(&entry[&**field::DEFAULT_VALUE]).unwrap(), 0);
        assert_eq!(int(&entry[&**field::RESET_TYPE_VALUE]).unwrap(), KEPT);
        assert!(add_ints(&mut doc.root, &[name]).is_err());
    }

    /// Every table's entries share one map by hash, so a name one table has
    /// is taken in them all, but for the keys'.
    #[test]
    fn a_name_another_table_has_is_taken() {
        let Some(mut doc) = dump() else { return };
        let name = "FakeTwice".to_owned();
        add_ints(&mut doc.root, std::slice::from_ref(&name)).unwrap();
        let again = add_bools(&mut doc.root, std::slice::from_ref(&name));
        assert!(again.is_err(), "an Int's name, added as a Bool");
        let caps = crate::saved::POUCH_CAPS.id();
        let copied = copy_member(&mut doc.root, caps, "DekuNut", "FakeAmmo", &name);
        assert!(copied.is_err(), "an Int's name, taken by a copy");
    }

    #[test]
    fn added_bools_default_to_false_under_their_own_hash() {
        let Some(mut doc) = dump() else { return };
        let count = |root: &Byml| {
            root.as_map().unwrap()["Data"].as_map().unwrap()["Bool"]
                .as_array()
                .unwrap()
                .len()
        };
        let before = count(&doc.root);
        let names = ["Rando_Test_00".to_owned(), "Rando_Test_01".to_owned()];
        add_bools(&mut doc.root, &names).unwrap();
        assert_eq!(count(&doc.root), before + 2);
        let bools = doc.root.as_map().unwrap()["Data"].as_map().unwrap()["Bool"]
            .as_array()
            .unwrap();
        for (name, entry) in names.iter().zip(&bools[before..]) {
            let entry = entry.as_map().unwrap();
            let hash = int(&entry["Hash"]).unwrap();
            assert_eq!(hash, i64::from(murmur3(name)));
            assert_eq!(entry[&**field::DEFAULT_VALUE], Byml::Bool(false));
        }
        assert!(add_bools(&mut doc.root, &names[..1]).is_err());
        let back = BymlDoc::parse(&doc.to_binary()).unwrap();
        assert_eq!(count(&back.root), before + 2);
    }

    /// The save's layout sizes, from `MetaData`: progress.sav's table end
    /// and size, then the same for the file of every value.
    fn layout(root: &Byml) -> [i64; 4] {
        let meta = root.as_map().unwrap()[&**field::META_DATA]
            .as_map()
            .unwrap();
        let first = |key: &Name| int(&meta[&**key].as_array().unwrap()[0]).unwrap();
        let one = |key: &Name| int(&meta[&**key]).unwrap();
        [
            first(field::SAVE_DATA_OFFSET_POS),
            first(field::SAVE_DATA_SIZE),
            one(field::ALL_DATA_SAVE_OFFSET),
            one(field::ALL_DATA_SAVE_SIZE),
        ]
    }

    #[test]
    fn added_entries_grow_the_save_table_so_it_ends_before_the_values() {
        let Some(mut doc) = dump() else { return };
        let before = layout(&doc.root);
        let bools = ["FakeBool_00".to_owned(), "FakeBool_01".to_owned()];
        add_bools(&mut doc.root, &bools).unwrap();
        add_ints(&mut doc.root, &["FakeInt_00".to_owned()]).unwrap();
        let back = BymlDoc::parse(&doc.to_binary()).unwrap();
        assert_eq!(layout(&back.root), before.map(|n| n + 3 * SAVE_PAIR));
    }

    /// A saved entry wider than the table's pair, of a kind whose size in
    /// a save we don't know, would leave the save's layout short.
    #[test]
    fn a_saved_entry_of_unknown_size_is_not_copied() {
        let Some(mut doc) = dump() else { return };
        let saved = |e: &&Byml| save_file(e.as_map().unwrap()).unwrap() >= 0;
        let array = table(&mut doc.root, "IntArray").unwrap();
        let was = hash_of(array.iter().find(saved).unwrap()).unwrap() as u32;
        let copied = copy_entry(&mut doc.root, was, "FakeArray", &mut HashSet::new());
        let said = copied.unwrap_err().to_string();
        assert!(said.contains("IntArray"), "{said}");
    }

    #[test]
    fn a_string_grows_the_table_by_its_pair_and_the_save_by_its_text_too() {
        let Some(mut doc) = dump() else { return };
        let [table, size, all_table, all_size] = layout(&doc.root);
        add_string64s(&mut doc.root, &["FakeString_00".to_owned()]).unwrap();
        let back = BymlDoc::parse(&doc.to_binary()).unwrap();
        let (pair, whole) = (SAVE_PAIR, SAVE_PAIR + STRING64_TEXT);
        let grown = [
            table + pair,
            size + whole,
            all_table + pair,
            all_size + whole,
        ];
        assert_eq!(layout(&back.root), grown);
        let gd = GameData::parse(&back.to_binary()).unwrap();
        assert_eq!(gd.kind(murmur3(b"FakeString_00")), Some(STRING64));
    }
}
