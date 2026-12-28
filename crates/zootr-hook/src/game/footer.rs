//! Our own words over the pause menu's button guides: the Randomizer tab's,
//! and on a slot Link can pick from, what A and B do there
//! ([`crate::ui::picker`]).

use super::start::{A, B, BACK};
use super::znx::{bytes, line, put_text};
use crate::Offsets;
use crate::layout::At;
use crate::layout::menu::Overlay;
use crate::ui::picker::{CANCEL, CHOOSE, Prompt, UNEQUIP};
use crate::ui::znx::{GUIDE_PANE, Label};

/// The pause overlay's states on the Equipment and Items pages, and what
/// the game's guide for A says on each: Equip, and Select.
const EQUIPMENT: (u32, u32) = (4, 10);
const ITEMS: (u32, u32) = (5, 9);

/// Writes the line `label` of the message file `file` over guide `slot`'s
/// text, at the path the file's [`GUIDE_PANE`] line has. The path's first
/// two digits are the guide's number.
///
/// # Safety
/// `overlay` is the pause overlay, `file` nul-terminated.
pub(super) unsafe fn word(
    main: usize,
    o: &Offsets,
    overlay: At<Overlay>,
    file: *const u8,
    slot: u32,
    label: &str,
) {
    unsafe {
        let mut pane = [0u8; 48];
        let path = bytes(line(main, o, file, GUIDE_PANE));
        let mut digits = None;
        for (i, &c) in path.iter().enumerate().take(pane.len() - 1) {
            pane[i] = c;
            if digits.is_none() && c.is_ascii_digit() {
                digits = Some(i);
            }
        }
        if let Some(digit) = digits.and_then(|d| pane.get_mut(d + 1)) {
            *digit = b'0' + slot as u8;
            let text = Label::word(label.as_bytes());
            let root = overlay.get(Overlay::ROOT);
            put_text(main, o, root, file, pane.as_ptr(), text.bytes());
        }
    }
}

/// Makes the footer say `says` on the Items or Equipment page: the game's
/// own guides, then our words over the ones that change.
///
/// # Safety
/// The offsets are this build's, and one of the two pages is up.
pub(super) unsafe fn pick(main: usize, o: &Offsets, says: Prompt) {
    unsafe {
        // SAFETY: only the UI thread runs this.
        let overlay = super::shared(main).znx.get().overlay;
        if overlay == 0 {
            return;
        }
        let overlay = At::<Overlay>::new(overlay);
        let state = overlay.get(Overlay::STATE);
        let Some((_, select)) = [EQUIPMENT, ITEMS].into_iter().find(|p| p.0 == state) else {
            return;
        };
        let set = o.guide_set.of(main);
        set(overlay, 1, A, select);
        set(overlay, 2, B, BACK);
        let (slot, label) = match says {
            Prompt::Plain => return,
            Prompt::Choose => (1, CHOOSE.0),
            Prompt::Pick | Prompt::TakeOff => (2, CANCEL.0),
        };
        // The header's message file, where the seed's lines are.
        let file = (main + o.tab_file as usize) as *const u8;
        word(main, o, overlay, file, slot, label);
        if says == Prompt::TakeOff {
            word(main, o, overlay, file, 1, UNEQUIP.0);
        }
    }
}
