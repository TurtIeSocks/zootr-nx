//! GameData's per-placement flags (Bool64bitKey): each placed actor's own
//! key, like a pot's "broken until its area resets". The manager keeps them
//! apart from the typed tables, as a count and then a pointer to entries
//! sorted by key. `docs/research/tracker-flags.md`.

/// Where the count sits in the manager, the entries' pointer 8 bytes on.
pub const KEYS: usize = 0xc58;
/// One entry: the u64 key, then its value at [`KEY_VALUE`].
pub const KEY_STRIDE: usize = 0x10;
pub const KEY_VALUE: usize = 0xc;

/// The index of `key`'s entry in `entries`, the sorted list laid end to
/// end.
pub fn find(entries: &[u8], key: u64) -> Option<usize> {
    let (entries, _) = entries.as_chunks::<KEY_STRIDE>();
    let key_of = |e: &[u8; KEY_STRIDE]| u64::from_le_bytes(e[..8].try_into().unwrap_or_default());
    entries.binary_search_by_key(&key, key_of).ok()
}

/// Where `key`'s value sits in `entries`, when it has an entry.
fn offset(entries: &[u8], key: u64) -> Option<usize> {
    Some(find(entries, key)? * KEY_STRIDE + KEY_VALUE)
}

/// `key`'s value: 0 for a placement still whole, more once it broke.
/// Inlined, so it lands in each caller's room.
#[inline(always)]
pub fn value(entries: &[u8], key: u64) -> Option<u8> {
    entries.get(offset(entries, key)?).copied()
}

/// `key`'s state: its value, a byte always 0, and one the game sets to 2
/// as it breaks a placement. Without that last one a break isn't saved.
fn state(entries: &[u8], key: u64) -> Option<[u8; 3]> {
    entries.get(offset(entries, key)?..)?.first_chunk().copied()
}

/// Sets `key`'s state. False, and nothing changed, when it has no entry.
fn set_state(entries: &mut [u8], key: u64, state: [u8; 3]) -> bool {
    // No indexing: a bounds panic would need relocating in the hook.
    (offset(entries, key).and_then(|at| entries.get_mut(at..)?.first_chunk_mut()))
        .map(|s| *s = state)
        .is_some()
}

/// Sets `to`'s state to `from`'s, so a twin breaks, saves and resets with
/// its holder. False, and nothing changed, when either has no entry.
pub fn follow(entries: &mut [u8], from: u64, to: u64) -> bool {
    state(entries, from).is_some_and(|s| set_state(entries, to, s))
}

/// Sets each of `placed`'s keys to the most broken of them, so they break,
/// save and reset together. A key with no entry is skipped. None broken,
/// nothing changes.
pub fn together(entries: &mut [u8], placed: impl Iterator<Item = u64> + Clone) {
    let states = placed.clone().filter_map(|p| state(entries, p));
    let Some(broken) = states.max().filter(|&[value, ..]| value != 0) else {
        return;
    };
    for p in placed {
        set_state(entries, p, broken);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: u64, value: u8) -> [u8; KEY_STRIDE] {
        let mut e = [0; KEY_STRIDE];
        e[..8].copy_from_slice(&key.to_le_bytes());
        e[KEY_VALUE] = value;
        e
    }

    #[test]
    fn finds_a_key_among_sorted_entries_and_only_one_that_is_there() {
        let table: Vec<u8> = [entry(3, 0), entry(70, 1), entry(u64::MAX, 0)].concat();
        assert_eq!(find(&table, 70), Some(1));
        assert_eq!(find(&table, u64::MAX), Some(2));
        assert_eq!(find(&table, 4), None);
        assert_eq!(find(&[], 3), None);
    }

    #[test]
    fn a_value_reads_only_a_key_that_is_there() {
        let table: Vec<u8> = [entry(3, 1), entry(70, 0)].concat();
        assert_eq!(value(&table, 3), Some(1));
        assert_eq!(value(&table, 70), Some(0));
        assert_eq!(value(&table, 4), None);
    }

    /// [`entry`], broken by the game itself, which saves it.
    fn broken(key: u64) -> [u8; KEY_STRIDE] {
        let mut e = entry(key, 1);
        e[KEY_VALUE + 2] = 2;
        e
    }

    #[test]
    fn a_twin_takes_its_holders_state_and_a_missing_key_changes_nothing() {
        let mut table: Vec<u8> = [broken(3), entry(70, 0), entry(90, 1)].concat();
        assert!(follow(&mut table, 3, 70));
        assert_eq!(table[KEY_STRIDE..2 * KEY_STRIDE], broken(70));
        let before = table.clone();
        assert!(!follow(&mut table, 4, 90));
        assert!(!follow(&mut table, 90, 5));
        assert_eq!(table, before);
    }

    #[test]
    fn copies_break_together_as_the_game_broke_one() {
        let mut table: Vec<u8> = [entry(3, 0), broken(70), entry(90, 1)].concat();
        together(&mut table, [3, 70, 90].into_iter());
        assert_eq!(table, [broken(3), broken(70), broken(90)].concat());
    }
}
