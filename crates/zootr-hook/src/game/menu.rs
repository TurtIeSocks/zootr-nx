//! The slots Link cycles on the pause menu's Items and Equipment pages.
//! The controller reads go through `npad_states`, which runs each slot's
//! cycle and keeps its presses from the game. Each page's build and
//! leaving say when it's up, and after each UI update `ui_update` makes
//! each slot's cell show what the store says, on the menu's own thread.
//! See `docs/research/in-game-ui.md`.

use super::{at, chests, dev, func, hooked, name, shared, songbook, table};
use crate::Table;
use crate::layout::actor::Text;
use crate::layout::menu::{
    Animation, AnimationControl, Button, Cell, CellLayout, Material, MenuPage, PadState, Pane,
    Panes,
};
use crate::layout::{At, Field, Pointers};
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

type CellSet = unsafe extern "C" fn(usize, *const *const u8, i32, i32, i32);
type Focus = unsafe extern "C" fn(usize, usize, usize, usize);
type AnimFrame = unsafe extern "C" fn(usize, f32);
type Equipped = unsafe extern "C" fn(usize, u8, u32) -> i32;
type Worn = unsafe extern "C" fn(usize, *const *const u8) -> u32;
type Redraw = unsafe extern "C" fn(usize, u32);
type Icon = unsafe extern "C" fn(usize, *const *const u8, u32, u32);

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
    // Every seed reads on: Return to Start is always on.
    if n <= 0 {
        return n;
    }
    let slots = table.slots.map(|s| s.map(|s| s.actors));
    let ms = songbook::ms(&table);
    let clock = songbook::now();
    let state = |i: i32| At::<PadState>::new(states as usize).nth(i as usize);
    // SAFETY: the call wrote `n` states.
    let now = Buttons(unsafe { state(0).get(PadState::BUTTONS) } as u32);
    crate::overlay::read(
        &shared(main).stick,
        now & Buttons::STICK_PRESS != Buttons::NONE,
    );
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
        let mut on_slot = false;
        for &cell in cells {
            on_slot |= focused(cell.to(l.button)?);
        }
        let owns = chests::owned(main, o)?;
        let held = (0..slot.actors.ages.len())
            .filter(|&i| slot.actor(i).is_some_and(|(n, _)| owns(n)))
            .fold(0, |held, i| held | 1 << i);
        let gd = dev::single(main, o.gamedata)?;
        let child = dev::get_bool(main, o, gd, crate::slots::CHILDHOOD)?;
        let seen = Seen {
            on_slot,
            child,
            held,
        };
        // The wheel equips a trade item without the page: it's the pick.
        let worn = match slot.page {
            Page::Items => {
                let equipped: Equipped = func(main, o.equipped);
                let kind = equipped(at(main, o.manager as usize)?, child.into(), 1);
                (0..slot.actors.ages.len())
                    .find(|&i| slot.actor(i).is_some_and(|(_, k)| i32::from(k) == kind))
            }
            Page::Equipment => None,
        };
        let (want, cycling, fresh) = ui.with(|s| {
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
            (state.showing(&slot.actors), state.cycling(), fresh)
        });
        for &cell in cells {
            tint(cell, l.cursor_line, if cycling { CYCLING } else { PLAIN })?;
        }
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
                draw(main, o, slot.page, &l, cell, actor, kind, child);
            }
        }
    }
    Some(())
}

/// Whether the cursor is on the cell whose button is `button`.
///
/// # Safety
/// `button` is a page cell's button.
#[inline(always)]
unsafe fn focused(button: At<Button>) -> bool {
    CURSOR_ON.contains(&unsafe { button.get(Button::STATE) })
}

/// Make one cell of a slot on `page`, laid out as `l`, show `actor`, drawn
/// as `kind`.
///
/// # Safety
/// `cell` is a page's cell, and the offsets are this build's.
#[allow(clippy::too_many_arguments)]
unsafe fn draw(
    main: usize,
    o: &crate::Offsets,
    page: Page,
    l: &Places,
    cell: At<Cell>,
    actor: &[u8],
    kind: u8,
    child: bool,
) -> Option<()> {
    unsafe {
        let on_button = match page {
            Page::Items => {
                let set: CellSet = func(main, o.cell_set);
                set(cell.0, &actor.as_ptr(), i32::from(kind), 0, 1);
                let equipped: Equipped = func(main, o.equipped);
                equipped(at(main, o.manager as usize)?, child.into(), 1) == i32::from(kind)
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
                    let icon: Icon = func(main, o.icon);
                    icon(cell.to(Cell::EQUIPMENT_PICTURE)?.0, &to.cast_const(), 0, 0);
                }
                seek(main, o, cell, Cell::EQUIPMENT_ICON, f32::from(kind))?;
                let worn: Worn = func(main, o.worn);
                worn(dev::single(main, o.pouch_menu)?, &to.cast_const()) & 1 != 0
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
            func::<Redraw>(main, o.redraw)(cell.0, 0);
        }
        let button = cell.to(l.button)?;
        if focused(button) {
            for refresh in [o.unfocus, o.focus] {
                func::<Focus>(main, refresh)(button.0, 0, 0, 0);
            }
        }
    }
    Some(())
}

/// Seek the cell's animation at `anim` to `frame`, unless it's there.
///
/// # Safety
/// `cell` is a page's cell, and the offsets are this build's.
unsafe fn seek(
    main: usize,
    o: &crate::Offsets,
    cell: At<Cell>,
    anim: Field<Cell, At<Animation>>,
    frame: f32,
) -> Option<()> {
    unsafe {
        let anim = cell.to(anim)?;
        if anim.to(Animation::CONTROL)?.get(AnimationControl::FRAME) != frame {
            func::<AnimFrame>(main, o.anim_frame)(anim.0, frame);
        }
    }
    Some(())
}

/// Tint the cell's cursor border, unless it's that color.
///
/// # Safety
/// `cell` is a page's cell.
unsafe fn tint(cell: At<Cell>, cursor_line: usize, color: [f32; 4]) -> Option<()> {
    unsafe {
        let panes = cell.to(Cell::LAYOUT)?.to(CellLayout::PANES)?;
        (usize::from(panes.get(Panes::COUNT)) > cursor_line).then_some(())?;
        let line = panes.to(Panes::LIST)?.nth(cursor_line);
        let now = line.to(Pane::MATERIAL)?.within(Material::COLOR).ptr();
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
