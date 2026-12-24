//! What a look leaves for the player's mods: a file one of them has stays.

/// The files the seed's mods hold, and what `look` left for them.
pub(crate) struct Mods<'a> {
    look: &'static str,
    files: &'a [String],
    pub notes: Vec<String>,
}

impl<'a> Mods<'a> {
    pub fn new(look: &'static str, files: &'a [String]) -> Self {
        Self {
            look,
            files,
            notes: Vec::new(),
        }
    }

    /// Whether a mod has `path`: then it stays, and a note says so once for
    /// `what`, the file or the folder it's one of.
    pub fn have(&mut self, path: &str, what: &str) -> bool {
        let has = self.files.iter().any(|f| f == path);
        let note = format!("{}: {what} skipped, a mod has its own", self.look);
        if has && !self.notes.contains(&note) {
            self.notes.push(note);
        }
        has
    }
}
