//! Unsaved GameData entries a seed adds: values the save never holds,
//! so they can't carry from one seed to another.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, BymlMap, murmur3};

use super::*;

/// Append an unsaved `UInt64` for each `(hash, value)`, a copy of the
/// table's first unsaved entry. A save never holds one, so it can't carry
/// one seed's values into another, and the save layout stays as it is.
/// Refuses a hash any table already has, or one given twice.
pub fn add_u64s(root: &mut Byml, values: &[(u32, u64)]) -> Result<()> {
    let values: Vec<_> = values.iter().map(|&(h, v)| (h, Byml::U64(v))).collect();
    add_unsaved(root, "UInt64", &values, |_| true)
}

/// [`add_u64s`] for the `Int` table, an Int named each of `names`, 0.
pub fn add_unsaved_ints(root: &mut Byml, names: &[&str]) -> Result<()> {
    let values: Vec<_> = (names.iter()).map(|n| (murmur3(n), Byml::I32(0))).collect();
    add_unsaved(root, "Int", &values, |_| true)
}

/// [`add_u64s`] for the `Bool` table, a Bool named each of `names`,
/// false, that the game clears on every map load: a copy of an unsaved
/// Bool of that reset type.
pub fn add_cleared_bools(root: &mut Byml, names: &[String]) -> Result<()> {
    let values: Vec<_> = (names.iter())
        .map(|n| (murmur3(n), Byml::Bool(false)))
        .collect();
    add_unsaved(root, "Bool", &values, |e| reset_type(e) == Some(ON_LOAD))
}

/// Take the Bool `flag` out of the save. It goes back to its default on
/// every load, of a save too, where [`clear_on_load`] leaves what the save
/// holds.
pub fn unsave(root: &mut Byml, flag: &FlagName) -> Result<()> {
    let entry = entry_mut(root, "Bool", murmur3(flag), flag)?;
    let file = save_file(entry)?;
    ensure!(file >= 0, "{flag} isn't saved");
    set(entry, field::RESET_TYPE_VALUE.get(), ON_LOAD as u32)?;
    set(entry, field::SAVE_FILE_INDEX.get(), u32::MAX)?;
    grow_saves(root, file, -1, 0)
}

/// [`add_u64s`] for the `String64` table, each `(hash, text)`.
pub fn add_unsaved_string64s(root: &mut Byml, texts: &[(u32, &str)]) -> Result<()> {
    let texts: Vec<_> = texts
        .iter()
        .map(|&(h, t)| (h, Byml::String(t.into())))
        .collect();
    add_unsaved(root, STRING64, &texts, |_| true)
}

/// [`add_u64s`] for table `kind`, each value already typed, copying the
/// first unsaved entry `like` takes.
fn add_unsaved(
    root: &mut Byml,
    kind: &str,
    values: &[(u32, Byml)],
    like: impl Fn(&BymlMap) -> bool,
) -> Result<()> {
    let mut hashes = taken(root)?;
    if let Some((hash, _)) = values.iter().find(|(h, _)| !hashes.insert((*h).into())) {
        bail!("{} already has an entry {hash:#010x}", field::GAME_DATA);
    }
    let entries = table(root, kind)?;
    let unsaved = |e: &&BymlMap| save_file(e).ok() == Some(-1) && like(e);
    let template = (entries.iter().filter_map(|e| e.as_map().ok()).find(unsaved))
        .with_context(|| format!("the {kind} table has no unsaved entry to copy"))?
        .clone();
    for (hash, value) in values {
        let mut entry = template.clone();
        set(&mut entry, "Hash", *hash)?;
        set_default(&mut entry, value.clone());
        entries.push(Byml::Map(entry));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::dump;
    use super::*;
    use crate::known::flag;

    #[test]
    fn unsaved_u64s_keep_their_values_and_the_save_layout() {
        let Some(mut doc) = dump() else { return };
        let meta = |root: &Byml| root.as_map().unwrap()[&**field::META_DATA].clone();
        let was = meta(&doc.root);
        let values = [(0xfa4e_0001, u64::MAX), (0xfa4e_0002, 7)];
        add_u64s(&mut doc.root, &values).unwrap();
        assert_eq!(meta(&doc.root), was);
        let entries = table(&mut doc.root, "UInt64").unwrap();
        for (hash, value) in values {
            let e = entries
                .iter()
                .find(|e| has_hash(e, hash))
                .unwrap()
                .as_map()
                .unwrap();
            assert_eq!(e[&**field::DEFAULT_VALUE], Byml::U64(value));
            assert_eq!(int(&e[&**field::SAVE_FILE_INDEX]).unwrap(), -1);
        }
        assert!(
            add_u64s(&mut doc.root, &values[..1]).is_err(),
            "added twice"
        );
        let twice = [(0xfa4e_0004, 1), (0xfa4e_0004, 2)];
        assert!(add_u64s(&mut doc.root, &twice).is_err(), "twice at once");
    }

    #[test]
    fn unsaved_string64s_keep_their_texts() {
        let Some(mut doc) = dump() else { return };
        add_unsaved_string64s(&mut doc.root, &[(0xfa4e_0003, "FakeVale_Child")]).unwrap();
        let entries = table(&mut doc.root, STRING64).unwrap();
        let e = entries.iter().find(|e| has_hash(e, 0xfa4e_0003)).unwrap();
        let e = e.as_map().unwrap();
        assert_eq!(
            e[&**field::DEFAULT_VALUE],
            Byml::String("FakeVale_Child".into())
        );
        assert_eq!(int(&e[&**field::SAVE_FILE_INDEX]).unwrap(), -1);
    }

    #[test]
    fn a_bool_out_of_the_save_gives_its_room_back() {
        let Some(mut doc) = dump() else { return };
        let was = doc.root.clone();
        add_bools(&mut doc.root, &["Rando_FakeKept".into()]).unwrap();
        // As many saved Bools as before, so the save is laid out as before.
        unsave(&mut doc.root, flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN).unwrap();
        let meta = |root: &Byml| root.as_map().unwrap()[&**field::META_DATA].clone();
        assert_eq!(meta(&doc.root), meta(&was));
        assert!(
            unsave(&mut doc.root, flag::INSIDE_THE_DEKU_TREE_BOSS_AREA_SHUT_IN).is_err(),
            "twice"
        );
    }

    #[test]
    fn cleared_bools_are_unsaved_false_and_clear_on_every_load() {
        let Some(mut doc) = dump() else { return };
        let meta = |root: &Byml| root.as_map().unwrap()[&**field::META_DATA].clone();
        let was = meta(&doc.root);
        let name = "Rando_FakeHeld".to_string();
        add_cleared_bools(&mut doc.root, std::slice::from_ref(&name)).unwrap();
        assert_eq!(meta(&doc.root), was, "the save layout stays");
        let entries = table(&mut doc.root, "Bool").unwrap();
        let hash = murmur3(name);
        let e = entries.iter().find(|e| has_hash(e, hash)).unwrap();
        let e = e.as_map().unwrap();
        assert_eq!(e[&**field::DEFAULT_VALUE], Byml::Bool(false));
        assert_eq!(int(&e[&**field::SAVE_FILE_INDEX]).unwrap(), -1);
        assert_eq!(int(&e[&**field::RESET_TYPE_VALUE]).unwrap(), ON_LOAD);
    }
}
