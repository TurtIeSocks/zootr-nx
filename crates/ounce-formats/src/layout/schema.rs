//! Where each layout type keeps its pointers, which the game's
//! relocation walk follows and [`super::Tree`] reads and writes.

use anyhow::{Result, bail};

use Field::{A, D, K, P, PD};

/// The root's dictionaries that are read by name, by their offset in it.
pub(super) const PANES: usize = 0x20;
pub(super) const MATERIALS: usize = 0x40;
pub(super) const PICTURES: usize = 0x60;
pub(super) const TEXTS: usize = 0x80;
pub(super) const PARTS: usize = 0xc0;
pub(super) const CAPTURES: usize = 0xe0;
pub(super) const LISTS: usize = 0x100;
pub(super) const PASSES: usize = 0x130;
pub(super) const ANIMS: usize = 0x140;

/// Their records' sizes.
pub(super) const PANE_SIZE: usize = 0x44;
pub(super) const MATERIAL_SIZE: usize = 0x40;
pub(super) const PICTURE_SIZE: usize = 0x18;
pub(super) const TEXT_SIZE: usize = 0xa8;
pub(super) const PART_SIZE: usize = 0x48;

/// A pointer field of a type: its kind, its offset in the object and,
/// for those that reach objects, their type.
#[derive(Clone, Copy)]
pub(super) enum Field {
    /// A pointer to one object (`"leaf"`: opaque bytes, or a pool string).
    P(usize, &'static str),
    /// `{u64 ptr, u32 count, u32 stride 8}`: an array of pointers.
    A(usize, &'static str),
    /// `{names, values, hashes, u32 count, u32 stride 8}`: name to object.
    D(usize, &'static str),
    /// A pointer to a 6-byte animation key in the pool.
    K(usize),
    /// A dictionary whose values sit inline, `stride` bytes each.
    PD(usize),
}

/// Each type's fixed size (`None`: known only from where the next
/// object starts), alignment and pointer fields. From the game's
/// relocation walk, as read by the layout tools of the remake's modding
/// community.
pub(super) fn schema(t: &str) -> Result<(Option<usize>, usize, &'static [Field])> {
    Ok(match t {
        "Root" => (
            Some(0x228),
            8,
            &[
                P(0x18, "leaf"),
                D(PANES, "Pane"),
                D(MATERIALS, "Material"),
                D(PICTURES, "Picture"),
                D(TEXTS, "Text"),
                D(0xa0, "Align"),
                D(PARTS, "Part"),
                D(CAPTURES, "Capture"),
                D(LISTS, "List"),
                A(0x120, "UserEntry"),
                A(PASSES, "Pass"),
                D(ANIMS, "Anim"),
                D(0x160, "Ext160"),
                D(0x180, "CapTex"),
                P(0x1a0, "CapTex"),
                D(0x1a8, "CapTex"),
                P(0x1c8, "leaf"),
                P(0x1d8, "leaf"),
                A(0x1e8, "leaf"),
                P(0x1f8, "X1f8"),
                P(0x208, "leaf"),
                P(0x218, "leaf"),
            ],
        ),
        "Pane" => (Some(PANE_SIZE), 4, &[]),
        "Material" => (Some(MATERIAL_SIZE), 8, &[A(0, "TexMap"), P(0x38, "MatExt")]),
        "TexMap" => (Some(0x30), 8, &[A(0, "leaf")]),
        "MatExt" => (
            Some(0x30),
            8,
            &[
                P(0, "leaf"),
                P(8, "leaf"),
                P(0x10, "leaf"),
                P(0x18, "MatExtTex"),
            ],
        ),
        "MatExtTex" => (None, 8, &[P(0, "leaf")]),
        "Picture" => (Some(PICTURE_SIZE), 8, &[P(0, "PicData"), P(8, "Window")]),
        "PicData" => (
            Some(0x30),
            8,
            &[
                P(8, "Corner4"),
                P(0x10, "leaf"),
                P(0x18, "leaf"),
                P(0x20, "PicX"),
                P(0x28, "leaf"),
            ],
        ),
        "Corner4" => (
            Some(0x20),
            8,
            &[P(0, "leaf"), P(8, "leaf"), P(0x10, "leaf"), P(0x18, "leaf")],
        ),
        "PicX" => (
            None,
            8,
            &[
                P(8, "leaf"),
                P(0x10, "leaf"),
                P(0x18, "leaf"),
                P(0x20, "leaf"),
            ],
        ),
        "Window" => (Some(0x10), 8, &[A(0, "leaf")]),
        "Text" => (
            Some(TEXT_SIZE),
            8,
            &[
                P(0, "leaf"),
                P(0x10, "leaf"),
                P(0x18, "leaf"),
                P(0xa0, "leaf"),
            ],
        ),
        "Align" => (Some(8), 8, &[]),
        "Part" => (Some(PART_SIZE), 8, &PART),
        "ListPart" => (Some(0x40), 8, &PART),
        "PartProp" | "PartX" | "X1f8" | "UserX" => (None, 8, &[A(0, "leaf")]),
        "PartAnim" => (None, 8, &[P(0, "leaf")]),
        "Capture" => (Some(0x10), 8, &[]),
        "List" => (
            None,
            8,
            &[
                P(0, "leaf"),
                P(8, "ListPart"),
                P(0x10, "ListPart"),
                P(0x18, "ListPart"),
                P(0x20, "ListPart"),
            ],
        ),
        "UserEntry" => (None, 8, &[P(0, "UserX"), P(8, "leaf")]),
        "Pass" => (
            Some(0x88),
            8,
            &[
                A(0, "PassTex"),
                A(0x10, "leaf"),
                A(0x20, "PassY"),
                A(0x30, "leaf"),
                A(0x40, "leaf"),
                A(0x50, "PassZ"),
                P(0x68, "leaf"),
                P(0x78, "leaf"),
            ],
        ),
        "PassTex" => (Some(0x10), 8, &[P(8, "leaf")]),
        "PassY" => (None, 8, &[A(8, "leaf")]),
        "PassZ" => (Some(0x30), 8, &[P(0, "leaf"), PD(0x10)]),
        "Anim" => (
            Some(0x30),
            8,
            &[
                P(0, "AnimData"),
                P(8, "AnimX"),
                P(0x10, "AnimX"),
                A(0x18, "AnimEv"),
            ],
        ),
        "AnimX" => (None, 8, &[P(0, "leaf"), P(0x10, "leaf")]),
        "AnimEv" => (None, 8, &[P(0, "leaf"), P(8, "leaf")]),
        "AnimData" => (
            Some(0x60),
            8,
            &[
                P(0, "leaf"),
                A(8, "Target"),
                A(0x18, "Curve"),
                P(0x28, "leaf"),
                P(0x38, "leaf"),
                P(0x48, "leaf"),
            ],
        ),
        "Target" => (Some(0x20), 8, &[K(0), A(0x10, "leaf")]),
        "Curve" => (Some(0x18), 8, &[P(0, "CurveKeys"), P(8, "CurveKeys")]),
        "CurveKeys" => (Some(0x18), 8, &[P(8, "leaf")]),
        "Ext160" => (
            None,
            8,
            &[
                A(0, "leaf"),
                A(0x10, "leaf"),
                P(0x38, "leaf"),
                P(0x48, "leaf"),
            ],
        ),
        "CapTex" => (None, 8, &[A(0, "CapTexEl")]),
        "CapTexEl" => (None, 8, &[P(0, "leaf"), P(0x10, "leaf")]),
        "leaf" => (None, 8, &[]),
        _ => bail!("no layout type {t}"),
    })
}

/// A part's pointer fields; a slide list's item template has the same.
const PART: [Field; 5] = [
    P(0, "leaf"),
    A(8, "leaf"),
    A(0x18, "PartProp"),
    A(0x28, "PartAnim"),
    P(0x38, "PartX"),
];
