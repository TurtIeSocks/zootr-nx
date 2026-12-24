//! What Link nocks, what the draw's guide says and what an empty bow says:
//! the drawn bow's own projectile. The game nocks the one Link's
//! `ArrowActorName` names, read once at load, and picks the guide and the
//! empty message by his age, so a child Bow (items for both ages) would
//! fire seeds, say "Shoot Seed" and say it has no seeds. Each bow's
//! `BowParam.ShootableActor` already names its own Link's projectile, so
//! vanilla play nocks and says what it always did.

use crate::build::Fixed;
use crate::layout::At;
use crate::layout::actor::{Actor, AiActor, Components, EquipmentUser, Node, PlayerComponent};
use crate::{DEKU_SEED, OFFSETS};

/// The empty bow's messages, which the out of ammo handler raises in
/// [`PlayerComponent::FLAGS`].
const NO_ARROWS: u32 = 1 << 27;
const NO_SEEDS: u32 = 1 << 29;

/// The drawn bow's projectile, as a name hash, the way the release at
/// `0x2e007c0` names it. None with no bow drawn, or one naming none.
///
/// # Safety
/// `user` is Link's EquipmentUser component.
unsafe fn projectile(main: usize, user: At<EquipmentUser>) -> Option<u32> {
    unsafe {
        let f = OFFSETS.funcs;
        let bow = f.drawn_bow.of(main)(user);
        if bow.is_null() {
            return None;
        }
        let name = f.shootable.of(main)(&bow);
        let mut fixed = Fixed {
            text: core::ptr::null_mut(),
            capacity: Fixed::ROOM as i32,
            buffer: [0; Fixed::ROOM],
        };
        fixed.text = fixed.buffer.as_mut_ptr();
        f.name_copy.of(main)(&mut fixed, name);
        fixed.buffer[Fixed::ROOM - 1] = 0;
        if *fixed.text == 0 {
            return None;
        }
        Some(f.hash.of(main)(fixed.text, 0))
    }
}

/// Link is about to nock with `user`, his EquipmentUser component: set
/// his projectile to the drawn bow's. No bow drawn, or one naming none
/// (the Hookshot), leaves it.
///
/// # Safety
/// `user` is Link's EquipmentUser component, as the nock gets it.
pub unsafe fn nocked(main: usize, user: At<EquipmentUser>) {
    unsafe {
        if let Some(hash) = projectile(main, user) {
            user.set(EquipmentUser::PROJECTILE, hash);
        }
    }
}

/// Whether the bow Link (his actor) has drawn shoots Deku Seeds. None with
/// no bow drawn.
///
/// # Safety
/// `link` is Link's actor.
pub unsafe fn shoots_seeds(main: usize, link: At<Actor>) -> Option<bool> {
    unsafe {
        let user = link.part(Components::EQUIPMENT_USER)?;
        projectile(main, user).map(|hash| hash == DEKU_SEED)
    }
}

/// The Bow node `node` found no ammo and raised the empty message its age
/// picks: raise the one the drawn bow's projectile picks instead.
///
/// # Safety
/// `node` is the Bow node, as the out of ammo handler gets it.
pub unsafe fn emptied(main: usize, node: At<Node>) {
    unsafe {
        let Some((user, player)) = parts_of(node) else {
            return;
        };
        let flags = player.get(PlayerComponent::FLAGS);
        if flags & (NO_ARROWS | NO_SEEDS) == 0 {
            return;
        }
        let Some(hash) = projectile(main, user) else {
            return;
        };
        let says = if hash == DEKU_SEED {
            NO_SEEDS
        } else {
            NO_ARROWS
        };
        let flags = player.get(PlayerComponent::FLAGS) & !(NO_ARROWS | NO_SEEDS) | says;
        player.set(PlayerComponent::FLAGS, flags);
    }
}

/// Link's EquipmentUser and player components, from the Bow node `node`.
/// None if any pointer on the way is null.
///
/// # Safety
/// `node` is null or the Bow node.
unsafe fn parts_of(node: At<Node>) -> Option<(At<EquipmentUser>, At<PlayerComponent>)> {
    unsafe {
        let link = node.actor()?.to(AiActor::ACTOR)?;
        let parts = link.to(Actor::COMPONENTS)?;
        Some((
            parts.to(Components::EQUIPMENT_USER)?,
            parts.to(Components::PLAYER)?,
        ))
    }
}
