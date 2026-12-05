//! The real names nearest one that isn't, for a refusal to offer.

/// How many names a refusal offers at most.
pub const MOST: usize = 3;

/// Up to [`MOST`] of `known` nearest `name` by edits, ignoring case, the
/// nearest first. Only those a third of `name`'s length away or less, at
/// least two.
pub fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    near(name, known).into_iter().take(MOST).collect()
}

/// Every name of `known` close enough for [`nearest`], the nearest first.
pub fn near<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let name = name.to_lowercase();
    let most = (name.chars().count() / 3).max(2);
    let mut near: Vec<(usize, &str)> = (known.into_iter())
        .filter(|k| k.chars().count().abs_diff(name.chars().count()) <= most)
        .map(|k| (edits(&name, &k.to_lowercase()), k))
        .filter(|(n, _)| *n <= most)
        .collect();
    near.sort();
    near.dedup_by_key(|(_, k)| *k);
    near.into_iter().map(|(_, k)| k).collect()
}

/// `. Nearest: a, b` for the names of `known` nearest `name`, or nothing
/// when none is near.
pub fn offer<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    match nearest(name, known).as_slice() {
        [] => String::new(),
        near => format!(". Nearest: {}", near.join(", ")),
    }
}

/// How many characters to add, drop or change to turn `a` into `b`.
pub fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_names_come_first_and_far_ones_not_at_all() {
        let known = ["hookshot", "longshot", "slingshot", "boomerang", "Hookshot"];
        assert_eq!(nearest("hookshoot", known), ["Hookshot", "hookshot"]);
        assert_eq!(nearest("lngshot", known), ["longshot", "slingshot"]);
        assert!(nearest("megaton-hammer", known).is_empty());
        assert_eq!(offer("boomrang", known), ". Nearest: boomerang");
        assert_eq!(offer("hammer", known), "");
    }

    #[test]
    fn near_keeps_every_name_close_enough_past_the_three_offered() {
        let known = ["sword-a", "sword-b", "sword-c", "sword-d", "shield"];
        assert_eq!(
            near("sword", known),
            ["sword-a", "sword-b", "sword-c", "sword-d"]
        );
        assert_eq!(nearest("sword", known).len(), MOST);
    }

    #[test]
    fn edits_count_each_added_dropped_or_changed_character() {
        assert_eq!(edits("kitten", "sitting"), 3);
        assert_eq!(edits("", "abc"), 3);
        assert_eq!(edits("same", "same"), 0);
    }
}
