//! An actor's collision body, read from its pack: the box its body shape's
//! extents give, times its placement's scale. What `dev push` sizes a
//! block by and `dev warp` lands clear of.

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::{ActorPack, Romfs};

use zootr_game::known::{self, Name, field};

/// A body shape, the one Link collides with: a block's sensors are larger.
const BODY: &str = "__Physical.phive__ShapeParam";
/// Any shape, for an actor with no body shape of that name.
const SHAPE: &str = ".phive__ShapeParam";
/// A sensor's shape, which nothing collides with.
const SENSOR: &str = "Sensor";

/// The box an actor's body fills, from where it stands, in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Body {
    /// How far its body reaches from its middle, flat, at the most: the
    /// corner farthest out, whichever way it's turned.
    pub fn reach(&self) -> f32 {
        let x = self.min[0].abs().max(self.max[0].abs());
        let z = self.min[2].abs().max(self.max[2].abs());
        x.hypot(z)
    }

    /// Its size, flat: x by z.
    fn area(&self) -> f32 {
        (self.max[0] - self.min[0]) * (self.max[2] - self.min[2])
    }
}

/// The value under key `name` in `map`, matched by hash: short keys
/// (`Max`, `X`) are under the name loader's 4-byte floor and in no table.
pub fn key<'a>(map: &'a BymlMap, name: &Name) -> Option<&'a Byml> {
    (map.iter())
        .find(|(k, _)| known::hash(k) == name.0)
        .map(|(_, v)| v)
}

/// `[x, y, z]` from a map of `X`, `Y` and `Z`.
fn xyz(map: &BymlMap) -> Option<[f32; 3]> {
    let f = |k: &Name| key(map, k)?.as_float().ok();
    Some([f(field::X)?, f(field::Y)?, f(field::Z)?])
}

/// The box one shape file's `AutoCalc` gives, if it has one.
fn of_shape(param: &BymlMap) -> Option<Body> {
    let calc = key(param, field::AUTO_CALC)?;
    let calc = calc.as_map().ok()?;
    let corner = |k: &Name| xyz(key(calc, k)?.as_map().ok()?);
    Some(Body {
        min: corner(field::MIN)?,
        max: corner(field::MAX)?,
    })
}

/// `actor`'s body, `scale` times its shape: the largest body shape, else
/// the largest shape that isn't a sensor. `None` for an actor with none.
pub fn body(romfs: &Romfs, actor: &str, scale: [f32; 3]) -> Result<Option<Body>> {
    let pack = ActorPack::load(romfs, actor)?;
    let files = pack.files();
    let largest = |keep: &dyn Fn(&str) -> bool| -> Result<Option<Body>> {
        let mut best: Option<Body> = None;
        for path in files.iter().filter(|f| keep(f)) {
            let Some(param) = pack.resolve(path)? else {
                continue;
            };
            if let Some(b) = of_shape(&param)
                && best.is_none_or(|best| b.area() > best.area())
            {
                best = Some(b);
            }
        }
        Ok(best)
    };
    let found = match largest(&|f| f.contains(BODY))? {
        Some(b) => Some(b),
        None => largest(&|f| f.ends_with(&format!("{SHAPE}.bgyml")) && !f.contains(SENSOR))?,
    };
    let scaled = |v: [f32; 3]| [0, 1, 2].map(|k| v[k] * scale[k]);
    Ok(found.map(|b| Body {
        min: scaled(b.min),
        max: scaled(b.max),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::actor;

    #[test]
    fn a_body_reaches_out_to_its_farthest_corner() {
        let body = Body {
            min: [-1.0, 0.0, -0.5],
            max: [2.0, 1.5, 0.5],
        };
        assert!((body.reach() - 2.0f32.hypot(0.5)).abs() < 1e-5);
    }

    /// The 1.5 m block's body is its 0.745 m half box and 1.5 m high, the
    /// silver one's 2.25 m and 4.5 m; scale grows it.
    #[test]
    fn a_blocks_body_comes_from_its_shape() {
        let Some(romfs) = zootr_game::game::dev_dump() else {
            return;
        };
        let small = body(&romfs, actor::OBJ_MOVABLE_BOX_A_01.get(), [1.0; 3])
            .unwrap()
            .unwrap();
        assert!((small.max[0] - 0.745).abs() < 0.01, "{small:?}");
        assert!((small.max[1] - 1.5).abs() < 0.01, "{small:?}");
        assert!(small.min[1].abs() < 0.01, "{small:?}");
        let big = body(&romfs, actor::OBJ_MOVABLE_BOX_A_04.get(), [2.0; 3])
            .unwrap()
            .unwrap();
        assert!((big.max[1] - 9.0).abs() < 0.02, "{big:?}");
    }
}
