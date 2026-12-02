//! The page's area rows (znx menu step 2b): text boxes added to our
//! layout, each a copy of Key Items' caption, which the hook fills. Left
//! of Link, top down: the cursor's mark, the area's name and its count
//! (found, a slash, total).

use anyhow::Result;
use ounce_formats::layout::{NewText, Place, Tree, add_text};
use zootr_hook::ui::znx::{Cell, ROWS};

use crate::known::pane;

/// The first row's middle, and the step down to the next, in the
/// layout's units (a 3840 by 2160 screen, its middle 0, y up).
const TOP: f32 = 600.0;
const PITCH: f32 = 82.0;
const HEIGHT: f32 = 80.0;

/// Where a cell sits in its row: its box's middle and width, and where
/// its text sits in the box.
fn column(cell: Cell) -> (f32, f32, Place) {
    match cell {
        Cell::Mark => (-1700.0, 60.0, Place::Centre),
        Cell::Name => (-1150.0, 1000.0, Place::Left),
        Cell::Found => (-560.0, 150.0, Place::Right),
        Cell::Slash => (-465.0, 40.0, Place::Centre),
        Cell::Total => (-370.0, 150.0, Place::Left),
    }
}

/// Every row's cells, added to our layout.
pub(super) fn add(tree: &mut Tree) -> Result<()> {
    for row in 0..ROWS {
        for cell in Cell::ALL {
            let name = cell.pane(row);
            let (x, width, place) = column(cell);
            // `@`: the hook fills it.
            let key = format!("@{}", name.text());
            add_text(
                tree,
                &NewText {
                    source: pane::T_CAPTION_00.get(),
                    name: name.text(),
                    at: [x, TOP - PITCH * row as f32],
                    size: [width, HEIGHT],
                    place,
                    key: &key,
                },
            )?;
        }
    }
    Ok(())
}
