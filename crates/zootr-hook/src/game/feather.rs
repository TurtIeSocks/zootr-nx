//! The Progressive Feather: with jumping shuffled
//! ([`crate::SHUFFLED_JUMP`]), Link doesn't jump, side hop, flip back or
//! jump attack while in play until he wears a feather, and Roc's jumps
//! again in midair. The game's own checks say no, after it maps the
//! buttons, so its Swap Jump Controls option and any key bound to the jump
//! are refused alike. A vine's hop has a check of its own and stays. Out
//! of play (an event) the checks answer as ever.
//!
//! The game has no slot for a feather, so which one he wears is a value of
//! ours ([`crate::saved::FEATHER_WORN`]): the Equipment page's press and
//! worn test come here for one, and each of Link's updates puts the actor
//! that shows it on his cap.

use super::chests::progression_owned;
use super::{actor_name, dev, gamedata, main, name, returned, table};
use crate::build::Name;
use crate::feather::{CAP_SLOT, FLIP, Feather, FeatherWorn, Slots, is_child};
use crate::layout::At;
use crate::layout::actor::{
    Actions, Actor, Components, Controller, EquipmentUser, Hop, HopMoves, Player, PlayerComponent,
};
use crate::layout::menu::PouchMenu;
use crate::saved::FEATHER_WORN;
use crate::{OFFSETS, Offsets, SHUFFLED_JUMP, Table};

/// How high the second jump goes, in metres: as high as his first.
const HEIGHT: f32 = 0.7;

/// The feather Link wears, `None` before the game is up.
///
/// # Safety
/// The offsets are this build's.
unsafe fn worn(main: usize, o: &Offsets) -> Option<FeatherWorn> {
    unsafe {
        let saved = gamedata::get_int(dev::single(main, o.gamedata)?, FEATHER_WORN)?;
        let owns = progression_owned(main, o)?;
        Some(FeatherWorn::new(saved, |f| owns(f.item().to_bytes())))
    }
}

/// Called with the game's answer to whether Link may jump, side hop, flip
/// back or jump attack now (1 yes, 0 no), and Link: no while the seed
/// shuffles jumping and he's in play without a feather on, else the game's
/// answer. A game not up to say keeps its answer.
///
/// # Safety
/// Only the game calls this, from the hooked checks' entries.
#[unsafe(no_mangle)]
unsafe extern "C" fn feather_move(answer: u64, _player: usize) -> u64 {
    if answer & 1 == 0 {
        return answer;
    }
    let Some((main, table)) = table() else {
        return answer;
    };
    let o = table.offsets;
    let grounded = table.flags & SHUFFLED_JUMP != 0
        && unsafe { dev::playing(main, o) } == Some(false)
        && unsafe { worn(main, o) }.is_some_and(|worn| worn.stage().is_none());
    if grounded { 0 } else { answer }
}

/// The feather a menu cell named `cell` shows, and the ones Link has, in a
/// seed that shuffles jumping.
///
/// # Safety
/// `cell` points at a name.
unsafe fn in_cell(cell: Name) -> Option<(usize, &'static Offsets, Feather, FeatherWorn)> {
    let (main, table) = table()?;
    if table.flags & SHUFFLED_JUMP == 0 {
        return None;
    }
    let o = table.offsets;
    let shown = Feather::of(unsafe { name(*cell) }?)?;
    Some((main, o, shown, unsafe { worn(main, o) }?))
}

/// Called in place of the Equipment page's equip of the cell Link pressed
/// A on, with its arguments: a feather goes on his cap, or comes off it.
///
/// # Safety
/// Only the game calls this, from the rewritten call site.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cell_equip(menu: At<PouchMenu>, cell: Name, a: u32, b: u32) {
    unsafe {
        let Some((main, o, shown, worn)) = in_cell(cell) else {
            return returned(OFFSETS.funcs.equip.of(self::main())(menu, cell, a, b));
        };
        if let Some(gd) = dev::single(main, o.gamedata) {
            gamedata::set_int(gd, FEATHER_WORN, worn.toggled(shown));
        }
    }
}

/// Whether Link wears the feather a menu cell named `cell` shows, `None`
/// for a cell that shows none.
///
/// # Safety
/// `cell` points at a name.
pub(super) unsafe fn on_cap(cell: Name) -> Option<bool> {
    let (_, _, shown, worn) = unsafe { in_cell(cell) }?;
    Some(worn.stage() == Some(shown))
}

/// Called in place of the game's test of whether Link wears what a cell
/// shows, with its arguments, and by the hook's own drawing of one.
///
/// # Safety
/// `menu` is the pause menu's manager, and `cell` points at a name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cell_worn(menu: At<PouchMenu>, cell: Name) -> bool {
    unsafe {
        match on_cap(cell) {
            Some(worn) => worn,
            None => returned(OFFSETS.funcs.worn.of(main())(menu, cell)),
        }
    }
}

/// Each frame of each actor's: Link, in the world or the pause menu, puts
/// the feather he wears on his cap, and jumps in midair with Roc's. The
/// feather he took off or swapped goes on its own next update.
///
/// # Safety
/// `actor` is the actor whose update the hook is in, and the table's
/// offsets are this build's.
pub(super) unsafe fn update(main: usize, table: &Table, actor: At<Actor>) -> Option<()> {
    if table.flags & SHUFFLED_JUMP == 0 {
        return None;
    }
    let o = table.offsets;
    unsafe {
        let name = actor_name(actor)?;
        if Feather::ALL.into_iter().any(|f| f.is_on_cap(name)) {
            let stage = worn(main, o)?.stage();
            if !stage.is_some_and(|f| f.is_on_cap(name)) {
                OFFSETS.funcs.delete_actor.of(main)(actor, 0);
            }
            return None;
        }
        let child = is_child(name)?;
        let user = actor.part(Components::EQUIPMENT_USER)?;
        let stage = worn(main, o)?.stage();
        wear(main, user, stage, child);
        if stage == Some(Feather::Rocs) {
            air_jump(main, o, user, actor)?;
        }
    }
    Some(())
}

/// Puts `stage` on the cap of the Link `user` is of, if it isn't there.
///
/// # Safety
/// `user` is a live Link's.
unsafe fn wear(main: usize, user: At<EquipmentUser>, stage: Option<Feather>, child: bool) {
    unsafe {
        let slots = || Slots(user.get(EquipmentUser::ON));
        if !slots().is_behind(stage) {
            return;
        }
        if let Some(stage) = stage {
            let piece = stage.on_cap(child).get().as_ptr().cast();
            OFFSETS.funcs.put_on.of(main)(user, CAP_SLOT, &piece, 0, 1);
        }
        user.set(EquipmentUser::ON, slots().showing(stage).0);
    }
}

/// Launches Link again on a fresh press of the jump in midair, as his
/// jump does: its height, its launch and its clip.
///
/// # Safety
/// As [`update`]'s, with `user` one of `actor`'s parts.
unsafe fn air_jump(
    main: usize,
    o: &Offsets,
    user: At<EquipmentUser>,
    actor: At<Actor>,
) -> Option<()> {
    unsafe {
        let verb = dev::player(main, o, actor)?.get(Player::VERB);
        let link = actor.part(Components::PLAYER)?;
        let actions = link.to(PlayerComponent::ACTIONS)?;
        let pressed =
            actions.get(Actions::PRESSED) & 1 != 0 && dev::playing(main, o) == Some(false);
        let (slots, jumps) = Slots(user.get(EquipmentUser::ON)).air_jump(verb, pressed);
        user.set(EquipmentUser::ON, slots.0);
        if jumps {
            let hop = dev::controller(main, o, actor)?.to(Controller::HOP)?;
            hop.set(Hop::HEIGHT, HEIGHT);
            hop.to(Hop::VTABLE)?.get(HopMoves::LAUNCH)(hop, 1);
            OFFSETS.funcs.play_clip.of(main)(link, 0, &FLIP.as_ptr().cast(), 15, 0);
        }
    }
    Some(())
}
