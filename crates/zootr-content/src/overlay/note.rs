//! What a mod lost, as the app tells the player.

use serde::{Deserialize, Deserializer, Serialize};

/// A note for the player on what a mod lost: one line, and the pieces it
/// counts, each a file (`rel`), a file in an archive (`rel/inner`) or a
/// text line (`rel/inner:label`). Colors' notes name no pieces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ModNote {
    pub line: String,
    pub pieces: Vec<String>,
    /// The mod it's about, named as the app names it, so the app can put
    /// it under that mod. Left out for Colors' notes and seeds from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it counts. Left out for `Other`.
    #[serde(default, skip_serializing_if = "NoteKind::is_other")]
    pub kind: NoteKind,
}

/// What a [`ModNote`] counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// Files a mod above won.
    File,
    /// Text lines a mod above or the seed wrote.
    Line,
    /// New text lines the file couldn't take.
    Refused,
    /// A folder that's gone.
    Missing,
    /// Anything else: Colors' notes, and notes from before kinds.
    #[default]
    Other,
}

impl NoteKind {
    fn is_other(&self) -> bool {
        *self == Self::Other
    }
}

impl From<String> for ModNote {
    fn from(line: String) -> Self {
        Self {
            line,
            pieces: vec![],
            name: None,
            kind: NoteKind::Other,
        }
    }
}

/// Reads a note, or the bare line a seed from before the pieces kept.
impl<'de> Deserialize<'de> for ModNote {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Read {
            Line(String),
            Note {
                line: String,
                #[serde(default)]
                pieces: Vec<String>,
                #[serde(default)]
                name: Option<String>,
                #[serde(default)]
                kind: NoteKind,
            },
        }
        Ok(match Read::deserialize(d)? {
            Read::Line(line) => line.into(),
            Read::Note {
                line,
                pieces,
                name,
                kind,
            } => Self {
                line,
                pieces,
                name,
                kind,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_reads_the_bare_line_an_older_seed_kept() {
        let old: ModNote = serde_json::from_str(r#""Fake: 1 file left to top""#).unwrap();
        assert_eq!(old, ModNote::from("Fake: 1 file left to top".to_owned()));
        let note = ModNote {
            line: "Fake: 1 file left to top".into(),
            pieces: vec!["Fake/File.bin".into()],
            name: Some("Fake".into()),
            kind: NoteKind::File,
        };
        let json = serde_json::to_string(&note).unwrap();
        assert_eq!(serde_json::from_str::<ModNote>(&json).unwrap(), note);
    }

    #[test]
    fn a_note_from_before_kinds_reads_as_other() {
        let old: ModNote =
            serde_json::from_str(r#"{"line":"Fake: 1 file left to top","pieces":["a"]}"#).unwrap();
        assert_eq!((old.name, old.kind), (None, NoteKind::Other));
    }
}
