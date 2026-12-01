//! The names a painted texture's copy goes by: the same length as the
//! game's, one letter marked, so a rename in a model keeps its size.

use anyhow::{Context, Result, ensure};

use super::files::Copy;

/// Each name a copied texture goes by, its own first, with the models
/// that name it.
pub(crate) fn copies<'a>(
    path: &'a str,
    copy: &'a Copy,
) -> impl Iterator<Item = (&'a str, &'static [&'static str])> {
    [(name(path), copy.models)]
        .into_iter()
        .chain(copy.aliases.iter().copied())
}

/// `name` and its variant's number (`.01` of `_Alb.01`), apart: the
/// number with its dot, or empty for a name without one.
pub(crate) fn unvaried(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (base, &name[base.len()..])
        }
        _ => (name, ""),
    }
}

/// The texture at `path`, as its name.
pub(crate) fn name(path: &str) -> &str {
    let name = path.strip_prefix("Tex/").unwrap_or(path);
    name.strip_suffix(".bntx.zs").unwrap_or(name)
}

/// `name` with the letter before its `_Alb` (or a gradient's `_Gn0`, a
/// metal map's `_Mtl`) made `mark`: a copy's name, as long as the
/// texture's, as a rename needs.
pub(crate) fn marked(name: &str, mark: u8) -> Result<String> {
    let (base, variant) = unvaried(name);
    let kind = base.rsplit_once('_').map(|(_, k)| k);
    ensure!(
        matches!(kind, Some("Alb" | "Gn0" | "Mtl")),
        "{name} isn't an albedo, a gradient or a metal map"
    );
    Ok(marked_kind(base, mark)? + variant)
}

/// `name` with the letter before its last `_` (its kind: `_Rgh`, `_AO`)
/// made `mark`, as long as the texture's name, as a rename needs. Refuses
/// a mark that only changes that letter's case: a case-blind file system
/// (the Mac's) reads the copy as the game's own file.
pub(crate) fn marked_kind(name: &str, mark: u8) -> Result<String> {
    let under = name.rfind('_').context("no kind")?;
    let at = under.checked_sub(1).context("too short")?;
    ensure!(
        name.is_char_boundary(at),
        "{name}: not a letter before its kind"
    );
    ensure!(
        !name.as_bytes()[at].eq_ignore_ascii_case(&mark),
        "{name}: marking it {} changes only a letter's case",
        mark as char
    );
    Ok(format!("{}{}{}", &name[..at], mark as char, &name[under..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_that_only_changes_case_is_refused() {
        assert_eq!(marked_kind("Fake_Goron_AO", b'X').unwrap(), "Fake_GoroX_AO");
        // A case-blind file system reads Fake_GoroN_AO as the game's own file.
        assert!(marked_kind("Fake_Goron_AO", b'N').is_err());
    }

    #[test]
    fn a_copy_is_named_as_long_as_its_texture() {
        assert_eq!(marked("Fake_Tile_A_Alb", b'K').unwrap(), "Fake_Tile_K_Alb");
        assert_eq!(marked("Fake_Hair_A_Gn0", b'L').unwrap(), "Fake_Hair_L_Gn0");
        assert_eq!(marked("Fake_Tile_A_Mtl", b'S').unwrap(), "Fake_Tile_S_Mtl");
        assert!(marked("Fake_Tile_A_Nrm", b'K').is_err());
        // A variant keeps its number.
        assert_eq!(
            marked("Fake_Tile_A_Alb.01", b'K').unwrap(),
            "Fake_Tile_K_Alb.01"
        );
        assert_eq!(name("Tex/Fake_Tile_A_Alb.bntx.zs"), "Fake_Tile_A_Alb");
    }
}
