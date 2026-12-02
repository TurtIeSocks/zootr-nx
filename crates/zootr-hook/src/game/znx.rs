//! The − menu's Randomizer tab: its place in the header, first of four.

use super::dev::{get_bool, set_bool, single};
use super::refill::entry;
use super::start::current_banc;
use super::{at, func, table};
use crate::switches::{INT, UINT64_ARRAY};
use crate::ui::Buttons;
use crate::ui::znx::{
    self, CHECK_ITEM, CHECK_NAME, Cell, Checks, Digits, FILL_A_FRAME, Flag, HIDE_DONE, Key, LINES,
    Label, Line, MAX_AREAS, Order, Page, RECENT, ROWS, Reads, Side, Sort, map_area,
};
use crate::{ZNX_CATEGORY, ZNX_PAGE_FILE, ZNX_SCREEN_HASH};
use core::arch::global_asm;
use core::sync::atomic::Ordering::Relaxed;

// The tab's entries, which the entries table in `game.rs` branches to.
global_asm!(
    // In place of the preset map's `cmp w1, #0x13` (the preset is in w21
    // too, the overlay in x19): the tab's preset
    // stores its category, then joins the rebuild the map's `b.hi` goes to.
    "preset_map_entry:",
    "cmp w21, #{preset}",
    "b.eq 2f",
    "cmp w21, #0x13",
    "b.hi 1f",
    "b preset_map_store",
    "2:",
    "mov w8, #{category}",
    "str w8, [x19, #{shown}]",
    "1:",
    "b preset_map_rebuild",
    // In place of the sound pick's `cmp w21, #0x13`: the tab's preset goes
    // to the per-preset table, whose entry for its low bits (0) is the −
    // menu's sounds.
    "preset_sound_entry:",
    "cmp w21, #{preset}",
    "b.eq 1f",
    "cmp w21, #0x13",
    "b.ls 1f",
    "b preset_sound_default",
    "1:",
    "b preset_sound_table",
    // In place of the header build's − branch's `mov w1, #4`, with the
    // overlay in x19, whether to animate in w20 and the pouch manager's
    // GOT page in x8: `minus_tabs` builds the four tabs and this returns
    // from the build as its own epilogue does. Without a table, the
    // game's own branch goes on.
    "minus_header_entry:",
    "str x8, [sp, #-0x10]!",
    "mov x0, x19",
    "mov w1, w20",
    "bl minus_tabs",
    "ldr x8, [sp], #0x10",
    "cbz w0, 1f",
    "ldp x20, x19, [sp, #0x40]",
    "ldp x22, x21, [sp, #0x30]",
    "ldr x23, [sp, #0x20]",
    "ldp x29, x30, [sp, #0x10]",
    "ldp d9, d8, [sp], #0x50",
    // retab, which the hook's target can't name.
    ".inst 0xd65f0fff",
    "1:",
    "mov w1, #4",
    "b minus_header_resume",
    preset = const crate::ZNX_PRESET,
    category = const ZNX_CATEGORY,
    shown = const SHOWN,
);

/// The overlay's tab list and its length, the shown category, and
/// whether Key Items and Threads of Time were seen unopened.
const TABS: usize = 0x330;
const TAB_COUNT: usize = 0x328;
const SHOWN: usize = 0x358;
const KEY_ITEMS_NEW: usize = 0x35d;
const LOG_NEW: usize = 0x35e;
/// A tab's layout root.
const TAB_ROOT: usize = 0x20;
/// The − menu's categories: Key Items, Threads of Time, Map.
const KEY_ITEMS: u32 = 6;
const LOG: u32 = 1;
const MAP: u32 = 2;
/// The pouch kind of the key items, and where an item list keeps its
/// count and items.
const KEY_ITEM_KIND: u32 = 4;
const LIST_COUNT: usize = 0x8;
const LIST_ITEMS: usize = 0x10;
/// The challenge log the Threads of Time test reads, in its holder.
const LOG_OF: usize = 0x4f8;
/// The message system's lookup, from its holder: `[[holder + 0x38] + 0xc8]`.
const MESSAGES_AT: [usize; 2] = [0x38, 0xc8];

/// The tab's label in the header's message file, which the seed adds.
const LABEL: &[u8] = b"Randomizer\0";
/// The screen manager's names, whose lookup (`(names, hash)`, the vtable
/// slot) gives a screen's row or -1, and its screens and their count.
const SCREEN_NAMES: usize = 0x48;
const SCREEN_FIND: usize = 0x50;
const SCREENS: usize = 0x10;
const SCREEN_COUNT: usize = 0x8;
/// A screen's layout root, and a byte that's nonzero while it's open.
const SCREEN_ROOT: usize = 0x28;
const SCREEN_OPEN: usize = 0x1a6;

type TabSet = unsafe extern "C" fn(usize, u32, bool);
type TabLight = unsafe extern "C" fn(usize, bool, bool);
type TabShow = unsafe extern "C" fn(usize, u32);
type PouchList = unsafe extern "C" fn(usize, u32) -> usize;
type Chain = unsafe extern "C" fn(usize) -> usize;
type ItemEntry = unsafe extern "C" fn(usize, u32) -> usize;
type Held = unsafe extern "C" fn(usize) -> bool;
type LogOpen = unsafe extern "C" fn(usize) -> bool;
type MapOpen = unsafe extern "C" fn() -> bool;
type Message = unsafe extern "C" fn(usize, *mut Text, *const *const u8, *const *const u8) -> u32;
type PaneFind = unsafe extern "C" fn(*const u8, usize, *mut usize) -> usize;
type PaneText = unsafe extern "C" fn(usize, usize, *const Text, u32, usize) -> u32;
type ScreenFind = unsafe extern "C" fn(usize, u32) -> i32;

/// A message the lookup fills: its text, its length, and a word the
/// game starts at -1.
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct Text {
    text: usize,
    len: u32,
    end: i64,
}

impl Text {
    /// Its UTF-8 text, up to its nul. The lookup's `len` isn't known to
    /// count bytes, so it's left alone.
    fn bytes(self) -> &'static [u8] {
        /// The longest line read: a `Flags` label runs to some 30,000.
        const LONGEST: usize = 1 << 17;
        if self.text == 0 {
            return &[];
        }
        let at = self.text as *const u8;
        let mut len = 0;
        // SAFETY: the message system's own text, nul-terminated.
        unsafe {
            while len < LONGEST && *at.add(len) != 0 {
                len += 1;
            }
            core::slice::from_raw_parts(at, len)
        }
    }
}

/// The − menu's header, in place of the build's own − branch: the
/// Randomizer tab first, then Key Items, Threads of Time and Map, each
/// open as the game decides, the shown one lit. 0 without a table: the
/// game builds its own three.
///
/// # Safety
/// Only the − branch's entry calls this, with the overlay.
#[unsafe(no_mangle)]
unsafe extern "C" fn minus_tabs(overlay: usize, animate: u32) -> u32 {
    let Some((main, table)) = table() else {
        return 0;
    };
    unsafe {
        let o = table.offsets;
        let word = |off| *((overlay + off) as *const u32);
        let tabs = *((overlay + TABS) as *const *const usize);
        // Past the list, the game takes the first tab, as its own build does.
        let tab = |i: usize| *tabs.add(if (word(TAB_COUNT) as usize) > i { i } else { 0 });
        let set: TabSet = func(main, o.tab_set);
        let light: TabLight = func(main, o.tab_light);
        let show: TabShow = func(main, o.tab_show);

        let key_items = key_items_held(main, &o) && *((overlay + KEY_ITEMS_NEW) as *const u8) == 0;
        let log_open: LogOpen = func(main, o.log_open);
        let log = at(main, o.challenges as usize)
            .and_then(|h| at(h, LOG_OF))
            .is_some_and(|l| log_open(l))
            && *((overlay + LOG_NEW) as *const u8) == 0;
        let map_open: MapOpen = func(main, o.map_open);
        // Key Items' look for the Randomizer tab, which has no look of its
        // own, then its own label over Key Items'.
        let tabs_in_order = [
            (ZNX_CATEGORY, KEY_ITEMS, true),
            (KEY_ITEMS, KEY_ITEMS, key_items),
            (LOG, LOG, log),
            (MAP, MAP, map_open()),
        ];
        for (i, (category, look, open)) in tabs_in_order.into_iter().enumerate() {
            set(tab(i), look, open);
            light(tab(i), word(SHOWN) == category, animate & 1 == 1);
            show(tab(i), 0);
        }
        label(main, &o, tab(0));
    }
    1
}

/// Whether Link holds a key item, as the header's Key Items test asks.
///
/// # Safety
/// `o` is this build's.
unsafe fn key_items_held(main: usize, o: &crate::Offsets) -> bool {
    unsafe {
        let Some(manager) = single(main, o.pouch_menu) else {
            return false;
        };
        let list: PouchList = func(main, o.pouch_list);
        let name: Chain = func(main, o.item_name);
        let entry: ItemEntry = func(main, o.item_entry);
        let key: Chain = func(main, o.entry_key);
        let held: Held = func(main, o.key_held);
        let list = list(manager, KEY_ITEM_KIND);
        let count = *((list + LIST_COUNT) as *const i32);
        let items = *((list + LIST_ITEMS) as *const *const usize);
        (0..count.max(0) as usize).any(|i| held(key(entry(name(*items.add(i)), 0))))
    }
}

/// Puts the Randomizer label on `tab`, if the seed's message file has it.
///
/// # Safety
/// `tab` is a header tab.
unsafe fn label(main: usize, o: &crate::Offsets, tab: usize) {
    unsafe {
        let file = (main + o.tab_file as usize) as *const u8;
        let pane = (main + o.tab_pane as usize) as *const u8;
        put_text(
            main,
            o,
            *((tab + TAB_ROOT) as *const usize),
            file,
            pane,
            LABEL,
        );
    }
}

/// Our page while it's open: the seed's title, and the area rows, each
/// with its found and total checks. Refilled on opening, on a move and
/// every so often (`ui::znx::Page::step`); the panes keep their text
/// between. Each UI update calls this.
///
/// # Safety
/// `o` is this build's.
// Never inlined: in its caller it would leave the far room for the full
// cave.
#[inline(never)]
#[unsafe(link_section = ".far4")]
pub(super) unsafe fn page(main: usize, o: &crate::Offsets) {
    unsafe {
        let shared = super::shared(main);
        let root = screen(main, o, ZNX_SCREEN_HASH)
            .filter(|&s| *((s + SCREEN_OPEN) as *const u8) != 0)
            .and_then(|s| at(s, SCREEN_ROOT));
        let Some(root) = root else {
            shared.znx_takes.store(0, Relaxed);
            // SAFETY: only the UI update reaches it.
            shared.znx.get().close();
            return;
        };
        let file = ZNX_PAGE_FILE.as_ptr();
        let areas = line(main, o, file, znx::AREAS);
        let flags = line(main, o, file, znx::FLAGS);
        let areas = areas.map(Text::bytes).unwrap_or_default();
        let flags = flags.map(Text::bytes).unwrap_or_default();
        let n = Digits::new(areas).areas().min(MAX_AREAS);
        let held = Buttons(shared.znx_held.load(Relaxed));
        let gd = single(main, o.gamedata);
        let maps = line(main, o, file, znx::MAPS)
            .map(Text::bytes)
            .unwrap_or_default();
        let hops = line(main, o, file, znx::HOPS)
            .map(Text::bytes)
            .unwrap_or_default();
        let recent = gd.and_then(|gd| recent(gd)).map_or(&[][..], |r| &*r);
        // Link's area: his map's, else the last he entered that has one.
        let here = (gd
            .and_then(|gd| map_hash(gd))
            .and_then(|h| map_area(maps, h)))
        .or_else(|| recent.iter().find_map(|&h| map_area(maps, h as u32)));
        let mut sort = gd.map_or(DEFAULT_SORT, |gd| read_sort(main, o, gd));
        let mut by = [0; MAX_AREAS];
        znx::keys(sort.key, n, here, (maps, hops), recent, &mut by);
        let before = sort;
        let order = Order {
            keys: by.get(..n).unwrap_or_default(),
            down: sort.down,
        };
        // SAFETY: only the UI update reaches it.
        let page = shared.znx.get();
        if let Some(gd) = gd.filter(|_| page.checks.is_some()) {
            check_view(main, o, (root, file), page, held, (areas, flags), gd);
            shared.znx_takes.store(page.takes().0, Relaxed);
            if page.checks.is_none() && page.overlay != 0 {
                guides(main, o, page.overlay);
            }
            return;
        }
        let refill = page.step(held, &order, &mut sort);
        shared.znx_takes.store(page.takes().0, Relaxed);
        put_marks(main, o, (root, file), page);
        if page.checks.is_some() != page.footer && page.overlay != 0 {
            guides(main, o, page.overlay);
        }
        if sort != before {
            // The rows refill from the next frame, in the new order.
            if let Some(gd) = gd {
                write_sort(main, o, gd, sort);
            }
            return;
        }
        if refill {
            let pane = (main + o.page_pane as usize) as *const u8;
            let title = Label::new(znx::TITLE, sort.title(), 1);
            put_text(main, o, root, file, pane, title.bytes());
            if n == 0 {
                let pane = Cell::Name.pane(0);
                let label = Label::word(znx::NO_DATA.0.as_bytes());
                put_text(main, o, root, file, pane.bytes().as_ptr(), label.bytes());
            }
        }
        // A few lines a frame: a frame that sets every row's text leaves
        // most of them blank.
        for _ in 0..FILL_A_FRAME {
            let Some(row) = page.next_row().filter(|_| n > 0) else {
                return;
            };
            if let Some(k) = row.checked_sub(ROWS) {
                let cursor = Some(usize::from(page.cursor)).filter(|&c| c < n);
                panel_line(main, o, root, file, cursor, k);
                continue;
            }
            let area = page.area(row, &order);
            let (found, total) = match (gd, area) {
                (Some(gd), Some(a)) => count((areas, flags), a, &mut Game::new(main, o, gd)),
                _ => (0, 0),
            };
            for cell in Cell::ALL {
                let label = match (area, cell) {
                    (None, _) => Label::word(znx::BLANK.0.as_bytes()),
                    (Some(a), Cell::Mark) if a == page.cursor as usize => {
                        Label::word(znx::MARK.0.as_bytes())
                    }
                    (Some(_), Cell::Mark) => Label::word(znx::BLANK.0.as_bytes()),
                    (Some(a), Cell::Name) if total > 0 && found == total => Label::area_done(a),
                    (Some(a), Cell::Name) => Label::area(a),
                    (Some(_), Cell::Found) => Label::number(u32::from(found)),
                    (Some(_), Cell::Slash) => Label::word(znx::SLASH.0.as_bytes()),
                    (Some(_), Cell::Total) => Label::number(u32::from(total)),
                };
                let pane = cell.pane(row);
                put_text(main, o, root, file, pane.bytes().as_ptr(), label.bytes());
            }
        }
    }
}

/// Whether the pause overlay `overlay` shows the Randomizer tab.
///
/// # Safety
/// `overlay` is the pause overlay.
pub(super) unsafe fn shown(overlay: usize) -> bool {
    unsafe { *((overlay + SHOWN) as *const u32) == ZNX_CATEGORY }
}

/// The order before the player picks one: nearest first.
const DEFAULT_SORT: Sort = Sort {
    key: Key::Nearest,
    down: false,
};

/// The player's order, from GameData.
///
/// # Safety
/// `gd` is GameData.
#[unsafe(link_section = ".far5")]
unsafe fn read_sort(main: usize, o: &crate::Offsets, gd: usize) -> Sort {
    unsafe {
        let key = entry(gd, INT, znx::SORT_KEY.1).map_or(0, |at| *(at as *const u32));
        let down = get_bool(main, o, gd, znx::SORT_DOWN.1).unwrap_or(false);
        Sort {
            key: Key::of(key),
            down,
        }
    }
}

/// Keep the player's order in GameData, which saves it.
///
/// # Safety
/// `gd` is GameData.
#[unsafe(link_section = ".far5")]
unsafe fn write_sort(main: usize, o: &crate::Offsets, gd: usize, sort: Sort) {
    unsafe {
        if let Some(at) = entry(gd, INT, znx::SORT_KEY.1) {
            *(at as *mut u32) = sort.key as u32;
        }
        set_bool(main, o, gd, znx::SORT_DOWN.1, sort.down);
    }
}

/// The `fnv` of the map Link is in, if any.
///
/// # Safety
/// `gd` is GameData.
#[unsafe(link_section = ".far5")]
unsafe fn map_hash(gd: usize) -> Option<u32> {
    let banc = unsafe { current_banc(gd)? };
    (!banc.is_empty()).then(|| crate::fnv(banc))
}

/// `Znx.Recent`'s maps, newest first: none on a seed without it.
///
/// # Safety
/// `gd` is GameData; the slice is good until GameData changes it.
#[unsafe(link_section = ".far5")]
unsafe fn recent(gd: usize) -> Option<&'static mut [u64]> {
    unsafe {
        let at = entry(gd, UINT64_ARRAY, znx::RECENT_MAPS.1)?;
        let len = *(at as *const u64) as usize;
        let values = *((at + 8) as *const *mut u64);
        (!values.is_null()).then(|| core::slice::from_raw_parts_mut(values, len.min(RECENT)))
    }
}

/// Each UI update: put Link's map first in `Znx.Recent`, menu open or
/// not. Only the UI thread runs it: Link's update runs on more than one
/// thread at once, and two shifts at once left maps doubled.
///
/// # Safety
/// `o` is this build's.
#[unsafe(link_section = ".far5")]
#[inline(never)]
pub(super) unsafe fn note_map(main: usize, o: &crate::Offsets) {
    unsafe {
        let Some(gd) = single(main, o.gamedata) else {
            return;
        };
        if let (Some(map), Some(recent)) = (map_hash(gd), recent(gd)) {
            znx::remember(recent, map.into());
        }
    }
}

/// The cursor's marks after a move within the rows showing: its old row
/// blanked, its new one marked, this frame rather than with a refill.
///
/// # Safety
/// `root` and `file` are our page's, as for [`page`].
#[inline(never)]
#[unsafe(link_section = ".far6")]
unsafe fn put_marks(
    main: usize,
    o: &crate::Offsets,
    (root, file): (usize, *const u8),
    page: &mut Page,
) {
    let Some([from, to]) = page.marks.take() else {
        return;
    };
    unsafe {
        let blank = Label::word(znx::BLANK.0.as_bytes());
        let pane = Cell::Mark.pane(from.into());
        put_text(main, o, root, file, pane.bytes().as_ptr(), blank.bytes());
        let mark = Label::word(znx::MARK.0.as_bytes());
        let pane = Cell::Mark.pane(to.into());
        put_text(main, o, root, file, pane.bytes().as_ptr(), mark.bytes());
    }
}

/// The check view of `page`, on `root` with message file `file`: the
/// cursor moved over the area's checks, then one row or panel line
/// filled, a check's name on the row and, once done, its item on the
/// panel line beside it.
///
/// # Safety
/// `o` is this build's; `root` is our layout's root; `gd` is GameData.
#[unsafe(link_section = ".far5")]
#[inline(never)]
unsafe fn check_view(
    main: usize,
    o: &crate::Offsets,
    (root, file): (usize, *const u8),
    page: &mut Page,
    held: Buttons,
    (areas, flags): (&[u8], &[u8]),
    gd: usize,
) {
    unsafe {
        let Some(view) = page.checks else {
            return;
        };
        let area = usize::from(view.area);
        let mut game = Game::new(main, o, gd);
        let mut hide = get_bool(main, o, gd, HIDE_DONE.1) == Some(true);
        let before = hide;
        let (n, _) = shown_checks((areas, flags), area, &mut game, hide, 0);
        if page.step_checks(held, n, &mut hide) {
            let pane = (main + o.page_pane as usize) as *const u8;
            put_text(main, o, root, file, pane, Label::area(area).bytes());
        }
        put_marks(main, o, (root, file), page);
        if hide != before {
            set_bool(main, o, gd, HIDE_DONE.1, hide);
            return;
        }
        for _ in 0..FILL_A_FRAME {
            let (Some(view), Some(row)) = (page.checks, page.next_row()) else {
                return;
            };
            let line = row % ROWS;
            let rank = view.top + line as u16;
            let (_, check) = shown_checks((areas, flags), area, &mut game, hide, rank);
            let blank = Label::word(znx::BLANK.0.as_bytes());
            let (mut mark, mut name, mut item) = (blank, blank, blank);
            if let Some((i, done)) = check {
                name = Label::new(CHECK_NAME, i.into(), 1);
                if done {
                    item = Label::new(CHECK_ITEM, i.into(), 1);
                }
                if rank == view.cursor {
                    mark = Label::word(znx::MARK.0.as_bytes());
                }
            }
            if row < ROWS {
                let texts = [mark, name, blank, blank, blank];
                for (cell, text) in Cell::ALL.into_iter().zip(texts) {
                    put_text(
                        main,
                        o,
                        root,
                        file,
                        cell.pane(row).bytes().as_ptr(),
                        text.bytes(),
                    );
                }
            } else {
                for side in Side::ALL {
                    let text = if side == Side::Value { item } else { blank };
                    put_text(
                        main,
                        o,
                        root,
                        file,
                        side.pane(line).bytes().as_ptr(),
                        text.bytes(),
                    );
                }
            }
        }
    }
}

/// Whether `flag` is set: a Bool in GameData, or a placement's own flag
/// in GameData's key table `keys`.
///
/// # Safety
/// `gd` is GameData.
#[unsafe(link_section = ".far4")]
unsafe fn is_set(
    main: usize,
    o: &crate::Offsets,
    gd: usize,
    keys: Option<&[u8]>,
    flag: Flag,
) -> bool {
    match flag {
        Flag::Bool(h) => (unsafe { get_bool(main, o, gd, h) }) == Some(true),
        Flag::Key(k) => keys.is_some_and(|e| crate::keys::value(e, k).is_some_and(|v| v != 0)),
    }
}

/// Panel line `k` of area `area`'s: its word, then its value or, for the
/// keys, the held and total numbers, blank past the panel's lines.
///
/// # Safety
/// `o` is this build's; `root` is our layout's root.
#[unsafe(link_section = ".far5")]
#[inline(never)]
unsafe fn panel_line(
    main: usize,
    o: &crate::Offsets,
    root: usize,
    file: *const u8,
    area: Option<usize>,
    k: usize,
) {
    unsafe {
        let gd = single(main, o.gamedata);
        let mut out = [Line::Hint(0); LINES];
        let n = match (gd, area) {
            (Some(gd), Some(area)) => {
                let dungeons = line(main, o, file, znx::DUNGEONS);
                let stones = line(main, o, file, znx::STONES);
                let data = (bytes(dungeons), bytes(stones));
                znx::lines(data, area, &mut Game::new(main, o, gd), &mut out)
            }
            _ => 0,
        };
        let blank = Label::word(znx::BLANK.0.as_bytes());
        let shown = out.get(k).filter(|_| k < n);
        let numbers = match shown {
            Some(&Line::Keys { held, total }) => [
                Label::number(held),
                Label::word(znx::SLASH.0.as_bytes()),
                Label::number(total),
            ],
            _ => [blank; 3],
        };
        let texts = [
            shown.map_or(blank, |l| l.word()),
            shown.and_then(|l| l.value()).unwrap_or(blank),
        ];
        for (side, text) in Side::ALL.into_iter().zip(texts.into_iter().chain(numbers)) {
            let pane = side.pane(k);
            put_text(main, o, root, file, pane.bytes().as_ptr(), text.bytes());
        }
    }
}

/// The tab's footer on pause overlay `overlay`, for the view showing: the
/// game's guides, each with our own words written over its text where
/// the game has none of its own: the text pane of each guide, which the
/// game's guide setter fills from `Guide_<name>`, named by our
/// [`znx::GUIDE_PANE`] line.
///
/// # Safety
/// `overlay` is the pause overlay, on the UI thread.
#[unsafe(link_section = ".far5")]
#[inline(never)]
pub(super) unsafe fn guides(main: usize, o: &crate::Offsets, overlay: usize) {
    use super::start::{A, B, BACK, GuideCount, GuideSet, SELECT, X, Y};
    use crate::{ORDER_GUIDE, SORT_GUIDE};
    unsafe {
        // SAFETY: only the UI thread reaches it.
        let page = super::shared(main).znx.get();
        page.overlay = overlay;
        page.footer = page.checks.is_some();
        let count: GuideCount = func(main, o.guide_count);
        let set: GuideSet = func(main, o.guide_set);
        // A match, not a table: a table of names would need relocating.
        let n = if page.footer { 2 } else { 3 };
        count(overlay, n);
        let root = *((overlay + OVERLAY_ROOT) as *const usize);
        let file = ZNX_PAGE_FILE.as_ptr();
        // The pane's path, its guide's number put in for each guide.
        // No slicing: its helpers would land outside the far room.
        let mut pane = [0u8; 48];
        let mut digits = None;
        let path = bytes(line(main, o, file, znx::GUIDE_PANE));
        for (i, &c) in path.iter().enumerate().take(pane.len() - 1) {
            pane[i] = c;
            if digits.is_none() && c.is_ascii_digit() {
                digits = Some(i);
            }
        }
        for slot in 0..n {
            let (button, guide, label) = match (page.footer, slot) {
                (true, 0) => (B, BACK, znx::GUIDE_AREAS.0),
                (true, _) => (X, SORT_GUIDE, znx::GUIDE_HIDE.0),
                (false, 0) => (A, SELECT, znx::GUIDE_CHECKS.0),
                (false, 1) => (X, SORT_GUIDE, ""),
                _ => (Y, ORDER_GUIDE, ""),
            };
            set(overlay, slot, button, guide);
            if let (false, Some(d)) = (label.is_empty(), digits)
                && let Some(digit) = pane.get_mut(d + 1)
            {
                *digit = b'0' + slot as u8;
                let text = Label::word(label.as_bytes());
                put_text(main, o, root, file, pane.as_ptr(), text.bytes());
            }
        }
    }
}

/// The pause overlay's layout root, which its guide panes are found in.
const OVERLAY_ROOT: usize = 0x28;

/// Area `area`'s done and total checks.
#[unsafe(link_section = ".far5")]
fn count((areas, flags): (&[u8], &[u8]), area: usize, game: &mut Game) -> (u16, u16) {
    match Checks::of(areas, flags, area) {
        Some(checks) => checks.count(game),
        None => (0, 0),
    }
}

/// The checks of area `area` the check view shows: how many, and the one
/// at `rank`.
#[unsafe(link_section = ".far5")]
fn shown_checks(
    (areas, flags): (&[u8], &[u8]),
    area: usize,
    game: &mut Game,
    hide: bool,
    rank: u16,
) -> (u16, Option<(u16, bool)>) {
    match Checks::of(areas, flags, area) {
        Some(checks) => checks.shown(game, hide, rank),
        None => (0, None),
    }
}

/// A line's text, empty for none.
#[unsafe(link_section = ".far5")]
fn bytes(text: Option<Text>) -> &'static [u8] {
    match text {
        Some(t) => t.bytes(),
        None => &[],
    }
}

/// The game as the panel reads it: GameData `gd` and its key table.
struct Game<'a> {
    main: usize,
    o: &'a crate::Offsets,
    gd: usize,
    keys: Option<&'a [u8]>,
}

impl<'a> Game<'a> {
    /// GameData `gd` as the page reads it.
    ///
    /// # Safety
    /// `gd` is GameData and `o` this build's.
    #[unsafe(link_section = ".far5")]
    unsafe fn new(main: usize, o: &'a crate::Offsets, gd: usize) -> Self {
        let keys = match unsafe { super::key_entries(gd) } {
            Some(k) => Some(&*k),
            None => None,
        };
        Self { main, o, gd, keys }
    }
}

impl Reads for Game<'_> {
    #[unsafe(link_section = ".far5")]
    fn int(&mut self, hash: u32) -> u32 {
        // SAFETY: `gd` is GameData, and an Int's value is its first word.
        unsafe { entry(self.gd, INT, hash).map_or(0, |at| *(at as *const u32)) }
    }

    #[unsafe(link_section = ".far5")]
    fn done(&mut self, flag: Flag) -> bool {
        // SAFETY: `gd` is GameData and `o` this build's.
        unsafe { is_set(self.main, self.o, self.gd, self.keys, flag) }
    }
}

/// The screen whose name hashes to `hash`, once the game has made it.
///
/// # Safety
/// `o` is this build's.
#[unsafe(link_section = ".far4")]
unsafe fn screen(main: usize, o: &crate::Offsets, hash: u32) -> Option<usize> {
    unsafe {
        let manager = at(main, o.screens as usize)?;
        let names = at(manager, SCREEN_NAMES)?;
        let find: ScreenFind = core::mem::transmute(at(at(names, 0)?, SCREEN_FIND)?);
        // An unknown name is -1, which the game's own lookups take as row 0.
        let row = find(names, hash);
        let count = *((manager + SCREEN_COUNT) as *const u32);
        if row < 0 || row as u32 >= count {
            return None;
        }
        at(at(manager, SCREENS)?, 8 * row as usize)
    }
}

/// The line `label` of the message file `file`, if it has it.
///
/// # Safety
/// `o` is this build's; the two names are nul-terminated.
#[unsafe(link_section = ".far4")]
pub(super) unsafe fn line(
    main: usize,
    o: &crate::Offsets,
    file: *const u8,
    label: &[u8],
) -> Option<Text> {
    unsafe {
        let [system, lookup] = MESSAGES_AT;
        let messages = at(main, o.messages as usize)
            .and_then(|h| at(h, system))
            .and_then(|s| at(s, lookup))?;
        let message: Message = func(main, o.message);
        let mut text = Text {
            text: 0,
            len: 0,
            end: -1,
        };
        let label = label.as_ptr();
        (message(messages, &mut text, &file, &label) == 0).then_some(text)
    }
}

/// Puts the line `label` of the message file `file` in the text pane at
/// `pane` under the layout `root`, if the file has it.
///
/// # Safety
/// `root` is a layout root; the three names are nul-terminated.
#[unsafe(link_section = ".far4")]
unsafe fn put_text(
    main: usize,
    o: &crate::Offsets,
    root: usize,
    file: *const u8,
    pane: *const u8,
    label: &[u8],
) {
    unsafe {
        let Some(text) = line(main, o, file, label) else {
            return;
        };
        let find: PaneFind = func(main, o.pane_find);
        let set: PaneText = func(main, o.pane_text);
        let mut layout = 0;
        let key = find(pane, root, &mut layout);
        if key != 0 && layout != 0 {
            set(layout, key, &text, 0, 0);
        }
    }
}
