//! Safe ground for the Bronze Scale's void. The game brings Link back
//! from a void to its restart point, which follows him on any ground and
//! while he swims, so a void out of the water would bring him back into
//! it. The hook keeps the restart point from the frames he stands clear
//! of water, and puts it back while he's in the water.

/// A restart point: where Link comes back, and his yaw.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Restart {
    pub at: [f32; 3],
    pub yaw: f32,
}

/// The last restart point kept clear of water on the loaded map, and the
/// one seen last frame. Zeroed memory, and a map load, keep and have seen
/// none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    kept: bool,
    seen: bool,
    restart: Restart,
    last: Restart,
}

impl Ground {
    /// A frame of Link's without a scale, `in_water` or not, with the
    /// game's `restart` point. Only ground moves it clear of water: in the
    /// air (an arrival over a river, a jump) it stays where it was, so
    /// it's kept only once it moves while he's clear. In the water, the
    /// kept one to put back as the restart point before a void. None kept
    /// (a wet arrival) means no void until he has swum to shore.
    pub fn frame(&mut self, in_water: bool, restart: Restart) -> Option<Restart> {
        if !in_water && self.seen && restart != self.last {
            self.kept = true;
            self.restart = restart;
        }
        let back = (in_water && self.kept).then_some(self.restart);
        self.seen = true;
        self.last = back.unwrap_or(restart);
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Restart {
        Restart {
            at: [x, 0.0, 0.0],
            yaw: x / 10.0,
        }
    }

    #[test]
    fn a_wet_arrival_voids_only_once_link_has_stood_clear_of_water() {
        let mut ground = Ground::default();
        // Arrived swimming: the restart point is the water itself.
        assert_eq!(ground.frame(true, at(1.0)), None);
        // He swims to shore and stands on it.
        assert_eq!(ground.frame(false, at(2.0)), None);
        // Back in, the void brings him to that shore.
        assert_eq!(ground.frame(true, at(3.0)), Some(at(2.0)));
    }

    #[test]
    fn walking_in_keeps_the_last_dry_step_not_the_wet_slope() {
        let mut ground = Ground::default();
        ground.frame(false, at(1.0));
        ground.frame(false, at(2.0));
        // Wading on the slope: the game's restart point follows him in.
        assert_eq!(ground.frame(true, at(3.0)), Some(at(2.0)));
        assert_eq!(ground.frame(true, at(4.0)), Some(at(2.0)));
    }

    #[test]
    fn the_fade_reads_clear_and_keeps_what_was_put_back() {
        let mut ground = Ground::default();
        ground.frame(false, at(1.0));
        ground.frame(false, at(2.0));
        let back = ground.frame(true, at(5.0)).unwrap();
        // The water byte drops during the void's fade, while the restart
        // point holds what the hook wrote.
        assert_eq!(ground.frame(false, back), None);
        assert_eq!(ground.frame(true, at(6.0)), Some(at(2.0)));
    }

    #[test]
    fn an_arrival_in_the_air_over_water_is_not_ground() {
        let mut ground = Ground::default();
        // Arrived above a river (Lake Hylia from the Gerudo Valley): the
        // restart point is the arrival, and stays there as he falls clear
        // of the water. Only ground he lands on moves it.
        assert_eq!(ground.frame(false, at(9.0)), None);
        assert_eq!(ground.frame(false, at(9.0)), None);
        assert_eq!(ground.frame(true, at(1.0)), None);
        assert_eq!(ground.frame(false, at(2.0)), None);
        assert_eq!(ground.frame(true, at(3.0)), Some(at(2.0)));
    }
}
