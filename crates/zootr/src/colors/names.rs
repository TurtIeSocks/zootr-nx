//! The names a painted texture's copy goes by ([`crate::textures`]), with
//! the models that name it.

use super::files::Copy;
pub(crate) use crate::textures::{marked, marked_kind, name, unvaried};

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
