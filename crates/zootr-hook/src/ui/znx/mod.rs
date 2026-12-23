//! The Randomizer tab's page (znx menu spec, step 2b): its rows' panes,
//! the labels the hook puts in them, the seed's data labels, and the
//! cursor, over the areas or, in the check view, one area's checks. The hook reads the data labels in place, from the message
//! file's text, so it keeps nothing of them between frames.

use super::{Buttons, Input};

mod checks;
mod panel;
mod sort;
pub use checks::{
    CHECK_ITEM, CHECK_NAME, Checks, GUIDE_AREAS, GUIDE_CHECKS, GUIDE_HIDE, GUIDE_PANE, View,
};
pub use panel::{
    DUNGEONS, HINT_ITEM, LINES, Line, OF, Part, REWARD_NAME, Reads, STONES, Side, WORDS, lines,
};
#[cfg(not(target_os = "none"))]
pub use panel::{encode_dungeon, encode_stone};
pub use sort::{
    FAR, HOPS, Key, MAPS, NONE, Order, RECENT, Sort, TITLE, hops, keys, map_area, remember,
};
#[cfg(not(target_os = "none"))]
pub use sort::{KEY_NAMES, encode_hops, encode_maps};

/// Rows on the page, top down.
pub const ROWS: usize = 12;
/// The rows, then the panel's lines: what a refill fills, one a frame.
pub const FILLS: usize = ROWS + LINES;
/// The most areas the page lists; a seed's areas past them are left off.
pub const MAX_AREAS: usize = 128;
/// UI frames between looks, while nothing is pressed, at whether what the
/// page shows has changed.
const REFILL_EVERY: u16 = 30;
/// Lines filled a frame after a refill. A frame that sets every row's text
/// leaves most of them blank.
pub const FILL_A_FRAME: usize = 4;
/// The prefixes of an area's name's labels: as is, and in the done color.
pub const AREA: &[u8] = b"A";
pub const AREA_DONE: &[u8] = b"D";
/// UI frames a move key is held before it repeats, then between repeats.
const REPEAT_AFTER: u16 = 10;
const REPEAT_EVERY: u16 = 2;
const UP: Buttons = Buttons(Buttons::D_UP.0 | Buttons::STICK_UP.0);
const DOWN: Buttons = Buttons(Buttons::D_DOWN.0 | Buttons::STICK_DOWN.0);
/// The buttons the page takes from the game while it's showing: moves,
/// X for the sort key (or hiding done checks), Y for its direction, A
/// into an area's checks. B too in the check view ([`Page::takes`]).
const TAKEN: Buttons = Buttons(UP.0 | DOWN.0 | Buttons::X.0 | Buttons::Y.0 | Buttons::A.0);

/// The data labels: each area's check count, and each check's flags.
pub const AREAS: &[u8] = b"Areas\0";
pub const FLAGS: &[u8] = b"Flags\0";
/// The page's fixed words, as (label, text): an empty row's (a space: an
/// empty line leaves the old text up), the cursor's, a count's slash, and
/// the first row's when the seed has no areas.
pub const BLANK: (&str, &str) = ("Blank", " ");
pub const MARK: (&str, &str) = ("Mark", ">");
pub const SLASH: (&str, &str) = ("Slash", "/");
pub const NO_DATA: (&str, &str) = ("NoData", "No tracker data for this seed");

/// A row's panes. Each is named its kind's name, then its row's number
/// in two digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Mark,
    Name,
    Found,
    Slash,
    Total,
}

impl Cell {
    pub const ALL: [Self; 5] = [
        Self::Mark,
        Self::Name,
        Self::Found,
        Self::Slash,
        Self::Total,
    ];

    const fn kind(self) -> &'static [u8] {
        match self {
            Self::Mark => b"ZnxMark",
            Self::Name => b"ZnxName",
            Self::Found => b"ZnxFound",
            Self::Slash => b"ZnxSlash",
            Self::Total => b"ZnxTotal",
        }
    }

    /// Its pane in row `row`.
    pub fn pane(self, row: usize) -> Label {
        Label::new(self.kind(), row as u32, 2)
    }
}

/// A name the hook hands the game: ASCII, nul-terminated.
#[derive(Clone, Copy)]
pub struct Label {
    buf: [u8; LONGEST + 1],
    len: usize,
}

/// The longest label, past which bytes are left off.
const LONGEST: usize = 15;

impl Label {
    /// `word` alone.
    pub fn word(word: &[u8]) -> Self {
        let mut label = Self {
            buf: [0; LONGEST + 1],
            len: 0,
        };
        label.push(word);
        label
    }

    /// `prefix`, then `n` in decimal in at least `width` digits.
    pub fn new(prefix: &[u8], n: u32, width: usize) -> Self {
        // Lowest digit first, then pushed highest first.
        let mut digits = [0u8; 10];
        let (mut n, mut count) = (n, 0);
        while count < digits.len() && (n > 0 || count < width.max(1)) {
            digits[count] = b'0' + (n % 10) as u8;
            n /= 10;
            count += 1;
        }
        let mut label = Self::word(prefix);
        for &d in digits.iter().take(count).rev() {
            label.push_byte(d);
        }
        label
    }

    /// Adds `bytes`, as many as fit before the nul.
    fn push(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.push_byte(b);
        }
    }

    fn push_byte(&mut self, b: u8) {
        if self.len < LONGEST
            && let Some(slot) = self.buf.get_mut(self.len)
        {
            *slot = b;
            self.len += 1;
        }
    }

    /// The label of the number `n`.
    pub fn number(n: u32) -> Self {
        Self::new(b"", n, 1)
    }

    /// The label of area `i`'s name.
    pub fn area(i: usize) -> Self {
        Self::new(AREA, i as u32, 1)
    }

    /// The label of area `i`'s name once all its checks are done.
    pub fn area_done(i: usize) -> Self {
        Self::new(AREA_DONE, i as u32, 1)
    }

    /// The label, with its nul.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: `len` stays under the buffer's length (`push_byte`).
        unsafe { core::slice::from_raw_parts(self.buf.as_ptr(), self.len + 1) }
    }

    #[cfg(not(target_os = "none"))]
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or_default()
    }
}

/// The panes of fill `row`: a row's cells, or a panel line's sides.
pub fn panes(row: usize) -> [Label; 5] {
    match row.checked_sub(ROWS) {
        Some(line) => Side::ALL.map(|side| side.pane(line)),
        None => Cell::ALL.map(|cell| cell.pane(row)),
    }
}

/// A hash of what the page shows: its `title`, then the `labels` of each
/// of its first `fills` fills.
pub fn fingerprint(
    title: &Label,
    fills: usize,
    mut labels: impl FnMut(usize) -> [Label; 5],
) -> u16 {
    let mut h = crate::fnv(title.bytes());
    for row in 0..fills {
        for label in labels(row) {
            h = h.rotate_left(7) ^ crate::fnv(label.bytes());
        }
    }
    (h ^ h >> 16) as u16
}

/// The top row's rank once the cursor's at `rank` of `n`: the cursor kept
/// in view, no row left empty while there's more above.
fn scroll(rank: u16, top: u16, n: usize) -> u16 {
    let rows = ROWS as u16;
    let top = match rank {
        r if r < top => r,
        r if r >= top + rows => r + 1 - rows,
        _ => top,
    };
    top.min(n.saturating_sub(ROWS) as u16)
}

/// A digit of the data labels: six bits, from `'0'` up, so every digit
/// is printable and none is a message tag.
const ZERO: u8 = b'0';
const BASE: u8 = 64;
/// Digits in an area's check count, a flag's kind, a Bool's hash and a
/// placement's key.
const COUNT: usize = 2;
const KIND: usize = 1;
const BOOL: usize = 6;
const KEY: usize = 11;

/// What's set once a check is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    /// A GameData Bool, by its hash.
    Bool(u32),
    /// A placement's own flag, by its key: set once nonzero.
    Key(u64),
}

/// A data label's text, read a digit at a time. It ends at its first
/// character that's no digit (the nul past it, say).
pub struct Digits<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Digits<'a> {
    pub fn new(text: &'a [u8]) -> Self {
        let end = (text.iter())
            .position(|c| !(ZERO..ZERO + BASE).contains(c))
            .unwrap_or(text.len());
        Self {
            text: &text[..end],
            at: 0,
        }
    }

    /// The next `n` digits as one number, the first the highest.
    fn take(&mut self, n: usize) -> Option<u64> {
        let digits = self.text.get(self.at..self.at + n)?;
        self.at += n;
        Some(digits.iter().fold(0, |v, &c| v << 6 | u64::from(c - ZERO)))
    }

    /// How many areas an `Areas` label lists.
    pub fn areas(&self) -> usize {
        self.text.len() / COUNT
    }

    /// The next area's check count, from an `Areas` label.
    pub fn count(&mut self) -> Option<u16> {
        self.take(COUNT).map(|n| n as u16)
    }

    /// How many flags the next check of a `Flags` label has.
    pub fn flags(&mut self) -> Option<u64> {
        self.take(KIND)
    }

    /// The check's next flag.
    pub fn flag(&mut self) -> Option<Flag> {
        Some(match self.take(KIND)? {
            0 => Flag::Bool(self.take(BOOL)? as u32),
            _ => Flag::Key(self.take(KEY)?),
        })
    }

    /// The next flag group: none past the end, `Some(None)` for an empty
    /// one (a thing the dungeon doesn't have), else whether `set` says any
    /// of its flags is, asked only when `ask`.
    fn check(&mut self, ask: bool, mut set: impl FnMut(Flag) -> bool) -> Option<Option<bool>> {
        let flags = self.flags()?;
        let mut any = false;
        for _ in 0..flags {
            let flag = self.flag()?;
            any |= ask && set(flag);
        }
        Some((flags > 0).then_some(any))
    }

    /// Whether the next check is done: whether `set` says any of its
    /// flags is. None past the label's end.
    #[cfg(not(target_os = "none"))]
    pub fn done(&mut self, set: impl FnMut(Flag) -> bool) -> Option<bool> {
        Some(self.check(true, set)?.unwrap_or(false))
    }
}

/// `v` in `n` digits, the highest first.
#[cfg(not(target_os = "none"))]
fn put(out: &mut String, v: u64, n: usize) {
    for i in (0..n).rev() {
        let d = (v >> (6 * i)) as u8 % BASE;
        out.push(char::from(ZERO + d));
    }
}

/// The `Areas` label: each area's check count.
#[cfg(not(target_os = "none"))]
pub fn encode_areas(counts: &[u16]) -> String {
    let mut out = String::new();
    counts.iter().for_each(|&c| put(&mut out, c.into(), COUNT));
    out
}

/// One check of the `Flags` label: its flags, any of which does it.
#[cfg(not(target_os = "none"))]
pub fn encode_check(out: &mut String, flags: &[Flag]) {
    put(out, flags.len() as u64, KIND);
    for flag in flags {
        match *flag {
            Flag::Bool(h) => {
                put(out, 0, KIND);
                put(out, h.into(), BOOL);
            }
            Flag::Key(k) => {
                put(out, 1, KIND);
                put(out, k, KEY);
            }
        }
    }
}

/// The page's cursor and scroll, kept while the menu is open.
#[derive(Clone, Copy, Default)]
pub struct Page {
    /// The area the cursor is on, and the place in the order of the top
    /// row's: the cursor stays on its area through a re-sort.
    pub cursor: u16,
    pub top: u16,
    input: Input,
    /// UI frames a move key has been held.
    held_for: u16,
    frame: u16,
    open: bool,
    /// The next row or panel line to fill, [`FILLS`] once all are.
    next: u16,
    /// The view changed: the next frame refills, title and all.
    again: bool,
    /// The check view, while it shows.
    pub checks: Option<View>,
    /// B left the check view and is still down: the game mustn't see it.
    b_out: bool,
    /// The pause overlay whose footer shows the tab's guides, and whether
    /// they're the check view's.
    pub overlay: usize,
    pub footer: bool,
    /// The cursor moved within the rows showing: its old row and its new,
    /// whose marks to redraw now rather than with the next refill.
    pub marks: Option<[u8; 2]>,
    /// The [`fingerprint`] of what the last fill drew. Its 2 bytes are
    /// all the room the page has: 1.1.1's list page has no byte to spare.
    drawn: u16,
}

impl Page {
    /// A UI frame with the page showing and `held` down, over the areas in
    /// `order`: moves the cursor and scrolls, and X and Y change `sort`.
    /// Whether to refill the rows: on opening, and on a press.
    #[inline(never)]
    pub fn step(&mut self, held: Buttons, order: &Order, sort: &mut Sort) -> bool {
        let opened = !self.open;
        self.open = true;
        let pressed = self.frame(held);
        let before = *sort;
        if pressed.any(Buttons::X) {
            sort.key = sort.key.next();
        }
        if pressed.any(Buttons::Y) {
            sort.down = !sort.down;
        }
        let dir = self.moves(held, pressed);
        let moved = dir != 0;
        let n = order.len();
        let last = n.saturating_sub(1);
        let (cursor, top) = (self.cursor, self.top);
        // Opening starts at the top: the nearest area, on Nearest.
        let mut rank = match !opened && usize::from(cursor) < n {
            true => order.rank(cursor.into()),
            false => 0,
        };
        let was = rank;
        if moved {
            rank = (rank as i32 + dir).max(0).min(last as i32) as usize;
        }
        self.cursor = order.at(rank).unwrap_or(0) as u16;
        self.top = scroll(rank as u16, self.top, n);
        if pressed.any(Buttons::A) && n > 0 {
            self.checks = Some(View {
                area: self.cursor,
                ..View::default()
            });
            self.again = true;
            return true;
        }
        if !opened && self.cursor != cursor && self.top == top && *sort == before {
            // A move within the rows: their marks now, then the panel.
            self.mark(was as u16, rank as u16);
            self.next = self.next.min(ROWS as u16);
            return self.refill(false);
        }
        let refill = self.refill(opened || self.cursor != cursor || *sort != before);
        // The rows refill in the new order from the next frame, title and
        // all.
        self.again = *sort != before;
        refill
    }

    /// Redraw the marks of ranks `from` and `to`, both in view.
    fn mark(&mut self, from: u16, to: u16) {
        let top = self.checks.map_or(self.top, |v| v.top);
        self.marks = Some([from.saturating_sub(top) as u8, to.saturating_sub(top) as u8]);
    }

    /// A UI frame in the check view, over `shown` checks: moves its
    /// cursor and scrolls, X flips `hide`, B goes back to the areas, the
    /// cursor on the same area. Whether to refill, as [`Self::step`].
    #[inline(never)]
    pub fn step_checks(&mut self, held: Buttons, shown: u16, hide: &mut bool) -> bool {
        let pressed = self.frame(held);
        let Some(mut view) = self.checks else {
            return false;
        };
        if pressed.any(Buttons::B) {
            self.checks = None;
            self.b_out = true;
            self.again = true;
            return true;
        }
        let before = *hide;
        if pressed.any(Buttons::X) {
            *hide = !*hide;
        }
        let dir = self.moves(held, pressed);
        let last = i32::from(shown.saturating_sub(1));
        let (was, top) = (view.cursor, view.top);
        let cursor = (i32::from(was) + dir).max(0).min(last) as u16;
        view.cursor = cursor;
        view.top = scroll(cursor, top, shown.into());
        self.checks = Some(view);
        let scrolled = view.top != top;
        if cursor != was && !scrolled && *hide == before {
            // A move within the rows: their marks alone.
            self.mark(was, cursor);
            return self.refill(false);
        }
        self.refill(cursor != was || *hide != before)
    }

    /// The buttons the page takes from the game: B too in the check view,
    /// and after it until B is let go.
    #[inline(always)]
    pub fn takes(&self) -> Buttons {
        match self.checks.is_some() || self.b_out {
            true => Buttons(TAKEN.0 | Buttons::B.0),
            false => TAKEN,
        }
    }

    /// A frame's input: what was pressed.
    fn frame(&mut self, held: Buttons) -> Buttons {
        self.input.step(held);
        self.frame = self.frame.wrapping_add(1);
        self.b_out &= held.any(Buttons::B);
        self.input.pressed()
    }

    /// Which way the cursor moves this frame: on a press, then repeating
    /// while held.
    fn moves(&mut self, held: Buttons, pressed: Buttons) -> i32 {
        let dir = match (held.any(UP), held.any(DOWN)) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        self.held_for = if dir == 0 {
            0
        } else {
            self.held_for.saturating_add(1)
        };
        let repeat = self.held_for > REPEAT_AFTER
            && (self.held_for - REPEAT_AFTER).is_multiple_of(REPEAT_EVERY);
        match pressed.any(Buttons(UP.0 | DOWN.0)) || repeat {
            true => dir,
            false => 0,
        }
    }

    /// Whether to refill: when `changed`, and after a view change.
    fn refill(&mut self, changed: bool) -> bool {
        let refill = changed || self.again;
        self.again = false;
        if refill {
            self.next = 0;
        }
        refill
    }

    /// Where the fill is, before a frame's step: for [`Self::redraw`].
    pub fn fill_at(&self) -> usize {
        self.next.into()
    }

    /// After a frame's step that began with the fill at `from`, with
    /// `hash` giving the [`fingerprint`] of what the page shows now: a fill
    /// or marks that start now draw it, and every so often, with no fill
    /// under way, one that differs from what was drawn (what Link does)
    /// refills the page. Setting a pane's text blanks it for a frame, so
    /// an idle page sets none. Whether to refill.
    pub fn redraw(&mut self, from: usize, hash: impl FnOnce(&Self) -> u16) -> bool {
        let at = self.fill_at();
        if at < from || at == 0 || self.marks.is_some() {
            self.drawn = hash(self);
            return false;
        }
        if at < FILLS || !self.frame.is_multiple_of(REFILL_EVERY) {
            return false;
        }
        let now = hash(self);
        let refill = now != self.drawn;
        if refill {
            self.drawn = now;
            self.next = 0;
        }
        refill
    }

    /// The row to fill this frame, one a frame from the top after each
    /// refill, then the panel's lines, numbered on from [`ROWS`].
    pub fn next_row(&mut self) -> Option<usize> {
        let row = usize::from(self.next);
        (row < FILLS).then(|| {
            self.next += 1;
            row
        })
    }

    /// The menu closed or left the page.
    pub fn close(&mut self) {
        self.open = false;
        self.held_for = 0;
        self.checks = None;
        self.b_out = false;
        self.overlay = 0;
    }

    /// The area row `row` shows, if any.
    pub fn area(&self, row: usize, order: &Order) -> Option<usize> {
        order.at(usize::from(self.top) + row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line as the game holds it: UTF-8, then its nul.
    fn held(s: &str) -> Vec<u8> {
        s.bytes().chain([0, b'7']).collect()
    }

    #[test]
    fn labels_name_rows_numbers_and_areas() {
        assert_eq!(Cell::Name.pane(3).text(), "ZnxName03");
        assert_eq!(Cell::Total.pane(11).bytes(), b"ZnxTotal11\0");
        assert_eq!(Label::number(0).text(), "0");
        assert_eq!(Label::number(907).text(), "907");
        assert_eq!(Label::area(42).text(), "A42");
        assert_eq!(Label::word(MARK.0.as_bytes()).bytes(), b"Mark\0");
        assert_eq!(Label::new(b"ZnxFoundTooLong", 7, 2).bytes().len(), 16);
    }

    #[test]
    fn data_labels_read_back_what_was_written() {
        let areas = encode_areas(&[3, 0, 4095]);
        let text = held(&areas);
        let mut d = Digits::new(&text);
        assert_eq!(d.areas(), 3);
        assert_eq!(
            [d.count(), d.count(), d.count(), d.count()],
            [Some(3), Some(0), Some(4095), None]
        );

        let mut flags = String::new();
        let key = 0xfedc_ba98_7654_3210;
        encode_check(&mut flags, &[Flag::Bool(0xdead_beef)]);
        encode_check(&mut flags, &[]);
        encode_check(&mut flags, &[Flag::Key(key), Flag::Bool(7)]);
        assert!(!flags.contains(['{', '<', '\u{e}', '\u{f}']));
        let mut seen = vec![];
        let text = held(&flags);
        let mut d = Digits::new(&text);
        let mut done = |set| {
            d.done(|f| {
                seen.push(f);
                f == set
            })
        };
        assert_eq!(done(Flag::Bool(0xdead_beef)), Some(true));
        assert_eq!(done(Flag::Bool(1)), Some(false));
        assert_eq!(done(Flag::Bool(7)), Some(true));
        assert_eq!(done(Flag::Bool(7)), None);
        assert_eq!(
            seen,
            [Flag::Bool(0xdead_beef), Flag::Key(key), Flag::Bool(7)]
        );
    }

    const AZ: Sort = Sort {
        key: Key::Az,
        down: false,
    };

    /// `n` areas A to Z.
    fn az(n: usize) -> Vec<u8> {
        (0..n as u8).collect()
    }

    /// A frame with `held` down over `n` areas A to Z.
    fn step(p: &mut Page, held: Buttons, n: usize) -> bool {
        let keys = az(n);
        let order = Order {
            keys: &keys,
            down: false,
        };
        p.step(held, &order, &mut AZ.clone())
    }

    fn area(p: &Page, row: usize, n: usize) -> Option<usize> {
        let keys = az(n);
        p.area(
            row,
            &Order {
                keys: &keys,
                down: false,
            },
        )
    }

    #[test]
    fn the_cursor_moves_on_a_press_repeats_on_a_hold_and_scrolls() {
        let mut p = Page::default();
        assert!(step(&mut p, Buttons::NONE, 20), "opening refills");
        assert!(!step(&mut p, Buttons::NONE, 20));
        assert!(!step(&mut p, Buttons::D_DOWN, 20), "a mark move");
        assert_eq!(p.cursor, 1);
        // Held: no move until the repeat starts.
        for _ in 0..REPEAT_AFTER - 1 {
            step(&mut p, Buttons::D_DOWN, 20);
        }
        assert_eq!(p.cursor, 1);
        for _ in 0..REPEAT_EVERY * 20 + 1 {
            step(&mut p, Buttons::STICK_DOWN, 20);
        }
        assert_eq!(p.cursor, 19, "stops at the last area");
        assert_eq!(p.top as usize, 20 - ROWS);
        assert_eq!(area(&p, ROWS - 1, 20), Some(19));
        step(&mut p, Buttons::NONE, 20);
        step(&mut p, Buttons::D_UP, 20);
        assert_eq!(p.cursor, 18);
        // Fewer areas than rows: no scroll, and rows past them are empty.
        let mut p = Page::default();
        step(&mut p, Buttons::NONE, 3);
        assert_eq!((p.top, area(&p, 2, 3), area(&p, 3, 3)), (0, Some(2), None));
        // No areas: the cursor stays put.
        let mut p = Page::default();
        step(&mut p, Buttons::D_DOWN, 0);
        assert_eq!(p.cursor, 0);
    }

    #[test]
    fn a_refill_fills_one_row_a_frame_from_the_top() {
        let mut p = Page::default();
        step(&mut p, Buttons::NONE, 20);
        let rows: Vec<_> = core::iter::from_fn(|| p.next_row()).collect();
        assert_eq!(
            rows,
            (0..FILLS).collect::<Vec<_>>(),
            "the rows, then the panel"
        );
        step(&mut p, Buttons::D_DOWN, 20);
        assert_eq!(p.next_row(), Some(ROWS), "a move refills the panel alone");
    }

    #[test]
    fn x_and_y_change_the_sort_and_the_cursor_keeps_its_area() {
        let mut p = Page::default();
        let mut sort = AZ;
        let keys = az(20);
        let up = Order {
            keys: &keys,
            down: false,
        };
        p.step(Buttons::NONE, &up, &mut sort);
        p.step(Buttons::D_DOWN, &up, &mut sort);
        assert_eq!(p.cursor, 1);
        assert!(p.step(Buttons::Y, &up, &mut sort), "a re-sort refills");
        assert!(sort.down);
        // Z to A: area 1 is now second from last, and stays the cursor's,
        // on the bottom row.
        let down = Order {
            keys: &keys,
            down: true,
        };
        p.step(Buttons::NONE, &down, &mut sort);
        assert_eq!((p.cursor, p.top as usize), (1, 20 - 1 - ROWS));
        p.step(Buttons::D_DOWN, &down, &mut sort);
        assert_eq!(p.cursor, 0);
        p.step(Buttons::X, &down, &mut sort);
        assert_eq!(sort.key, Key::Nearest);
    }

    #[test]
    fn a_opens_an_area_s_checks_and_b_goes_back_to_it() {
        let mut p = Page::default();
        step(&mut p, Buttons::NONE, 20);
        step(&mut p, Buttons::D_DOWN, 20);
        assert!(!p.takes().any(Buttons::B), "B closes the menu");
        assert!(step(&mut p, Buttons::A, 20), "the view refills");
        assert_eq!(p.checks.map(|v| v.area), Some(1));
        assert!(p.takes().any(Buttons::B));
        let mut hide = false;
        p.step_checks(Buttons::NONE, 15, &mut hide);
        for _ in 0..20 {
            p.step_checks(Buttons::D_DOWN, 15, &mut hide);
            p.step_checks(Buttons::NONE, 15, &mut hide);
        }
        let view = p.checks.unwrap();
        assert_eq!(
            (view.cursor, view.top as usize),
            (14, 15 - ROWS),
            "stops at the last"
        );
        assert!(p.step_checks(Buttons::X, 15, &mut hide) && hide);
        // Fewer shown once the done ones hide: the cursor comes back up.
        p.step_checks(Buttons::NONE, 4, &mut hide);
        assert_eq!(p.checks.unwrap().cursor, 3);
        assert!(p.step_checks(Buttons::B, 4, &mut hide));
        assert!(p.checks.is_none());
        assert!(
            p.takes().any(Buttons::B),
            "still down: the game mustn't see it"
        );
        step(&mut p, Buttons::B, 20);
        assert!(p.takes().any(Buttons::B));
        step(&mut p, Buttons::NONE, 20);
        assert!(!p.takes().any(Buttons::B));
        assert_eq!(p.cursor, 1, "back on its area");
    }

    #[test]
    fn a_move_within_the_rows_redraws_only_its_marks() {
        let mut p = Page::default();
        step(&mut p, Buttons::NONE, 20);
        while p.next_row().is_some() {}
        step(&mut p, Buttons::D_DOWN, 20);
        assert_eq!(p.marks.take(), Some([0, 1]));
        // Past the last row the rows scroll: a whole refill.
        for _ in 0..ROWS {
            step(&mut p, Buttons::NONE, 20);
            step(&mut p, Buttons::D_DOWN, 20);
        }
        assert_eq!(p.next_row(), Some(0));
        let mut hide = false;
        step(&mut p, Buttons::A, 20);
        p.step_checks(Buttons::NONE, 15, &mut hide);
        while p.next_row().is_some() {}
        p.marks = None;
        p.step_checks(Buttons::D_DOWN, 15, &mut hide);
        assert_eq!(p.marks, Some([0, 1]));
        assert_eq!(p.next_row(), None, "a check view's panel keeps its lines");
    }

    /// A frame with nothing pressed over 20 areas, the page showing what
    /// hashes to `shows`: whether it refills.
    fn idle(p: &mut Page, shows: u16) -> bool {
        let from = p.fill_at();
        let refill = step(p, Buttons::NONE, 20) | p.redraw(from, |_| shows);
        while p.next_row().is_some() {}
        refill
    }

    #[test]
    fn an_idle_page_refills_only_once_what_it_shows_changes() {
        let mut p = Page::default();
        assert!(idle(&mut p, 1), "opening refills");
        for _ in 0..3 * REFILL_EVERY {
            assert!(!idle(&mut p, 1), "nothing changed: no blink");
        }
        // An item arrives with the menu open: refilled by the next look.
        let looks = (0..REFILL_EVERY).filter(|_| idle(&mut p, 2)).count();
        assert_eq!(looks, 1);
        for _ in 0..2 * REFILL_EVERY {
            assert!(!idle(&mut p, 2));
        }
        // A move draws the marks and the panel: what they show is drawn.
        let from = p.fill_at();
        step(&mut p, Buttons::D_DOWN, 20);
        assert!(p.marks.take().is_some());
        assert!(!p.redraw(from, |_| 3));
        while p.next_row().is_some() {}
        for _ in 0..2 * REFILL_EVERY {
            assert!(!idle(&mut p, 3), "no second refill after the move");
        }
    }

    #[test]
    fn a_page_s_hash_follows_every_label() {
        let title = Label::number(1);
        let rows = |found: u32| move |row: usize| [Label::number((row as u32) * found); 5];
        let shows = |found| fingerprint(&title, FILLS, rows(found));
        assert_eq!(shows(1), shows(1));
        assert_ne!(shows(1), shows(2));
        assert_ne!(shows(1), fingerprint(&Label::number(2), FILLS, rows(1)));
        assert_eq!(
            fingerprint(&title, 0, rows(1)),
            fingerprint(&title, 0, rows(2))
        );
    }

    #[test]
    fn a_re_sort_refills_its_title_on_the_next_frame() {
        let mut p = Page::default();
        let mut sort = AZ;
        let keys = az(20);
        let order = Order {
            keys: &keys,
            down: false,
        };
        p.step(Buttons::NONE, &order, &mut sort);
        assert!(p.step(Buttons::X, &order, &mut sort));
        assert!(p.step(Buttons::NONE, &order, &mut sort), "the new title");
    }

    #[test]
    fn opening_starts_on_the_first_area_in_order() {
        let mut p = Page::default();
        let keys = az(20);
        let down = Order {
            keys: &keys,
            down: true,
        };
        p.step(Buttons::NONE, &down, &mut AZ.clone());
        assert_eq!((p.cursor, p.top), (19, 0));
        p.step(Buttons::D_DOWN, &down, &mut AZ.clone());
        p.close();
        p.step(Buttons::NONE, &down, &mut AZ.clone());
        assert_eq!((p.cursor, p.top), (19, 0), "not where it was left");
    }
}
