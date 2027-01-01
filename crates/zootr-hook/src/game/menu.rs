//! The slots Link cycles on the pause menu's Items and Equipment pages.
//! The controller reads go through `npad_states`, which runs each slot's
//! cycle and keeps its presses from the game. Each page's build and
//! leaving say when it's up, and after each UI update `ui_update` makes
//! each slot's cell show what the store says, on the menu's own thread.
//! See `docs/research/in-game-ui.md`.

use super::{chests, dev, feather, gamedata, hooked, name, shared, songbook, table};
use crate::Table;
use crate::build::Func;
use crate::layout::actor::Text;
use crate::layout::data::{GameData, STRING64, String64};
use crate::layout::menu::{
    Animation, AnimationControl, Button, Cell, CellLayout, Material, MenuPage, PadState, Pane,
    Panes,
};
use crate::layout::{At, Field, Pointers};
use crate::slots::Slot;
use crate::ui::picker::Prompt;
use crate::ui::{Buttons, MAX_SLOTS, Page, PageUp, Seen};
use core::sync::atomic::Ordering::Relaxed;

/// Where a page keeps what the hook reads.
struct Places {
    cells: Field<MenuPage, At<Pointers<Cell>>>,
    count: Field<MenuPage, u32>,
    button: Field<Cell, At<Button>>,
    name: Field<Cell, At<Text>>,
    state: Field<Cell, At<Animation>>,
    /// The cell layout's pane that draws the cursor's border.
    cursor_line: usize,
}

impl Page {
    fn places(self) -> Places {
        match self {
            Page::Items => Places {
                cells: MenuPage::ITEMS,
                count: MenuPage::ITEM_COUNT,
                button: Cell::ITEM_BUTTON,
                name: Cell::ITEM_NAME,
                state: Cell::ITEM_STATE,
                cursor_line: 13,
            },
            Page::Equipment => Places {
                cells: MenuPage::EQUIPMENT,
                count: MenuPage::EQUIPMENT_COUNT,
                button: Cell::EQUIPMENT_BUTTON,
                name: Cell::EQUIPMENT_NAME,
                state: Cell::EQUIPMENT_STATE,
                cursor_line: 15,
            },
        }
    }
}

/// A button's states while the cursor is on it: focusing (as a refresh
/// leaves it for a few frames) and focused. Unfocusing is the cursor
/// leaving, and 0 is away.
const CURSOR_ON: [u8; 2] = [1, 3];
/// The state frames both pages give a held item its age can use, and one
/// worn or on a button. The Items build leaves the slot on its own pick's
/// frame, grey when that's another age's item.
const USABLE: f32 = 1.0;
const ON_BUTTON: f32 = 2.0;
/// The border while Link cycles the slot, and as the game draws it.
const CYCLING: [f32; 4] = [0.2, 0.6, 1.0, 1.0];
const PLAIN: [f32; 4] = [1.0; 4];
/// An arrow's shadow, and an arrow or its shadow while Link isn't cycling,
/// as the seed's layout has them.
const SHADOW: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const CLEAR: [f32; 4] = [0.0; 4];

/// Called after each of the controller device's `GetNpadStates` calls,
/// with the states it wrote and their count, which it hands back. The
/// newest state comes first.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn npad_states(states: *mut u8, n: i32) -> i32 {
    let Some((main, table)) = table() else {
        return n;
    };
    if n <= 0 {
        return n;
    }
    let slots = table.slots.map(|s| s.map(|s| s.actors));
    let ms = songbook::ms(&table);
    let clock = dev::now();
    let state = |i: i32| At::<PadState>::new(states as usize).nth(i as usize);
    // SAFETY: the call wrote `n` states.
    let now = Buttons(unsafe { state(0).get(PadState::BUTTONS) } as u32);
    crate::overlay::read(&shared(main).stick, now.any(Buttons::STICK_PRESS));
    let (pads, cycling) = shared(main)
        .ui
        .with(|s| (s.read(now, &slots, ms, clock), s.cycling()));
    // The Randomizer tab's page or the app's dev panel takes its keys, as
    // the rows read them. The app's take spends its lease.
    let word = shared(main).takes.load(Relaxed);
    if word & crate::overlay::BY_APP != 0 {
        let _ = (shared(main).takes).fetch_update(Relaxed, Relaxed, crate::overlay::spend_lease);
    }
    let takes = Buttons(word & !crate::overlay::APP_BITS);
    if takes.0 != 0 {
        // SAFETY: as above.
        let (x, y) = unsafe {
            (
                state(0).get(PadState::STICK_X),
                state(0).get(PadState::STICK_Y),
            )
        };
        let held = now | crate::ui::input::leans(x, y);
        shared(main).held.store(held.0, Relaxed);
    }
    let hide = pads.hide | takes;
    for i in 0..n {
        // SAFETY: as above.
        unsafe {
            let buttons = state(i).get(PadState::BUTTONS);
            let shown = buttons & !u64::from(hide.0) | u64::from(pads.press.0);
            state(i).set(PadState::BUTTONS, shown);
            // The menu moves on the stick's position, not only its
            // direction bits, and left and right belong to the cycle.
            // Up and down still reach the menu, to leave the slot.
            if cycling || takes.any(Buttons::STICK_LEFT | Buttons::STICK_RIGHT) {
                state(i).set(PadState::STICK_X, 0);
            }
            if takes.any(Buttons::STICK_UP | Buttons::STICK_DOWN) {
                state(i).set(PadState::STICK_Y, 0);
            }
        }
    }
    n
}

/// The Items page is being built: it's up.
#[unsafe(no_mangle)]
extern "C" fn items_built(page: usize) {
    built(Page::Items, page);
}

/// The Items page is being left, for another page or as the menu closes.
#[unsafe(no_mangle)]
extern "C" fn items_left(page: usize) {
    left(Page::Items, page);
}

/// The Equipment page is being built: it's up.
#[unsafe(no_mangle)]
extern "C" fn equipment_built(page: usize) {
    built(Page::Equipment, page);
}

/// The Equipment page is being left.
#[unsafe(no_mangle)]
extern "C" fn equipment_left(page: usize) {
    left(Page::Equipment, page);
}

fn built(which: Page, page: usize) {
    hooked(|main, _| {
        shared(main).ui.with(|s| {
            let p = &mut s.pages[which as usize];
            *p = PageUp {
                page,
                up: true,
                builds: p.builds.wrapping_add(1),
            };
        })
    })
}

fn left(which: Page, page: usize) {
    hooked(|main, _| {
        shared(main).ui.with(|s| {
            let p = &mut s.pages[which as usize];
            p.up &= p.page != page;
        })
    })
}

/// The UI has updated for this frame.
#[unsafe(no_mangle)]
extern "C" fn ui_update() {
    hooked(|main, table| {
        if table.flags & crate::DEV != 0 {
            // SAFETY: the table's offsets are this build's.
            unsafe { super::swap::step(main, table.offsets) };
        }
        for i in 0..MAX_SLOTS {
            // SAFETY: the table's offsets are this build's.
            unsafe { show(main, table, i) };
        }
        let slots = table.slots.map(|s| s.map(|s| s.actors));
        if let Some(says) = shared(main).ui.with(|s| s.prompt(&slots)) {
            // SAFETY: the table's offsets are this build's.
            unsafe { super::footer::pick(main, &table.offsets, says) };
        }
        // SAFETY: the table's offsets are this build's.
        unsafe {
            super::znx::page(main, &table.offsets);
            super::znx::note_map(main, &table.offsets);
        }
    })
}

/// Frames a slot's cells redraw after its page's build, which draws them
/// its own way over that time.
const REDRAWS: u8 = 30;

/// Look at slot `i`'s page and make its cells show what the store says.
/// A split slot's rows each have a cell on one pane: the first's icon is
/// the one seen, the last takes the cursor and fills the item detail
/// panel, so both show the pick. A focused cell's button is refreshed as the cursor
/// would, so the panel follows. One not focused never is: focusing it
/// would put a second cursor on the page. The trade item Link has on ZR,
/// picked in the Quick Swap wheel or the page, is the pick.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn show(main: usize, table: &Table, i: usize) -> Option<()> {
    let slot = table.slots[i]?;
    let ui = &shared(main).ui;
    let (page, builds) = ui.with(|s| {
        let PageUp { page, up, builds } = s.pages[slot.page as usize];
        s.slots[i].seen.on_slot &= up;
        up.then_some((page, builds))
    })?;
    let o = table.offsets;
    let l = slot.page.places();
    let page = At::new(page);
    unsafe {
        let first = cell(page, &l, slot.cell)?;
        let last = cell(page, &l, slot.last)?;
        // The rows draw into one pane, the last set over the one before:
        // the first cell draws last, so its icon is the one on screen.
        let cells: &[At<Cell>] = if first == last {
            &[first]
        } else {
            &[last, first]
        };
        let (mut on_slot, mut takes_off) = (false, false);
        for &cell in cells {
            on_slot |= focused(cell.to(l.button)?);
            if slot.page == Page::Equipment {
                // A feather is ours, so the game has no prompt for one.
                let name = cell.to(l.name)?.0 as *const u8;
                takes_off |= feather::on_cap(&name).unwrap_or_else(|| {
                    frame(cell, Cell::EQUIPMENT_PROMPT).is_some_and(|f| f != 0.0)
                });
            }
        }
        let owns = chests::owned(main, o)?;
        let held = (0..slot.actors.ages.len())
            .filter(|&i| slot.actor(i).is_some_and(|(n, _)| owns(n)))
            .fold(0, |held, i| held | 1 << i);
        let gd = dev::single(main, o.gamedata)?;
        let child = dev::get_bool(main, o, gd, crate::saved::CHILDHOOD)?;
        let seen = Seen {
            on_slot,
            child,
            held,
            worn: takes_off,
        };
        // The wheel equips a trade item without the page: it's the pick, as
        // the mask Link wears is the pick on the Equipment page.
        let worn = match slot.page {
            Page::Items => {
                let kind = on_zr(main, o, child)?;
                (0..slot.actors.ages.len())
                    .find(|&i| slot.actor(i).is_some_and(|(_, k)| i32::from(k) == kind))
            }
            Page::Equipment => worn_mask(gd, &slot),
        };
        let (want, cycling, nudged, fresh, says) = ui.with(|s| {
            let state = &mut s.slots[i];
            state.seen = seen;
            if let Some(worn) = worn.filter(|_| !state.cycling()) {
                state.choose(worn, &slot.actors);
            }
            if state.drawn != builds {
                state.drawn = builds;
                state.redraws = REDRAWS;
            }
            let fresh = state.redraws > 0;
            state.redraws = state.redraws.saturating_sub(1);
            (
                state.showing(&slot.actors),
                state.cycling(),
                state.nudged(),
                fresh,
                state.prompt(&slot.actors),
            )
        });
        for &cell in cells {
            let border = if cycling { CYCLING } else { PLAIN };
            let panes = cell.to(Cell::LAYOUT)?.to(CellLayout::PANES)?;
            tint(pane(panes, l.cursor_line)?, border)?;
        }
        arrows(main, o, page, slot.arrows, cycling, nudged)?;
        let (actor, kind) = slot.actor(want?)?;
        // A page build draws each cell its own row's way, over the pane,
        // for a few frames: the cells redraw through those, and again off
        // the pick.
        let mut off = fresh;
        for &cell in cells {
            off |= name(cell.to(l.name)?.chars()) != Some(actor);
        }
        if off {
            for &cell in cells {
                draw(main, o, slot.page, cell, actor, kind, child);
            }
        }
        if slot.page == Page::Equipment && says == Some(Prompt::Choose) {
            // A opens the picker there, so it doesn't take anything off.
            for &cell in cells {
                seek(main, o, cell, Cell::EQUIPMENT_PROMPT, 0.0);
            }
        }
    }
    Some(())
}

/// The kind of the item on Link's ZR at the age `child` says, -1 for none.
///
/// # Safety
/// The offsets are this build's.
unsafe fn on_zr(main: usize, o: &crate::Offsets, child: bool) -> Option<i32> {
    unsafe { Some(o.equipped.of(main)(o.manager.of(main)?, child.into(), 1)) }
}

/// The slot's actor the mask Link wears is: the GameData String the page's
/// own worn test reads. The page draws the first mask he holds, which is
/// another one's whenever he wears a later mask in the table's order, so
/// without this the slot shows a mask he isn't wearing, and A takes that
/// one off. An empty name, or one the slot has no actor for, is none.
///
/// # Safety
/// `gd` is GameData.
unsafe fn worn_mask(gd: At<GameData>, slot: &Slot) -> Option<usize> {
    let text = unsafe { gamedata::entry(gd, STRING64, crate::saved::MASK) }?;
    let name = text.get(String64::NOW);
    slot.index(&name[..name.iter().position(|&b| b == 0)?])
}

/// Whether the cursor is on the cell whose button is `button`.
///
/// # Safety
/// `button` is a page cell's button.
#[inline(always)]
unsafe fn focused(button: At<Button>) -> bool {
    CURSOR_ON.contains(&unsafe { button.get(Button::STATE) })
}

/// Make one cell of a slot on `page` show `actor`, drawn as `kind`.
///
/// # Safety
/// `cell` is a page's cell, and the offsets are this build's.
unsafe fn draw(
    main: usize,
    o: &crate::Offsets,
    page: Page,
    cell: At<Cell>,
    actor: &[u8],
    kind: u8,
    child: bool,
) -> Option<()> {
    let l = page.places();
    unsafe {
        let on_button = match page {
            Page::Items => {
                o.cell_set.of(main)(cell, &actor.as_ptr(), i32::from(kind), 0, 1);
                on_zr(main, o, child)? == i32::from(kind)
            }
            Page::Equipment => {
                let size = cell.get(Cell::EQUIPMENT_NAME_ROOM) as usize;
                let to = cell.to(l.name)?.0 as *mut u8;
                let n = actor.len().min(size.checked_sub(1)?);
                let shown = core::slice::from_raw_parts(to, n + 1);
                if shown[..n] != actor[..n] || shown[n] != 0 {
                    core::ptr::copy_nonoverlapping(actor.as_ptr(), to, n);
                    *to.add(n) = 0;
                    // The picture is a texture loaded by name, so only on a change.
                    let picture = cell.to(Cell::EQUIPMENT_PICTURE)?;
                    o.icon.of(main)(picture, &to.cast_const(), 0, 0);
                }
                seek(main, o, cell, Cell::EQUIPMENT_ICON, f32::from(kind))?;
                feather::cell_worn(dev::single(main, o.pouch_menu)?, &to.cast_const())
            }
        };
        seek(
            main,
            o,
            cell,
            l.state,
            if on_button { ON_BUTTON } else { USABLE },
        )?;
        if page == Page::Equipment {
            // The Equipment page's own refresh applies the new frames so.
            o.redraw.of(main)(cell, 0);
        }
        let button = cell.to(l.button)?;
        if focused(button) {
            // Over the numbers, as a loop over the functions unrolls and grows.
            type Refresh = unsafe extern "C" fn(At<Button>, usize, usize, usize);
            for refresh in [o.unfocus.at(), o.focus.at()] {
                Func::<Refresh>::new(refresh).of(main)(button, 0, 0, 0);
            }
        }
    }
    Some(())
}

/// The frame the cell's animation at `anim` is on.
///
/// # Safety
/// `cell` is a page's cell.
unsafe fn frame(cell: At<Cell>, anim: Field<Cell, At<Animation>>) -> Option<f32> {
    unsafe {
        let control = cell.to(anim)?.to(Animation::CONTROL)?;
        Some(control.get(AnimationControl::FRAME))
    }
}

/// Seek the cell's animation at `anim` to `to`, unless it's there.
///
/// # Safety
/// `cell` is a page's cell, and the offsets are this build's.
unsafe fn seek(
    main: usize,
    o: &crate::Offsets,
    cell: At<Cell>,
    anim: Field<Cell, At<Animation>>,
    to: f32,
) -> Option<()> {
    unsafe {
        if frame(cell, anim)? != to {
            o.anim_frame.of(main)(cell.to(anim)?, to);
        }
    }
    Some(())
}

/// Shows or hides a slot's four arrow panes on `page`, which start
/// `from_end` before its last: each side's shadow, then its arrow, which
/// sits `nudged` that far right of it.
///
/// # Safety
/// `page` is a page of the menu, and the offsets are this build's.
unsafe fn arrows(
    main: usize,
    o: &crate::Offsets,
    page: At<MenuPage>,
    from_end: u8,
    shown: bool,
    nudged: [f32; 2],
) -> Option<()> {
    unsafe {
        let panes = page.to(MenuPage::LAYOUT)?.to(CellLayout::PANES)?;
        let first = usize::from(panes.get(Panes::COUNT)).checked_sub(from_end.into())?;
        for (side, by) in nudged.into_iter().enumerate() {
            let shadow = pane(panes, first + 2 * side)?;
            let arrow = pane(panes, first + 2 * side + 1)?;
            // The shadow keeps the arrow's place, so it's clear while the
            // arrow is out.
            tint(shadow, if shown && by == 0.0 { SHADOW } else { CLEAR })?;
            tint(arrow, if shown { PLAIN } else { CLEAR })?;
            let [x, y] = shadow.get(Pane::PLACE);
            o.pane_move.of(main)(arrow, x + by, y, 0.0);
        }
    }
    Some(())
}

/// Pane `i` of a layout's.
///
/// # Safety
/// `panes` is a page's or a cell's.
unsafe fn pane(panes: At<Panes>, i: usize) -> Option<At<Pane>> {
    unsafe {
        (i < usize::from(panes.get(Panes::COUNT))).then_some(())?;
        Some(panes.to(Panes::LIST)?.nth(i))
    }
}

/// Tint a pane, unless it's that color.
///
/// # Safety
/// `pane` is a layout's.
unsafe fn tint(pane: At<Pane>, color: [f32; 4]) -> Option<()> {
    unsafe {
        let now = pane.to(Pane::MATERIAL)?.within(Material::COLOR).ptr();
        if *now != color {
            *now = color;
        }
    }
    Some(())
}

/// Cell `i` of `page`, laid out as `l`.
///
/// # Safety
/// `page` is the page `l` is for.
unsafe fn cell(page: At<MenuPage>, l: &Places, i: u8) -> Option<At<Cell>> {
    let count = unsafe { page.get(l.count) };
    (u32::from(i) < count).then_some(())?;
    unsafe { page.to(l.cells)?.pick(usize::from(i)) }
}

/// Link just got `added`: if a slot holds it, it's his choice there.
pub(super) fn granted(main: usize, table: &Table, added: &[u8]) {
    for (n, slot) in table.slots.iter().enumerate() {
        let Some((slot, i)) = slot.and_then(|s| Some((s, s.index(added)?))) else {
            continue;
        };
        shared(main).ui.with(|s| s.slots[n].choose(i, &slot.actors));
    }
}
