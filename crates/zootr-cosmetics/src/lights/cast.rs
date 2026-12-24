//! The light the strings cast: unseen lights beside a map's own, each on a
//! setting of ours.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc, murmur3};
use ounce_romfs::{ModBuilder, pack_path};

use super::axes;
use super::layout::{Layout, Light};
use crate::known::{Name, field};

/// What our lights are grouped under in a map's list.
pub(super) const GROUP: &str = "Rando_Lights";
/// What the paths of the game's unseen lights start with.
pub(super) const DIR: &str = "System/GameGraphics/LocationalLight";

/// The colors the strings cast, as their bulbs hang.
const COLORS: [(&str, [f32; 3]); 4] = [
    ("Red", [1.0, 0.08, 0.05]),
    ("Green", [0.1, 1.0, 0.2]),
    ("Blue", [0.12, 0.3, 1.0]),
    ("Gold", [1.0, 0.6, 0.12]),
];

/// A kind of unseen light.
struct Kind {
    /// The game's word for it.
    word: &'static str,
    /// The field of a light, or of a map's list, that names its setting.
    setting: &'static Name,
}

const SPOT: Kind = Kind {
    word: "Spot",
    setting: field::SPOT_LIGHT_SETTING,
};
const POINT: Kind = Kind {
    word: "Point",
    setting: field::POINT_LIGHT_SETTING,
};

impl Kind {
    /// How a light names our setting for `color`.
    fn ours(&self, color: &str) -> String {
        let word = self.word;
        format!(
            "Work/{DIR}{word}Setting/{GROUP}_{color}.game__gfx__LocationalLight{word}Setting.gyml"
        )
    }

    /// How bright it is, how big, and how wide a spot opens.
    fn root(&self, color: &str, [r, g, b]: [f32; 3]) -> Byml {
        let parts = [("A", 1.0), ("B", b), ("G", g), ("R", r)];
        let rgba = Byml::from_iter(parts.map(|(k, v)| (k, Byml::Float(v))));
        let (bright, big) = match self.word == SPOT.word {
            true => (40.0, 0.3),
            false => (10.0, 0.1),
        };
        let mut root = vec![
            (field::COLOR.get(), rgba),
            (field::INTENSITY.get(), Byml::Float(bright)),
            (field::IS_ENABLE_EXPOSURE.get(), Byml::Bool(false)),
            ("Name", Byml::String(format!("{GROUP}_{color}").into())),
            (field::SOURCE_RADIUS.get(), Byml::Float(big)),
        ];
        if self.word == SPOT.word {
            root.push((field::INNER_ANGLE.get(), Byml::Float(10.0)));
            root.push((field::OUTER_ANGLE.get(), Byml::Float(55.0)));
        }
        Byml::from_iter(root)
    }
}

/// Writes our settings, each sized like one the map at `list` lights by.
pub(super) fn write_settings(builder: &mut ModBuilder, list: &str) -> Result<()> {
    let doc = BymlDoc::parse(&builder.romfs().read(list)?)?;
    for kind in [SPOT, POINT] {
        let like = named(&doc.root, kind.setting);
        let like = pack_path(like.with_context(|| format!("{list} has no {}", kind.word))?);
        let mut setting = BymlDoc::parse(&builder.romfs().read(&like)?)?;
        for (color, rgb) in COLORS {
            setting.root = kind.root(color, rgb);
            builder.add(&pack_path(&kind.ours(color)), &setting.to_binary(), &like)?;
        }
    }
    Ok(())
}

/// The first text under `key`, however deep in `b`.
fn named<'a>(b: &'a Byml, key: &Name) -> Option<&'a str> {
    let map = b.as_map().ok()?;
    let own = map.get(key.get()).and_then(|v| v.as_string().ok());
    let own = own.map(|s| s.as_str());
    own.or_else(|| map.values().find_map(|v| named(v, key)))
}

/// Adds `layout`'s lights to the map's list at `list`.
pub(super) fn write(builder: &mut ModBuilder, list: &str, layout: &Layout) -> Result<()> {
    let old = builder.read(list)?;
    let mut doc = BymlDoc::parse(&old)?;
    let root = doc.root.as_mut_map()?;
    // Every group carries the list's own hash.
    let hash = root.get(field::HASH.get()).cloned();
    let hash = hash.with_context(|| format!("{list} has no hash"))?;
    let lights = layout.strings.iter().flat_map(|s| &s.lights);
    let lights = (0..)
        .zip(lights)
        .map(|(n, l)| (format!("Light{n:03}"), light(n, *l)));
    let group = [
        (field::ENABLE_GROUP_OFFSET.get(), Byml::Bool(false)),
        (field::HASH.get(), hash),
        (field::PLACEMENT_SETTING.get(), Byml::from_iter(lights)),
    ];
    let groups = root.get_mut(field::GROUP_SETTING.get());
    let groups = groups.with_context(|| format!("{list} has no groups"))?;
    (groups.as_mut_map()?).insert(GROUP.into(), Byml::from_iter(group));
    let new = doc.to_binary();
    // Its many small nodes cost the game more than a list's usual ones.
    builder.scale(list, old.len(), 2 * new.len())?;
    builder.write(list, &new)
}

/// The `n`th unseen light, in the `n`th color.
fn light(n: u32, light: Light) -> Byml {
    let (kind, at, longitude, latitude) = match light {
        Light::Spot([x, y, z, longitude, latitude]) => (SPOT, [x, y, z], longitude, latitude),
        Light::Point(at) => (POINT, at, 0.0, 0.0),
    };
    let (color, _) = COLORS[n as usize % COLORS.len()];
    let mut own = vec![
        (field::IS_VALID_VOLUME_FOG.get(), Byml::Bool(true)),
        (field::LATITUDE.get(), Byml::Float(latitude)),
        (field::LIGHT_TYPE.get(), Byml::U32(murmur3(kind.word))),
        (field::LONGITUDE.get(), Byml::Float(longitude)),
        (field::POSITION.get(), axes(at)),
        (field::RANDOM_HASH.get(), Byml::U32(0x5a4e_0000 + n)),
        (kind.setting.get(), Byml::String(kind.ours(color).into())),
    ];
    if kind.word == SPOT.word {
        own.push((field::IS_SET_POSITION_DIRECT.get(), Byml::Bool(false)));
    }
    Byml::from_iter(own)
}
