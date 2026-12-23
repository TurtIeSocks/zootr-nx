//! The Power Bracelet: with lifting shuffled ([`crate::SHUFFLED_LIFT`]),
//! Link lifts nothing until he owns it, a bag bomb aside, and a child
//! wears it on his wrist as he wears the Goron Bracelet. A child who lifts
//! with the Golden Gauntlets alone ([`crate::CHILD_GOLDEN`]) gets nothing
//! from the Silver.

use core::sync::atomic::Ordering::Relaxed;

use super::chests::owned;
use super::{Childhood, func, main, name, shared, table};
use crate::layout::At;
use crate::layout::actor::{Actor, Component};
use crate::{CHILD_GOLDEN, CHILD_SILVER, GORON_WORN, OFFSETS, SHUFFLED_LIFT, fnv};

/// The Power Bracelet's pouch name. The strength line's higher levels
/// raise the game's grade above `None` themselves.
const POWER_BRACELET: &[u8] = b"Item_Rando_PowerBracelet\0";

/// The Goron Bracelet's lift grade and the Silver Gauntlets'.
const LOW: i32 = 1;
const MIDDLE: i32 = 2;

/// Called with Link's lift grade as the game works it out (`None` 0 to
/// `High` 3), and the lifter, his component: the grade he lifts with. In a
/// seed with [`CHILD_GOLDEN`] alone, a child's Silver Gauntlets lift no more
/// than the Goron Bracelet, as in the vanilla game. In a seed with
/// [`SHUFFLED_LIFT`], a grade of `None` without the Power Bracelet
/// is -1, below every liftable, so he lifts nothing: the game plays its
/// own failed lift. Otherwise the game's own answer.
///
/// # Safety
/// Only the game calls this, from the hooked getter's entry.
#[unsafe(no_mangle)]
unsafe extern "C" fn lift_grade(grade: i32, lifter: At<Component>) -> i32 {
    let Some((main, table)) = table() else {
        return grade;
    };
    if grade == MIDDLE && table.flags & (CHILD_GOLDEN | CHILD_SILVER) == CHILD_GOLDEN {
        // SAFETY: a component leads to its actor, and this one's is Link.
        let child = unsafe {
            let child: Childhood = func(main, OFFSETS.funcs.childhood);
            lifter
                .to(Component::ACTOR)
                .is_some_and(|link| child(link.0))
        };
        return if child { LOW } else { grade };
    }
    if grade != 0 || table.flags & SHUFFLED_LIFT == 0 {
        return grade;
    }
    match unsafe { owned(main, table.offsets) } {
        Some(owns) if !owns(POWER_BRACELET) => -1,
        _ => grade,
    }
}

/// A bag bomb's name: the bomb Link draws from his bag, which Ship lets
/// him lift without the Power Bracelet.
const BAG_BOMB: u32 = 0x5ef3_1893;

/// The target grade read: a pointer to the liftable's component, its
/// grade.
type Grade = unsafe extern "C" fn(*const usize) -> i32;

/// Called in place of the can-lift checks' read of the target's grade
/// (both checks, each comparing it with Link's), with its argument. In a
/// seed with [`SHUFFLED_LIFT`] a bag bomb answers -1, the grade
/// [`lift_grade`] gives Link without the bracelet, so he lifts it as Ship
/// lets him. A bomb flower keeps its grade and still asks the Goron
/// Bracelet. Every other target answers the game's own grade.
///
/// # Safety
/// Only the game calls this, from the rewritten call sites, with
/// `component` pointing at the target's liftable component.
#[unsafe(no_mangle)]
unsafe extern "C" fn lift_target(component: *const At<Component>) -> i32 {
    unsafe {
        let grade: Grade = func(main(), OFFSETS.funcs.lift_target);
        let grade = grade(component.cast());
        let shuffled = table().is_some_and(|(_, t)| t.flags & SHUFFLED_LIFT != 0);
        let bomb = ((*component).to(Component::ACTOR))
            .and_then(|actor| actor.to(Actor::NAME))
            .and_then(|n| name(n.chars()))
            .is_some_and(|n| fnv(n) == BAG_BOMB);
        if shuffled && bomb { -1 } else { grade }
    }
}

/// Whether Link owns the Power Bracelet in a seed with lifting shuffled.
///
/// # Safety
/// The table's offsets are this build's.
unsafe fn owns_bracelet(main: usize, table: &crate::Table) -> bool {
    table.flags & SHUFFLED_LIFT != 0
        && unsafe { owned(main, table.offsets) }.is_some_and(|owns| owns(POWER_BRACELET))
}

/// A struct member's Bool read: the GameData manager, where the answer
/// goes, the struct and the member's hash.
type MemberBool = unsafe extern "C" fn(usize, *mut u8, usize, u32) -> u64;

/// Called in place of the equip request's read of whether Link has the
/// Goron Bracelet (`IsGet`'s child gauntlet member), before it puts the
/// bracelet on a child's wrist, with its arguments. Owning the Power
/// Bracelet answers true as well, so it comes back with him after an age
/// switch or a load, and [`worn`] makes that one in the Goron Bracelet's
/// place. Only then: the Goron Bracelet's get makes it without this read.
///
/// # Safety
/// Only the game calls this, from the rewritten call site, with `out`
/// pointing at the Bool it reads into.
#[unsafe(no_mangle)]
unsafe extern "C" fn bracelet_worn(gd: usize, out: *mut u8, member: usize, hash: u32) -> u64 {
    unsafe {
        let main = main();
        let read: MemberBool = func(main, OFFSETS.funcs.member_bool);
        let got = read(gd, out, member, hash);
        let forced = *out & 1 == 0 && table().is_some_and(|(_, t)| owns_bracelet(main, &t));
        if forced {
            *out = 1;
        }
        shared(main)
            .bracelet_forced
            .store(u32::from(forced), Relaxed);
        got
    }
}

/// The name a child's bracelet is made under in place of `worn`, through
/// [`super::gear_create`]: the Power Bracelet's for the Goron Bracelet
/// right after [`bracelet_worn`] said he had it for the Power Bracelet.
/// `None` keeps the game's.
///
/// # Safety
/// Only the creator calls this, in the game's thread.
pub(super) unsafe fn worn(main: usize, worn: &[u8]) -> Option<*const u8> {
    let forced = fnv(worn) == GORON_WORN && shared(main).bracelet_forced.swap(0, Relaxed) != 0;
    forced.then_some(POWER_BRACELET.as_ptr())
}
