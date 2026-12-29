//! Checks drafted into the zones Link fetches them from (fetched checks
//! spec), beside a map's link drafts.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use zootr_derive::map::ground::Fetch;
use zootr_game::checks::ItemCheck;
use zootr_logic::logic::added::kind_need;
use zootr_logic::rules::rooms::draw::{self, DRAFTED, DraftCheck, may_fetch};
use zootr_logic::rules::rooms::{Ends, Part, Room};
use zootr_logic::rules::{ALWAYS, Book};

use super::undo::saved;
use crate::{Res, blocking, check_hash};

/// A check drafted into a zone Link brings it to himself from, with the
/// Boomerang or a hookshot.
#[derive(Clone, Deserialize, Serialize, Type)]
pub(crate) struct DevFetchDraft {
    leaf: String,
    /// The room and the part he stands in.
    room: u32,
    part: String,
    hash: String,
    name: String,
    needs: String,
    /// How far his hand is from it, in words: its note.
    why: String,
    /// What its kind needs where it lies.
    own: String,
    far: f32,
    /// Where he stands and where it lies, x and z, and how high each is.
    ends: Ends,
    heights: [f32; 2],
    /// Its rule was changed by hand, so it's listed whatever covers it.
    pub(super) kept: bool,
}

impl DevFetchDraft {
    /// `f` from `part` of `room`: none where it's fetched from there already
    /// or no drawn place holds it.
    pub(super) fn of(
        book: &Book,
        every: &[ItemCheck],
        f: &Fetch,
        (room, part): (&Room, &Part),
    ) -> Option<Self> {
        if room.file.check(f.hash, Some(part.key)).is_some() || !may_fetch(book, f.hash) {
            return None;
        }
        let check = every.iter().find(|c| c.hash == f.hash)?;
        Some(Self {
            leaf: room.leaf.clone(),
            room: room.file.room,
            part: part.key.to_string(),
            hash: f.hash.to_string(),
            name: f.name.clone(),
            needs: f.needs().to_owned(),
            why: format!("{DRAFTED}{:.1} m from his hand", f.far),
            own: kind_need(book, check).map_or_else(|| ALWAYS.to_owned(), |(word, _)| word),
            far: f.far,
            ends: [f.stand, f.at].map(|[x, _, z]| [x, z]),
            heights: [f.stand[1], f.at[1]],
            kept: false,
        })
    }

    /// The room it's in and its rule, to change.
    pub(super) fn rule(&mut self) -> (&str, &mut String) {
        (&self.leaf, &mut self.needs)
    }
}

/// `drafts` as the logic takes them.
pub(super) fn checks(drafts: &[DevFetchDraft]) -> anyhow::Result<Vec<DraftCheck<'_>>> {
    (drafts.iter())
        .map(|d| {
            Ok(DraftCheck {
                leaf: &d.leaf,
                part: d.part.parse()?,
                hash: check_hash(&d.hash)?,
                needs: d.needs.trim(),
                why: &d.why,
                kind: &d.own,
                far: d.far,
            })
        })
        .collect()
}

/// Removes check `hash` from where it's fetched from, part `part` of the room
/// at `leaf`. It stays where it lies.
#[tauri::command]
#[specta::specta]
pub(crate) async fn dev_drop_fetched(
    app: AppHandle,
    leaf: String,
    hash: String,
    part: String,
) -> Res<()> {
    blocking(move || {
        let (hash, part) = (check_hash(&hash)?, part.parse()?);
        saved(&app, "fetched check's deletion", |dir| {
            draw::drop_fetched(dir, &leaf, hash, part)
        })
        .map(drop)
    })
    .await
}
