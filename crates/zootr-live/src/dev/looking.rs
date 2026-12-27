//! Where Link stands and which way the game's camera looks, read quick
//! enough for the 3D map to turn with it: both actors are found once, then
//! read in one request until either is gone, as at an area's load.

use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use zootr_game::known::actor;

use super::Dev;
use super::camera::View;
use super::evidence::scene;
use crate::live::Memory;
use crate::live::actors::{Held, held, is_link, poses};

/// How long after the two weren't there they're looked for again: finding
/// them walks every actor.
const AGAIN: Duration = Duration::from_millis(250);

/// Where Link is and how the camera looks at him.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Looking {
    /// Where Link stands: x, y (up), z in m.
    pub at: [f32; 3],
    /// Which way he faces, in radians: toward `(sin, 0, cos)` of it.
    pub faces: f32,
    /// Which way the camera looks, in the same way.
    pub yaw: f32,
    /// How far up from level it looks, in radians.
    pub pitch: f32,
}

impl fmt::Display for Looking {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [x, y, z] = self.at;
        let round = |a: f32| a.to_degrees().rem_euclid(360.0);
        write!(
            f,
            "the camera looks {:.1} degrees, {:.1} up, at Link at {x:.1},{y:.1},{z:.1} facing {:.1} (0 is +z, 90 is +x)",
            round(self.yaw),
            self.pitch.to_degrees(),
            round(self.faces),
        )
    }
}

/// The camera and Link, as last found.
#[derive(Default)]
pub(super) enum Found {
    #[default]
    Never,
    /// The camera, then Link.
    Here([Held; 2]),
    /// They weren't there then.
    Gone(Instant),
}

impl<M: Memory> Dev<M> {
    /// Where Link is and how the camera looks at him now. Fails while an
    /// area loads and before a save does.
    pub fn looking(&self) -> Result<Looking> {
        let mut found = self.found.lock().unwrap();
        if let Found::Here(both) = *found
            && let Some(poses) = poses(&self.game, self.main, both)?
        {
            return of(poses);
        }
        if let Found::Gone(when) = *found
            && when.elapsed() < AGAIN
        {
            bail!("no camera in the game");
        }
        *found = Found::Gone(Instant::now());
        let both = self.camera_and_link()?;
        let poses = poses(&self.game, self.main, both)?.context("the camera just went")?;
        *found = Found::Here(both);
        of(poses)
    }

    /// The two, from a walk over every actor.
    fn camera_and_link(&self) -> Result<[Held; 2]> {
        let all = scene(self)?;
        let find = |is: &dyn Fn(&str) -> bool| all.iter().find(|a| is(&a.name)).map(|a| a.at);
        let camera = find(&|name| name == actor::PLAYER_CAMERA.get());
        let camera = camera.context("no camera in the game")?;
        let link = find(&is_link).context("no Link in the game")?;
        held(&self.game, [camera, link])
    }
}

/// What the camera's pose and Link's say. Link is at the world's very middle
/// while an area loads, before he's put where he comes in.
fn of([camera, link]: [[f32; 12]; 2]) -> Result<Looking> {
    ensure!(link[..3] != [0.0; 3], "an area is loading");
    let look = View::of(camera);
    Ok(Looking {
        at: [link[0], link[1], link[2]],
        // He faces along his third column, where the camera looks against
        // its own.
        faces: link[5].atan2(link[11]),
        yaw: look.yaw,
        pitch: look.pitch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_and_link_looking_one_way_say_the_same() {
        // Both look toward +x, the camera 30 degrees down.
        let (sin, cos) = 30f32.to_radians().sin_cos();
        let mut camera = [0.0; 12];
        [camera[5], camera[8], camera[11]] = [-cos, sin, 0.0];
        let mut link = [0.0; 12];
        link[..3].copy_from_slice(&[1.0, 2.0, 3.0]);
        [link[5], link[8], link[11]] = [1.0, 0.0, 0.0];
        let said = of([camera, link]).unwrap();
        assert_eq!(said.at, [1.0, 2.0, 3.0]);
        assert!((said.faces.to_degrees() - 90.0).abs() < 0.01, "{said:?}");
        assert!((said.yaw.to_degrees() - 90.0).abs() < 0.01, "{said:?}");
        assert!((said.pitch.to_degrees() + 30.0).abs() < 0.01, "{said:?}");
        link[..3].copy_from_slice(&[0.0; 3]);
        assert!(of([camera, link]).is_err(), "not placed yet");
    }
}
