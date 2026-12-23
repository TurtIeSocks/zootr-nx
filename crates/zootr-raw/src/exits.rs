//! The boxes that take Link to another map when he walks in, each as it's
//! placed. A wide way out is several of them.

use ounce_formats::{Byml, Fields};

use crate::key::{Key, hash};
use crate::placement::{DYNAMIC, GYAML, LABEL, str_field};
use crate::pose::{Pose, pose_of};
use crate::presence::{Presence, presence_of};

/// The actor such a box is, by its name's hash.
const ACTOR: u64 = 0x94a2_be4e_e491_17d6;
/// The map a child goes to.
const CHILD: Key = Key(0x65dc_0c49_f80c_11fa);
/// The map an adult goes to.
const ADULT: Key = Key(0x68a7_5055_1605_8214);
/// The arrival point he lands on there.
const START: Key = Key(0xc64b_abd8_b47a_167d);

/// One box, and where it leads. It names both ages' maps, whichever age's map
/// it stands in, or neither (two of the game's boxes).
#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    pub name: Option<String>,
    pub pose: Pose,
    pub child: Option<String>,
    pub adult: Option<String>,
    pub start: Option<String>,
    pub presence: Option<Presence>,
}

/// The box `actor` is, or `None` for any other placement.
pub fn trigger_of(actor: &Byml) -> Option<Trigger> {
    if hash(str_field(actor, GYAML)?) != ACTOR {
        return None;
    }
    let params = actor.look(DYNAMIC)?;
    let text = |key: Key| Some(key.of(params)?.as_string().ok()?.to_string());
    Some(Trigger {
        name: str_field(actor, LABEL).map(str::to_owned),
        pose: pose_of(actor),
        child: text(CHILD),
        adult: text(ADULT),
        start: text(START),
        presence: presence_of(actor),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_actor_is_no_way_out_though_it_names_a_place() {
        let mut actor = Byml::from_iter([(GYAML, Byml::String("FakeSign".into()))]);
        assert_eq!(trigger_of(&actor), None);
        let params = Byml::from_iter([("FakeMap", Byml::String("FakeHill".into()))]);
        actor.as_mut_map().unwrap().insert(DYNAMIC.into(), params);
        assert_eq!(trigger_of(&actor), None);
    }
}
