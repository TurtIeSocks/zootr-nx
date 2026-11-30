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

/// How far Link may stand from the restart point and still be on it, in
/// metres: the game moves it to him on ground each frame.
pub const ON: f32 = 0.5;

/// What the hook reads on a frame of Link's: whether he's in the water,
/// whether his verb is a standing one (Wait or Walk), where he is, and
/// the game's restart point.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub in_water: bool,
    pub standing: bool,
    pub at: [f32; 3],
    pub restart: Restart,
}

/// The last restart point kept clear of water on the loaded map, and
/// whether a frame of Link's on it has gone by. Zeroed memory, and a map
/// load, keep none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    kept: bool,
    seen: bool,
    restart: Restart,
}

impl Ground {
    /// A frame of Link's without a scale. Standing clear of water, on the
    /// restart point, it's safe ground: keep it. Not on a map's first
    /// frame, which may still hold the last map's point, nor in the air
    /// (an arrival over a river), where the point stays behind him. In
    /// the water, the kept one to put back as the restart point before a
    /// void. None kept (a wet arrival) means no void until he has swum to
    /// shore.
    pub fn frame(&mut self, now: Frame) -> Option<Restart> {
        let d = |i: usize| now.at[i] - now.restart.at[i];
        let on = d(0) * d(0) + d(1) * d(1) + d(2) * d(2) <= ON * ON;
        if !now.in_water && now.standing && on && self.seen {
            self.kept = true;
            self.restart = now.restart;
        }
        self.seen = true;
        (now.in_water && self.kept).then_some(self.restart)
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

    /// Standing on the restart point, clear of water.
    fn stand(x: f32) -> Frame {
        Frame {
            in_water: false,
            standing: true,
            at: at(x).at,
            restart: at(x),
        }
    }

    /// In the water, the game's restart point on him.
    fn wet(x: f32) -> Frame {
        Frame {
            in_water: true,
            ..stand(x)
        }
    }

    #[test]
    fn a_wet_arrival_voids_only_once_link_has_stood_clear_of_water() {
        let mut ground = Ground::default();
        assert_eq!(ground.frame(wet(1.0)), None);
        assert_eq!(ground.frame(stand(2.0)), None);
        assert_eq!(ground.frame(wet(3.0)), Some(at(2.0)));
    }

    #[test]
    fn walking_in_keeps_the_last_dry_step_not_the_wet_slope() {
        let mut ground = Ground::default();
        ground.frame(stand(1.0));
        ground.frame(stand(2.0));
        assert_eq!(ground.frame(wet(3.0)), Some(at(2.0)));
        assert_eq!(ground.frame(wet(4.0)), Some(at(2.0)));
    }

    #[test]
    fn the_void_s_fade_keeps_nothing() {
        let mut ground = Ground::default();
        ground.frame(stand(1.0));
        ground.frame(stand(2.0));
        ground.frame(wet(5.0));
        // The water byte drops during the fade, with Link's verb 0.
        let fade = Frame {
            standing: false,
            ..stand(5.0)
        };
        assert_eq!(ground.frame(fade), None);
        assert_eq!(ground.frame(wet(6.0)), Some(at(2.0)));
    }

    #[test]
    fn an_arrival_in_the_air_over_water_is_not_ground() {
        let mut ground = Ground::default();
        // Lake Hylia from the Gerudo Valley river: he arrives at the
        // restart point in the air and falls clear of the water (Fall,
        // not a standing verb), then into the river.
        let falling = |y| Frame {
            in_water: false,
            standing: false,
            at: [9.0, y, 0.0],
            restart: at(9.0),
        };
        ground.frame(falling(0.0));
        ground.frame(falling(-3.0));
        assert_eq!(ground.frame(wet(1.0)), None);
    }

    #[test]
    fn a_stale_restart_point_or_the_first_frame_is_not_kept() {
        let mut ground = Ground::default();
        // The map's first frame, even standing on it.
        ground.frame(stand(1.0));
        assert_eq!(ground.frame(wet(1.0)), None);
        // A point he doesn't stand on (the last map's, say).
        let away = Frame {
            restart: at(7.0),
            ..stand(1.0)
        };
        ground.frame(away);
        assert_eq!(ground.frame(wet(2.0)), None);
    }
}
