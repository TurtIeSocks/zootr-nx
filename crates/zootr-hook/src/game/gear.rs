//! The equipment code's child tests and creation calls, rewritten so a
//! child wears the boots and tunics in a seed with [`crate::CHILD_GEAR`], and
//! the gauntlets he lifts with.

use core::sync::atomic::Ordering::Relaxed;

use super::chests::owned;
use super::{Childhood, OFFSETS, bracelet, func, main, name, shared, table};
use crate::{CHILD_GOLDEN, CHILD_SILVER, Gauntlets, HANDS_SLOT, Table};

/// The equipment menu's test of whether the cell named by its second
/// argument is worn.
type WornTest = unsafe extern "C" fn(usize, *const *const u8) -> bool;

/// The equipment slots' child test, at both of its gates (the equip
/// request and the actor it makes), each with the slot in `w20`: whether
/// Link counts as a child for `slot`. Not for the boots in a seed with
/// [`crate::CHILD_GEAR`], nor for the hands of a child who lifts with
/// gauntlets, so they're made on him. Otherwise the game's own answer, as
/// it gave it.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_child(link: usize, slot: u32) -> bool {
    let through = table().is_some_and(|(main, table)| {
        crate::gear_through(slot, table.flags)
            || slot == HANDS_SLOT && unsafe { gauntlets(main, &table, None) }.is_some()
    });
    if through {
        return false;
    }
    unsafe {
        let child: Childhood = func(main(), OFFSETS.funcs.childhood);
        child(link)
    }
}

/// The worn name of `gauntlets`, in the game's own code.
fn gauntlets_name(main: usize, gauntlets: Gauntlets) -> *const u8 {
    let at = match gauntlets {
        Gauntlets::Silver => OFFSETS.funcs.gauntlets_silver,
        Gauntlets::Golden => OFFSETS.funcs.gauntlets_golden,
    };
    (main + at as usize) as *const u8
}

/// The worn name of the gauntlets a child wears, `None` for bare hands:
/// [`crate::child_gauntlets`] of the ones in Link's pouch, and of the pair
/// `asked` for, which the game puts on him before his pouch counts it.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn gauntlets(main: usize, table: &Table, asked: Option<&[u8]>) -> Option<*const u8> {
    if table.flags & (CHILD_SILVER | CHILD_GOLDEN) == 0 {
        return None;
    }
    unsafe {
        let owns = owned(main, table.offsets)?;
        let worn = crate::child_gauntlets(table.flags, |g| {
            let pair = name(gauntlets_name(main, g));
            pair.is_some_and(|pair| asked == Some(pair) || owns(pair))
        })?;
        Some(gauntlets_name(main, worn))
    }
}

/// What a creation call made on Link's equipment goes on with: where the
/// actor's name is read from, and the creator.
#[repr(C)]
pub struct Created {
    name: *const *const u8,
    create: usize,
}

/// Where an actor's creation params keep its owner: Link, for his
/// equipment.
const PARAMS_OWNER: usize = 0x70;

/// The equipment code hands an actor's name (`name`, read through) and its
/// creation params to the game's creator. For a child's tunic in a seed
/// with [`crate::CHILD_GEAR`], the name read is the seed's armor for him
/// ([`crate::child_armor`]) instead, and for his gauntlets the pair he lifts
/// as: every way the game puts armor on him (the menu, the equip refresh, a
/// map load, the menu's Link) goes through one of these calls.
///
/// # Safety
/// Only the game calls this, from a rewritten creation call, with `name`
/// pointing at a name and `params` at its creation params.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_create(name: *const *const u8, params: usize) -> Created {
    unsafe {
        let main = main();
        let create = main + OFFSETS.funcs.make_actor as usize;
        let worn = core::ffi::CStr::from_ptr((*name).cast()).to_bytes();
        let renamed = bracelet::worn(main, worn).or_else(|| {
            let (_, table) = table()?;
            let armor = crate::child_armor(worn, table.flags);
            let hands = [Gauntlets::Silver, Gauntlets::Golden]
                .iter()
                .any(|&g| self::name(gauntlets_name(main, g)) == Some(worn));
            if armor.is_none() && !hands {
                return None;
            }
            let link = *((params + PARAMS_OWNER) as *const usize);
            let child: Childhood = func(main, OFFSETS.funcs.childhood);
            if link == 0 || !child(link) {
                return None;
            }
            match armor {
                Some(at) => Some(crate::CHILD_ARMOR[at].name().as_ptr().cast()),
                None => gauntlets(main, &table, Some(worn)),
            }
        });
        let Some(renamed) = renamed else {
            return Created { name, create };
        };
        let cell = &shared(main).gear_name;
        cell.store(renamed as usize, Relaxed);
        Created {
            name: cell.as_ptr().cast(),
            create,
        }
    }
}

/// The D-pad's boots icon reads whether Link is a child from the HUD
/// status (`child`), and hides itself for one. Not in a seed with
/// [`crate::CHILD_GEAR`], where he wears them. Without a table, the
/// game's own answer.
#[unsafe(no_mangle)]
extern "C" fn gear_hud(child: bool) -> bool {
    match table() {
        Some((_, table)) => crate::hud_child(child, table.flags),
        None => child,
    }
}

/// The equip of a pair of gauntlets, which notes them as worn at either
/// age, then stops for a child (`child`, the HUD status's byte) before it
/// asks for them to be made. Not where he lifts with either pair:
/// [`gear_child`] picks what he wears. Without a table, the game's own
/// answer.
#[unsafe(no_mangle)]
extern "C" fn gear_hands(child: bool) -> bool {
    child && flags() & (CHILD_SILVER | CHILD_GOLDEN) == 0
}

/// The pause menu tests a cell's pouch category (`category`) for the
/// armor it greys out for a child (`child`, the HUD status's byte):
/// [`crate::menu_category`]. Without a table, the game's own test.
#[unsafe(no_mangle)]
extern "C" fn gear_menu(child: bool, category: u32) -> u32 {
    crate::menu_category(child, category, flags())
}

/// The equipment menu asks whether every Kokiri Tunic cell shows as worn
/// rather than testing each cell, for no armor worn (`empty`) and the
/// game's child answer: [`crate::every_kokiri_worn`].
#[unsafe(no_mangle)]
extern "C" fn gear_worn(empty: bool, child: bool) -> bool {
    crate::every_kokiri_worn(empty, child, flags())
}

/// The equipment menu tests whether the cell named `cell` is worn: the
/// game's test, or [`crate::kokiri_worn`] with `worn` the armor slot's
/// name.
///
/// # Safety
/// Only the game calls this, from the rewritten call, with `cell` and
/// `worn` pointing at names.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_mark(menu: usize, cell: *const *const u8, worn: *const u8) -> bool {
    unsafe {
        let test: WornTest = func(main(), OFFSETS.funcs.worn);
        if test(menu, cell) {
            return true;
        }
        let (Some(cell), Some(worn)) = (name(*cell), name(worn)) else {
            return false;
        };
        crate::kokiri_worn(cell, worn, flags())
    }
}

/// The table's flags, none without a table.
#[inline(always)]
fn flags() -> u32 {
    table().map_or(0, |(_, table)| table.flags)
}
