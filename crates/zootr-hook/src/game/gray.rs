//! Who stays while their soul is missing stands gray until it's found.

use super::dev::{get_bool_exp, single};
use super::name;
use crate::layout::At;
use crate::layout::actor::{Actor, Components, Look, Looks, Shape, Text};
use crate::saved::Saved;
use crate::{Table, gray};

/// The frame a look plays from, and the one that keeps it from playing.
const ON: f32 = 0.0;
const OFF: f32 = -1.0;

/// More looks than any model has.
const MOST: usize = 32;

/// Have `actor`'s model set its colors again if it has a gray that shows
/// when it shouldn't, or doesn't when it should. Nobody else has one, so
/// for them this only reads the names of their looks.
///
/// # Safety
/// `actor` is null or a live actor, on its own update.
pub unsafe fn update(main: usize, table: &Table, actor: At<Actor>) {
    unsafe { recolor(main, table, actor) };
}

unsafe fn recolor(main: usize, table: &Table, actor: At<Actor>) -> Option<()> {
    let o = table.offsets;
    unsafe {
        let shape = actor.to(Actor::COMPONENTS)?.to(Components::SHAPE)?;
        if shape.get(Shape::VTABLE) != main + o.shape_vtable as usize {
            return None;
        }
        let looks = shape.to(Shape::LOOKS)?;
        if looks.get(Looks::VTABLE) != main + o.looks_vtable as usize {
            return None;
        }
        let count = (looks.get(Looks::COUNT) as usize).min(MOST);
        let first = looks.to(Looks::FIRST)?;
        let (look, when) = (0..count).map(|n| first.nth(n)).find_map(|look| {
            let color = name(look.to(Look::NAME)?.chars())?;
            Some((look, gray::reason(color)?))
        })?;
        let missing = get_bool_exp(main, o, single(main, o.gamedata)?, Saved::at(when))?;
        let frame = if missing { ON } else { OFF };
        if look.get(Look::FRAME) == frame {
            return None;
        }
        let drawn = shape.to(Shape::DRAWN)?;
        look.set(Look::FRAME, frame);
        o.set_colors.of(main)(shape, drawn);
    }
    Some(())
}
