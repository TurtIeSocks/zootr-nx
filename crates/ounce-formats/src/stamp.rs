//! The version stamp in some romfs names.

/// `name` split around its version stamp, `.Product.` and digits: what
/// comes before it, the digits and what comes after. `None` for a name
/// without one.
fn split_stamp(name: &str) -> Option<(&str, &str, &str)> {
    const STAMP: &str = ".Product.";
    let at = name.find(STAMP)?;
    let rest = &name[at + STAMP.len()..];
    let digits = rest.find(|c: char| !c.is_ascii_digit())?;
    (digits > 0).then(|| (&name[..at], &rest[..digits], &rest[digits..]))
}

/// The version stamp in `name`, the digits after `.Product.`: `111` in
/// `ResourceSizeTable.Product.111.rsizetable.zs`. `None` without one.
pub fn stamp(name: &str) -> Option<&str> {
    split_stamp(name).map(|(_, digits, _)| digits)
}

/// Whether `name` is `want` but for its version stamp, which may be any.
fn same_but_stamp(name: &str, want: &str) -> bool {
    let around = |n| split_stamp(n).map(|(head, _, tail)| (head, tail));
    around(name).is_some_and(|parts| around(want) == Some(parts))
}

/// Of `names`, the one that is `want` but for its version stamp, the
/// highest version if there are more (100 above 90).
pub fn stamped_among<'a>(names: impl IntoIterator<Item = &'a str>, want: &str) -> Option<&'a str> {
    let version = |n: &str| -> u32 { stamp(n).and_then(|s| s.parse().ok()).unwrap_or_default() };
    (names.into_iter())
        .filter(|n| same_but_stamp(n, want))
        .max_by_key(|n| version(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_matches_under_any_stamp_but_only_its_own_name() {
        assert!(same_but_stamp("a.Product.1.b", "a.Product.22.b"));
        assert!(!same_but_stamp("a.Product.1.b", "a.Product.1.c"));
        assert!(!same_but_stamp("a.Product..b", "a.Product..b"));
    }
}
