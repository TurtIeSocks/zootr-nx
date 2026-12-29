//! The memory the hook keeps in the game: the loaded map's chest list, under
//! a lock, the dev mailbox and switches beside it, and the cycled slot's
//! store under a lock of its own.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::Mailbox;
use crate::ground::Ground;
use crate::rescue::Watch;
use crate::ui::Store;

/// An age swap in place under way (`Ask::AgeHere`), one step a frame:
/// all zeros is none. See `game/swap.rs`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swap {
    pub stage: u32,
    /// The age being made: 1 child.
    pub child: u32,
    /// Frames in this stage.
    pub frames: u32,
    /// The mailbox request it answers once done.
    pub asked: u32,
    /// 1 once the new Link never came and the swap went back.
    pub failed: u32,
    pub manager: usize,
    /// Where Link stood, and his 3x3 rotation, for the wake.
    pub position: [f32; 3],
    pub rotation: [f32; 9],
}

/// How many chests a map's list holds.
pub const CHESTS: usize = 64;

/// A loaded chest whose content is a level of a line.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chest {
    pub actor: usize,
    pub holder: usize,
    /// The level it holds, as its drop name in the table. Create is handed
    /// this field's address, so it outlives the call.
    pub name: usize,
    /// The slot in the holder's `Content` entry.
    pub index: u32,
    pub line: u16,
    /// Opened, or failed its check: never recreated again.
    pub done: bool,
}

/// The chests of the loaded map, and the last key copy credited.
#[repr(C)]
pub struct List {
    count: u32,
    needs_refresh: bool,
    /// The spot ([`crate::spots`]) whose take came during an event, plus
    /// one, 0 for none: marked once the event ends, so a step's gate,
    /// which reads the mark, can't take its pickup away under its own get.
    /// In the padding before the chests: the page has no other room.
    pending: u16,
    chests: [Chest; CHESTS],
    credited: Credited,
    /// The name hash of the item an AP notice's popup shows, 0 for none.
    noticed: u32,
    /// Where a no-swim void brings Link back on this map.
    ground: Ground,
    /// The Dream World check whose get is under way: its grants also go to
    /// Link's own pouch.
    dream: DreamGet,
}

/// A Dream World check's get: its once flag (0 for none) and the
/// [`crate::table::fnv`] of the item it gives, whose grant ends it. A
/// pickup's ([`DreamGet::of_pickup`]) keeps its spot in place of both, and
/// its first grant ends it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DreamGet {
    pub flag: u32,
    pub item: u32,
}

impl DreamGet {
    /// Stands for the flag of a pickup's get, whose spot keeps its own.
    const PICKUP: u32 = u32::MAX;

    /// The get of the pickup dropped at spot `i`.
    pub fn of_pickup(i: u32) -> Self {
        Self {
            flag: Self::PICKUP,
            item: i,
        }
    }

    /// The spot of a pickup's get.
    pub fn spot(self) -> Option<u32> {
        (self.flag == Self::PICKUP).then_some(self.item)
    }
}

/// A key copy credited: its name's hash, and whether the pickup window
/// credited it (else the pouch add).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Credited {
    pub name: u32,
    pub picked: bool,
}

impl List {
    pub fn clear(&mut self) {
        self.count = 0;
        self.needs_refresh = false;
        self.ground = Ground::default();
        self.dream = DreamGet::default();
    }

    pub fn ground(&mut self) -> &mut Ground {
        &mut self.ground
    }

    pub fn chests(&mut self) -> &mut [Chest] {
        let (listed, _) = self.chests.split_at_mut((self.count as usize).min(CHESTS));
        listed
    }

    /// Add `chest`, or update it if its actor is listed. A full list skips.
    pub fn made(&mut self, chest: Chest) {
        if let Some(c) = self.chests().iter_mut().find(|c| c.actor == chest.actor) {
            *c = chest;
        } else if let Some(c) = self.chests.get_mut(self.count as usize) {
            *c = chest;
            self.count += 1;
        }
    }

    /// Where `chest`'s actor is in the list, adding it if it isn't listed.
    /// One listed with another holder was remade since, so it starts over.
    /// `None` when the list is full.
    pub fn listed(&mut self, chest: Chest) -> Option<usize> {
        let key = |c: &Chest| (c.actor, c.holder, c.line);
        let at = |l: &mut Self| l.chests().iter().position(|c| key(c) == key(&chest));
        at(self).or_else(|| {
            self.made(chest);
            at(self)
        })
    }

    /// Whether to credit `now`. A chest or gift both adds to the pouch and
    /// opens the pickup window, so each hook sees its get: when the other
    /// hook credited the same name with no event-free frame since (`idle`
    /// clears it), this is that get's other half. A paired credit is
    /// forgotten, so the next get of the same name counts.
    pub fn first_credit(&mut self, now: Credited) -> bool {
        let last = self.credited;
        let pair =
            last != Credited::default() && last.name == now.name && last.picked != now.picked;
        self.credited = if pair { Credited::default() } else { now };
        !pair
    }

    /// A notice is about to show `name`'s popup, which opens the pickup
    /// window though Link gets nothing.
    pub fn notice(&mut self, name: u32) {
        self.noticed = name;
    }

    /// Whether the pickup window on `name` is a notice's popup, which
    /// credits nothing. Each notice excuses one window.
    pub fn noticed(&mut self, name: u32) -> bool {
        let popup = self.noticed != 0 && self.noticed == name;
        if popup {
            self.noticed = 0;
        }
        popup
    }

    pub fn inventory_changed(&mut self) {
        self.needs_refresh = true;
    }

    /// A Dream World check is giving its item. The get lasts until its
    /// item's grant, through the grants before it (a bow's quiver), or
    /// until the next map: a chest's content is set a frame before its get
    /// event starts, so an idle frame can come between. A pickup is granted
    /// within its take, so an idle frame ends its get: a take the pouch has
    /// no room for grants nothing.
    pub fn dream_opened(&mut self, get: DreamGet) {
        self.dream = get;
    }

    /// The Dream World get under way, if any.
    pub fn dream(&self) -> Option<DreamGet> {
        (self.dream.flag != 0).then_some(self.dream)
    }

    /// The Dream World get's item was granted.
    pub fn dream_given(&mut self) {
        self.dream = DreamGet::default();
    }

    /// Forget the last credit and report any grants since the last idle
    /// frame.
    pub fn idle(&mut self) -> bool {
        self.credited = Credited::default();
        if self.dream.spot().is_some() {
            self.dream = DreamGet::default();
        }
        core::mem::take(&mut self.needs_refresh)
    }

    /// Hold spot `i`'s mark until the event ends. Gives back the spot to
    /// mark now: the one held before, or `i` itself past the field's reach.
    pub fn defer(&mut self, i: u32) -> Option<u32> {
        let Some(next) = i.checked_add(1).and_then(|n| u16::try_from(n).ok()) else {
            return Some(i);
        };
        let before = self.due();
        self.pending = next;
        before
    }

    /// The spot held for the event's end, once.
    pub fn due(&mut self) -> Option<u32> {
        let pending = core::mem::take(&mut self.pending);
        (pending != 0).then(|| u32::from(pending) - 1)
    }

    pub fn opened(&mut self, actor: usize) {
        if let Some(c) = self.chests().iter_mut().find(|c| c.actor == actor) {
            c.done = true;
        }
    }
}

/// A value only the UI thread's update reaches, so with no lock: its
/// zeroed memory is its default.
#[repr(C)]
pub struct UiOnly<T>(UnsafeCell<T>);

// SAFETY: only the UI thread reaches the value, through `get`.
unsafe impl<T: Send> Sync for UiOnly<T> {}

impl<T> UiOnly<T> {
    /// # Safety
    /// Only the UI thread's update calls this, and it holds one borrow at
    /// a time.
    #[inline(always)]
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn get(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}

/// A value and its spin lock, as they sit in the game's zeroed memory.
#[repr(C)]
pub struct Locked<T> {
    lock: AtomicU32,
    value: UnsafeCell<T>,
}

// SAFETY: the value is only reached through `with`, under the lock.
unsafe impl<T: Send> Sync for Locked<T> {}

impl<T> Locked<T> {
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        lock(&self.lock);
        // SAFETY: the lock is held.
        let out = f(unsafe { &mut *self.value.get() });
        self.lock.store(0, Ordering::Release);
        out
    }
}

/// Out of line, since every hook takes it and space is short.
#[inline(never)]
fn lock(lock: &AtomicU32) {
    while lock
        .compare_exchange_weak(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}

/// The hook's memory. Chests are made on several threads at once, and the
/// controller is read on other threads than the menu runs on.
#[repr(C)]
pub struct Shared {
    list: Locked<List>,
    pub dev: Mailbox,
    /// The dev switches the app turns on, see [`crate::switches`].
    pub switches: AtomicU32,
    /// Ice traps Link has got and not yet felt, see [`crate::traps`].
    /// Beside the switches, so neither pads to 8 bytes: 1.1.1's list page
    /// has no byte to spare.
    pub traps: AtomicU32,
    pub ui: Locked<Store>,
    /// The system counter when the last trap sprang, or the game last
    /// refused one, 0 before any.
    pub sprung: AtomicU64,
    /// 1 while a trap's sensor is out, until the hook takes it away, see
    /// [`crate::traps::step`].
    pub sensing: AtomicU16,
    /// The dungeon room [`crate::low`] was last worked out in, plus 2, or
    /// 0 since the map loaded.
    pub low: AtomicU16,
    /// 1 while the ice's shells hold child Link's size, see
    /// [`crate::look`].
    pub child_ice: AtomicU16,
    /// Link's life on his last update, in quarter hearts, with One-Hit KO
    /// on: 0 before his first on a map. See [`crate::switches::hurt`].
    pub life: AtomicU16,
    /// The resident actor manager, as the game last made residents with it
    /// (every area load), 0 before.
    pub resident: AtomicUsize,
    pub swap: Locked<Swap>,
    /// A pointer to the name a child's gear is made under in place of the
    /// game's, which the creator reads it through before it returns. Set
    /// before each use: the hook holds no pointers, having no relocations.
    pub gear_name: AtomicUsize,
    /// 1 from the equip request's `IsGet` read answering true for the Power
    /// Bracelet until the bracelet is made, see [`crate::GORON_WORN`]. The
    /// request always makes one after a true answer, before it returns, so
    /// this never reaches the Goron Bracelet's get.
    pub bracelet_forced: AtomicU16,
    /// 1 from Link's take of a fairy the seed didn't give until the pouch
    /// add it runs, see `game/fairy.rs`.
    pub wild_fairy: AtomicU16,
    /// The left stick's clicks, for the app's overlays, see
    /// [`crate::overlay`]. In the 4 bytes [`Self::rescue`]'s alignment
    /// left free: the page has no other room.
    pub stick: AtomicU32,
    /// The black screen rescue's watch.
    pub rescue: Watch,
    /// The buttons taken from the game: by the Randomizer tab's page while
    /// it shows, or by the app's dev panel, marked [`crate::overlay::BY_APP`]
    /// and leased ([`crate::overlay::LEASE`]), while the controller drives
    /// it.
    pub takes: AtomicU32,
    /// The buttons held as the controller last read while any were taken,
    /// the stick's leans among them.
    pub held: AtomicU32,
    /// The Randomizer tab's page, its cursor among what it keeps.
    pub znx: UiOnly<crate::ui::znx::Page>,
}

/// Names where [`Shared`] sits and every place in it the live tools read or
/// write, so an app never touches a game whose hook lays them out another
/// way: 16 bytes off, the switches are the Items page's pointer. A field the
/// tools start using is added here.
#[cfg(not(target_os = "none"))]
pub const LAYOUT: u32 = {
    use core::mem::offset_of;
    const PLACES: &[usize] = &[
        size_of::<Shared>(),
        offset_of!(Shared, dev.asked),
        offset_of!(Shared, dev.taken),
        offset_of!(Shared, dev.answered),
        offset_of!(Shared, dev.outcome),
        offset_of!(Shared, dev.ask),
        offset_of!(Shared, dev.hour),
        offset_of!(Shared, dev.map),
        offset_of!(Shared, dev.spot),
        offset_of!(Shared, dev.arrive),
        offset_of!(Shared, dev.at),
        offset_of!(Shared, dev.facing),
        offset_of!(Shared, dev.link),
        offset_of!(Shared, switches),
        offset_of!(Shared, traps),
        offset_of!(Shared, stick),
        offset_of!(Shared, rescue.armed),
        offset_of!(Shared, rescue.stage),
        offset_of!(Shared, takes),
        offset_of!(Shared, held),
    ];
    let mut bytes = [0; PLACES.len() * 4];
    let mut i = 0;
    while i < bytes.len() {
        bytes[i] = (PLACES[i / 4] >> (i % 4 * 8)) as u8;
        i += 1;
    }
    crate::fnv(&bytes)
};

// SAFETY: the mailbox's plain fields are only read after `asked` is.
unsafe impl Sync for Shared {}

impl Shared {
    pub fn with<T>(&self, f: impl FnOnce(&mut List) -> T) -> T {
        self.list.with(f)
    }

    /// Where chest `i`'s name lives, for create.
    pub fn name_at(&self, i: usize) -> *const usize {
        // SAFETY: an address only, `i` is under `CHESTS`.
        unsafe {
            let chests = &raw const (*self.list.value.get()).chests;
            &raw const (*chests.cast::<Chest>().add(i)).name
        }
    }

    /// The hook's memory as the game starts it.
    #[cfg(test)]
    pub fn zeroed() -> Box<Self> {
        // SAFETY: each field's zero is its default.
        unsafe { Box::new_zeroed().assume_init() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list's size before the waiting take, which must not grow it.
    const LIST_SIZE: usize = 2096;

    fn chest(actor: usize) -> Chest {
        Chest {
            actor,
            ..Chest::default()
        }
    }

    #[test]
    fn a_notice_s_popup_credits_nothing_and_excuses_one_window() {
        let shared = Shared::zeroed();
        shared.with(|l| {
            // An AP give, then its notice: the popup opens the window on
            // the same item after the give's event is over.
            l.notice(7);
            assert!(!l.noticed(8));
            assert!(l.noticed(7));
            // The next window on it is a real get.
            assert!(!l.noticed(7));
        });
    }

    #[test]
    fn a_dream_get_outlasts_idle_frames_until_its_item_or_the_next_map() {
        let shared = Shared::zeroed();
        let get = DreamGet { flag: 9, item: 4 };
        shared.with(|l| {
            assert_eq!(l.dream(), None);
            l.dream_opened(get);
            l.idle();
            assert_eq!(l.dream(), Some(get));
            l.dream_given();
            assert_eq!(l.dream(), None);
            l.dream_opened(get);
            l.clear();
            assert_eq!(l.dream(), None);
        });
    }

    #[test]
    fn a_pickup_s_dream_get_ends_with_its_grant_or_the_next_idle_frame() {
        let shared = Shared::zeroed();
        let get = DreamGet::of_pickup(0);
        assert_eq!(get.spot(), Some(0));
        assert_eq!(DreamGet { flag: 9, item: 4 }.spot(), None);
        shared.with(|l| {
            l.dream_opened(get);
            assert_eq!(l.dream(), Some(get));
            l.idle();
            assert_eq!(l.dream(), None);
        });
    }

    #[test]
    fn one_get_seen_by_both_hooks_credits_once_in_either_order() {
        let shared = Shared::zeroed();
        let add = |name| Credited {
            name,
            picked: false,
        };
        let window = |name| Credited { name, picked: true };
        shared.with(|l| {
            // A chest's get event: the add, then the window.
            assert!(l.first_credit(add(7)));
            assert!(!l.first_credit(window(7)));
            l.idle();
            // The window first, then the add.
            assert!(l.first_credit(window(7)));
            assert!(!l.first_credit(add(7)));
            l.idle();
            // Two pots in a row, the window alone each time.
            assert!(l.first_credit(window(7)));
            l.idle();
            assert!(l.first_credit(window(7)));
            l.idle();
            // A gift with no window, then a pot of the same name, however
            // soon: a frame with no event plays between them.
            assert!(l.first_credit(add(7)));
            l.idle();
            assert!(l.first_credit(window(7)));
            l.idle();
            // Another name between the halves isn't their pair.
            assert!(l.first_credit(add(8)));
            assert!(l.first_credit(window(7)));
        });
    }

    #[test]
    fn chests_are_added_updated_and_opened() {
        let shared = Shared::zeroed();
        shared.with(|l| {
            l.made(chest(1));
            l.made(chest(2));
            l.made(Chest {
                index: 3,
                ..chest(1)
            });
            l.opened(2);
            l.opened(9);
            assert_eq!(
                l.chests(),
                [
                    Chest {
                        index: 3,
                        ..chest(1)
                    },
                    Chest {
                        done: true,
                        ..chest(2)
                    }
                ]
            );
            l.clear();
            assert!(l.chests().is_empty());
        });
    }

    #[test]
    fn a_listed_holder_keeps_its_level_until_its_actor_is_remade() {
        Shared::zeroed().with(|l| {
            let first = chest(1);
            l.made(chest(2));
            assert_eq!(l.listed(first), Some(1));
            l.chests()[1].name = 99;
            assert_eq!(l.listed(first), Some(1));
            assert_eq!(l.chests()[1].name, 99);
            let remade = Chest {
                holder: first.holder + 1,
                ..first
            };
            assert_eq!(l.listed(remade), Some(1));
            assert_eq!(l.chests(), [chest(2), remade]);
        });
    }

    #[test]
    fn a_full_list_skips() {
        let shared = Shared::zeroed();
        shared.with(|l| {
            (0..=CHESTS).for_each(|a| l.made(chest(a + 1)));
            assert_eq!(l.chests().len(), CHESTS);
            assert_eq!(l.chests()[CHESTS - 1].actor, CHESTS);
        });
    }

    #[test]
    fn each_grant_batch_is_reported_once_until_the_map_changes() {
        Shared::zeroed().with(|l| {
            assert!(!l.idle());
            l.inventory_changed();
            l.inventory_changed();
            assert!(l.idle());
            assert!(!l.idle());
            l.inventory_changed();
            l.clear();
            assert!(!l.idle());
        });
    }

    #[test]
    fn a_map_load_forgets_the_safe_ground() {
        use crate::ground::{Frame, Restart};
        let frame = |in_water| Frame {
            in_water,
            standing: true,
            at: [0.0; 3],
            restart: Restart::default(),
        };
        Shared::zeroed().with(|l| {
            l.ground().frame(frame(false));
            l.ground().frame(frame(false));
            assert!(l.ground().frame(frame(true)).is_some());
            l.clear();
            assert_eq!(l.ground().frame(frame(true)), None);
        });
    }

    #[test]
    fn a_take_in_an_event_waits_for_its_end() {
        Shared::zeroed().with(|l| {
            assert_eq!(l.defer(7), None);
            assert_eq!(l.due(), Some(7));
            assert_eq!(l.due(), None);
            // A second take before the end marks the first now.
            l.defer(7);
            assert_eq!(l.defer(9), Some(7));
            // A map load keeps it: the flag is the seed's, not the map's.
            l.clear();
            assert_eq!(l.due(), Some(9));
            // A spot past the padding's reach is marked now, and the one
            // held stays held.
            l.defer(3);
            assert_eq!(l.defer(u32::from(u16::MAX)), Some(u32::from(u16::MAX)));
            assert_eq!(l.due(), Some(3));
        });
    }

    #[test]
    fn the_waiting_take_fits_in_the_lists_padding() {
        assert_eq!(size_of::<List>(), LIST_SIZE);
    }

    #[test]
    fn a_chest_is_32_bytes() {
        assert_eq!(size_of::<Chest>(), 32);
    }
}
