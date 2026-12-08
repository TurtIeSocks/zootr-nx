//! The equipment code's child tests and creation calls, rewritten so a
//! child wears the boots and tunics in a seed with [`crate::CHILD_GEAR`].

use super::{Childhood, OFFSETS, bracelet, func, main, name, shared, table};

/// The equipment menu's test of whether the cell named by its second
/// argument is worn.
type WornTest = unsafe extern "C" fn(usize, *const *const u8) -> bool;

/// The equipment slots' child test, at both of its gates (the equip
/// request and the actor it makes), each with the slot in `w20`: whether
/// Link counts as a child for `slot`. Not for the boots in a seed with
/// [`crate::CHILD_GEAR`], so they're made on him. Otherwise the game's own
/// answer, as it gave it.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gear_child(link: usize, slot: u32) -> bool {
    if table().is_some_and(|(_, table)| crate::gear_through(slot, table.flags)) {
        return false;
    }
    unsafe {
        let child: Childhood = func(main(), OFFSETS.funcs.childhood);
        child(link)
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
/// ([`crate::child_armor`]) instead: every way the game puts armor on him
/// (the menu, the equip refresh, a map load, the menu's Link) goes through
/// one of these calls.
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
        if let Some(name) = bracelet::worn(main, worn) {
            return Created { name, create };
        }
        let renamed = table().and_then(|(_, table)| {
            let at = crate::child_armor(worn, table.flags)?;
            let link = *((params + PARAMS_OWNER) as *const usize);
            let child: Childhood = func(main, OFFSETS.funcs.childhood);
            (link != 0 && child(link)).then_some(at)
        });
        let Some(at) = renamed else {
            return Created { name, create };
        };
        let cell = &shared(main).child_armor[at];
        cell.store(
            crate::CHILD_ARMOR[at].name().as_ptr() as usize,
            core::sync::atomic::Ordering::Relaxed,
        );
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
