//! Actor packs cloned from a template with files added over it, each
//! added file sized in the RESTBL like the template's.

use anyhow::Result;
use ounce_formats::BymlDoc;
use ounce_romfs::{ActorPack, ModBuilder, pack_file};

use super::bytes;

/// A file a copy adds to its pack: its path, what it holds and the
/// template's file it's sized like.
pub struct CopyFile {
    pub path: String,
    pub doc: BymlDoc,
    pub like: String,
}

/// `name`'s pack: `template`'s with `files` added, each sized in the RESTBL
/// like the template's file it names.
pub fn write_clone(
    builder: &mut ModBuilder,
    template: &ActorPack,
    name: &str,
    files: impl IntoIterator<Item = CopyFile>,
) -> Result<()> {
    Added::clone_of(template, name, files)?.write(builder)
}

/// A file the mod adds, built before the builder has it: its bytes, the
/// shipped file it's sized like, and the files inside it that take RESTBL
/// entries of their own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Added {
    pub rel: String,
    pub like: String,
    /// Each file inside: its path, the file it's sized like and both sizes.
    pub entries: Vec<(String, String, usize, usize)>,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

impl Added {
    /// File `rel`, `bytes`, sized like `like`.
    pub fn file(rel: String, like: &str, bytes: Vec<u8>) -> Self {
        Self {
            rel,
            like: like.to_owned(),
            entries: Vec::new(),
            bytes,
        }
    }

    /// `template` as actor `name` with `files` over it, as [`write_clone`]
    /// writes it.
    pub fn clone_of(
        template: &ActorPack,
        name: &str,
        files: impl IntoIterator<Item = CopyFile>,
    ) -> Result<Self> {
        let (bytes, entries) = cloned(template, files)?;
        Ok(Self {
            rel: pack_file(name),
            like: pack_file(&template.name),
            entries,
            bytes,
        })
    }

    pub fn write(&self, builder: &mut ModBuilder) -> Result<()> {
        for (path, like, like_size, size) in &self.entries {
            // A marked copy's drops list two tables for each item dealt to
            // it, each costing the game more than its bytes.
            builder.add_scaled_entry(path, like, *like_size, *size)?;
        }
        builder.add(&self.rel, &self.bytes, &self.like)
    }
}

/// `template` as actor `name` with `files` over it, built in memory, as
/// [`write_clone`] writes it.
pub fn clone_pack(
    template: &ActorPack,
    name: &str,
    files: impl IntoIterator<Item = CopyFile>,
) -> Result<ActorPack> {
    ActorPack::from_bytes(name, cloned(template, files)?.0)
}

/// What a clone is: `template`'s pack with `files` added over it, and
/// each added file's path, the file it's sized like and both sizes.
type Cloned = (Vec<u8>, Vec<(String, String, usize, usize)>);

fn cloned(template: &ActorPack, files: impl IntoIterator<Item = CopyFile>) -> Result<Cloned> {
    let mut writer = template.writer();
    let mut added = Vec::new();
    for CopyFile { path, doc, like } in files {
        let data = doc.to_binary();
        added.push((
            path.clone(),
            like.clone(),
            bytes(template, &like)?.len(),
            data.len(),
        ));
        writer.add_file(path, data);
    }
    Ok((writer.to_binary(), added))
}
