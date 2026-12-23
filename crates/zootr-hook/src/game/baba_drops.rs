//! The drop selector's hook: a Deku Baba drops no nuts or sticks while
//! their bag is shuffled and not found.

use super::{dev, name, refill, table};
use crate::fnv;
use crate::layout::At;
use crate::layout::actor::{Actor, DropRequest};

/// Skip selecting a Baba's drop until Link owns the bag for that drop. The
/// selector fills an initially empty result list, and an empty one tells
/// the caller there is nothing to spawn.
#[unsafe(no_mangle)]
unsafe extern "C" fn skip_baba_drop(
    _drop: usize,
    _result: usize,
    request: At<DropRequest>,
) -> bool {
    use crate::layout::data::{STRING64, String64};
    use crate::switches::{NUT_BAG_SLOT, STICK_BAG_SLOT};
    use crate::{SHUFFLED_NUT_BAG, SHUFFLED_STICK_BAG};

    let Some((main, table)) = table() else {
        return false;
    };
    if table.flags & (SHUFFLED_NUT_BAG | SHUFFLED_STICK_BAG) == 0 {
        return false;
    }
    unsafe {
        let actor_name = (request.to(DropRequest::SOURCE))
            .and_then(|actor| actor.to(Actor::NAME))
            .and_then(|text| name(text.chars()));
        let Some(actor_name) = actor_name else {
            return false;
        };
        let (setting, slot) = match fnv(actor_name) {
            // The regular and withered Babas drop nuts.
            0x208b_3e77 | 0xd481_41a6 => (SHUFFLED_NUT_BAG, NUT_BAG_SLOT),
            // Their severed stems drop sticks.
            0x0dda_1148 | 0xa762_b831 => (SHUFFLED_STICK_BAG, STICK_BAG_SLOT),
            _ => return false,
        };
        table.flags & setting != 0
            && dev::single(main, table.offsets.gamedata)
                .and_then(|gd| refill::entry(gd, STRING64, slot))
                .is_some_and(|bag| bag.get(String64::FIRST) == 0)
    }
}
