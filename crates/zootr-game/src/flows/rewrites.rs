//! The files a seed rewrites, over the game's own.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use anyhow::{Context, Result, bail};
use ounce_formats::Flowchart;
use ounce_romfs::Romfs;

use super::{parse, rel, undeclared};

/// Rewritten flowcharts and logic graphs by romfs path, so edits from different
/// settings land in one file, and the game they're over. It's a table of those
/// paths and their bytes too.
#[derive(Clone)]
pub struct Rewrites<'a> {
    /// `None` only for one made with [`Rewrites::of`].
    romfs: Option<&'a Romfs>,
    files: BTreeMap<String, Vec<u8>>,
}

impl<'a> Rewrites<'a> {
    /// None yet, over `romfs`.
    pub fn new(romfs: &'a Romfs) -> Self {
        Self {
            romfs: Some(romfs),
            files: BTreeMap::new(),
        }
    }

    /// A test's own `files`, with no game under them: reading any other is an
    /// error.
    #[cfg(any(test, feature = "fixture"))]
    pub fn of(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        Self {
            romfs: None,
            files: files.into_iter().collect(),
        }
    }

    /// The game they're over.
    pub fn romfs(&self) -> &'a Romfs {
        self.romfs.expect("a game under these rewrites")
    }

    /// The file `rel` as rewritten, or else the game's own.
    fn read(&self, rel: &str) -> Result<Vec<u8>> {
        match (self.files.get(rel), self.romfs) {
            (Some(data), _) => Ok(data.clone()),
            (None, Some(romfs)) => romfs.read(rel),
            (None, None) => bail!("{rel} isn't rewritten, and there's no game under it"),
        }
    }

    /// The flow `name` as rewritten, or else the game's own.
    pub fn flow(&self, name: &str) -> Result<Flowchart> {
        parse(name, &self.read(&rel(name))?)
    }

    /// Runs `f` on [`flow`](Self::flow) `name` and keeps the result.
    pub fn edit(&mut self, name: &str, f: impl FnOnce(&mut Flowchart) -> Result<()>) -> Result<()> {
        let mut flow = self.flow(name)?;
        let before = undeclared(&flow);
        f(&mut flow).with_context(|| format!("editing {name}"))?;
        let added: Vec<_> = undeclared(&flow).difference(&before).cloned().collect();
        if !added.is_empty() {
            bail!(
                "{name} names actors it doesn't declare: {}",
                added.join(", ")
            );
        }
        self.files.insert(rel(name), flow.to_bytes());
        Ok(())
    }
}

impl Deref for Rewrites<'_> {
    type Target = BTreeMap<String, Vec<u8>>;

    fn deref(&self) -> &Self::Target {
        &self.files
    }
}

impl DerefMut for Rewrites<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.files
    }
}

#[cfg(test)]
mod tests {
    use ounce_formats::EventKind;

    use super::*;

    const HILL: &str = "FakeHill";

    fn hill() -> Rewrites<'static> {
        Rewrites::of([(rel(HILL), Flowchart::empty(HILL).to_bytes())])
    }

    #[test]
    fn an_edit_starts_from_the_one_before() {
        let mut rewrites = hill();
        for _ in 0..2 {
            rewrites
                .edit(HILL, |flow| {
                    flow.push(EventKind::Join { next: None });
                    Ok(())
                })
                .unwrap();
        }
        assert_eq!(rewrites.flow(HILL).unwrap().events.len(), 2);
    }

    #[test]
    fn a_refused_edit_leaves_the_flow_as_it_was() {
        let mut rewrites = hill();
        let before = rewrites.clone();
        assert!(rewrites.edit(HILL, |_| bail!("no")).is_err());
        assert_eq!(*rewrites, *before);
    }

    #[test]
    fn a_file_they_dont_hold_is_an_error_with_no_game_under_them() {
        assert!(hill().flow("FakeLake").is_err());
    }
}
