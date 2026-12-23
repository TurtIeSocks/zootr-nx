//! The page's text boxes, each a copy of Key Items' caption, which the
//! hook fills. On the left, the area rows (znx menu step 2b), top down:
//! the cursor's mark, the area's name and its count (found, a slash,
//! total). On the right, the detail panel's lines (step 3): a word and
//! its value, and on the first line the keys' numbers.

use anyhow::Result;
use ounce_formats::layout::{NewText, Place, Tree, add_text};
use zootr_hook::ui::znx::{Cell, LINES, Label, ROWS, Side};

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

/// Where a panel pane sits on its line, as [`column`].
fn side(side: Side) -> (f32, f32, Place) {
    match side {
        Side::Word => (150.0, 600.0, Place::Left),
        Side::Value => (1115.0, 1270.0, Place::Left),
        Side::Held => (560.0, 150.0, Place::Right),
        // Each a slash and one digit.
        Side::Found => (685.0, 100.0, Place::Left),
        Side::Total => (745.0, 100.0, Place::Left),
    }
}

/// Every row's cells and every panel line's panes, added to our layout.
pub(super) fn add(tree: &mut Tree) -> Result<()> {
    for row in 0..ROWS {
        for cell in Cell::ALL {
            text(tree, cell.pane(row), row, column(cell))?;
        }
    }
    for line in 0..LINES {
        // The keys' numbers: the keys are always the first line.
        let sides = match line {
            0 => &Side::ALL[..],
            _ => &Side::ALL[..2],
        };
        for &s in sides {
            text(tree, s.pane(line), line, side(s))?;
        }
    }
    Ok(())
}

/// A text box `name` on line `line`, placed `(x, width, place)`.
fn text(
    tree: &mut Tree,
    name: Label,
    line: usize,
    (x, width, place): (f32, f32, Place),
) -> Result<()> {
    // `@`: the hook fills it.
    let key = format!("@{}", name.text());
    add_text(
        tree,
        &NewText {
            source: pane::T_CAPTION_00.get(),
            name: name.text(),
            at: [x, TOP - PITCH * line as f32],
            size: [width, HEIGHT],
            place,
            key: &key,
        },
    )
}
