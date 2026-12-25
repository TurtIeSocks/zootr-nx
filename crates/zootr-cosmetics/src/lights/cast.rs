//! The light the strings cast: unseen lights that ride on a town's own
//! actor, as the game's lamps carry theirs, so they come and go with it.
//!
//! Each light is a bone of the town's model, and each color and kind of
//! light a row of the game's list that lights every bone named for it. The
//! game has room for 384 rows in all and ships 324, so a row a light can't
//! fit.

use anyhow::{Context, Result};
use ounce_formats::vec3::sub;
use ounce_formats::{Byml, BymlDoc, NewBone, murmur3};
use ounce_romfs::{ModBuilder, pack_path};

use super::axes;
use super::layout::{Layout, Light};
use crate::known::{Name, field};

/// What the paths of the game's light rigs start with.
pub(super) const DIR: &str = "System/GameGraphics/LocationalLightRig";
/// The last of the game's lists of which actor carries which light. The
/// others would do as well.
pub(super) const RIGS: &str = "System/GameGraphics/LocationalLightRigGroupSetting/Gimmick7.game__gfx__LocationalLightRigGroupSetting.bgyml";

/// The colors the strings cast, as their bulbs hang.
const COLORS: [[f32; 3]; 4] = [
    // Red.
    [1.0, 0.08, 0.05],
    // Green.
    [0.1, 1.0, 0.2],
    // Blue.
    [0.12, 0.3, 1.0],
    // Gold.
    [1.0, 0.6, 0.12],
];

/// A kind of unseen light.
#[derive(Clone, Copy)]
struct Kind {
    /// The game's word for it.
    word: &'static str,
    /// The fields of a rig that name its setting, by path and by hash.
    setting: &'static Name,
    hash: &'static Name,
    /// How bright it is, and how big.
    bright: f32,
    big: f32,
}

const SPOT: Kind = Kind {
    word: "Spot",
    setting: field::SPOT_LIGHT_RIG_SETTING,
    hash: field::SPOT_LIGHT_RIG_HASH,
    bright: 40.0,
    big: 0.3,
};
const POINT: Kind = Kind {
    word: "Point",
    setting: field::POINT_LIGHT_RIG_SETTING,
    hash: field::POINT_LIGHT_RIG_HASH,
    bright: 10.0,
    big: 0.1,
};

impl Kind {
    fn of(light: Light) -> Self {
        match light {
            Light::Spot(_) => SPOT,
            Light::Point(_) => POINT,
        }
    }

    /// What the bones of its lights in the `color`th color start with.
    fn prefix(self, color: usize) -> String {
        format!("{}Light{color}_", self.word)
    }
}

/// `layout`'s lights, each with its place in the order they hang and its
/// color.
fn lights(layout: &Layout) -> impl Iterator<Item = (usize, usize, Light)> {
    let lights = layout.strings.iter().flat_map(|s| &s.lights);
    lights.enumerate().map(|(n, l)| (n, n % COLORS.len(), *l))
}

/// The bones that carry `layout`'s lights in a model about `middle`, each
/// turned so that what shines straight down from it shines the light's way.
pub(super) fn bones(layout: &Layout, middle: [f32; 3]) -> Vec<NewBone> {
    let bone = |(n, color, light)| {
        let (at, [longitude, latitude]) = match light {
            Light::Spot([x, y, z, longitude, latitude]) => ([x, y, z], [longitude, latitude]),
            Light::Point(at) => (at, [0.0; 2]),
        };
        NewBone {
            name: format!("{}{n:03}", Kind::of(light).prefix(color)),
            turn: [-latitude.to_radians(), longitude.to_radians(), 0.0],
            at: sub(at, middle),
        }
    };
    lights(layout).map(bone).collect()
}

/// Lights the walls of each town in `lit`: the actor that carries its light,
/// and its layout.
pub(super) fn write(builder: &mut ModBuilder, lit: &[(String, &Layout)]) -> Result<()> {
    let old = builder.read(RIGS)?;
    let mut doc = BymlDoc::parse(&old)?;
    let rigs = (doc.root.as_mut_map()?).get_mut(field::LIGHT_RIG_SETTING_LIST.get());
    let rigs = rigs.with_context(|| format!("{RIGS} lists nothing"))?;
    let rigs = rigs.as_mut_array()?;
    let rows = rigs.len();
    for kind in [SPOT, POINT] {
        for (color, rgb) in COLORS.into_iter().enumerate() {
            let has = |l: &Layout| {
                lights(l).any(|(_, c, light)| c == color && Kind::of(light).word == kind.word)
            };
            let mut towns = lit.iter().filter(|(_, l)| has(l)).peekable();
            if towns.peek().is_none() {
                continue;
            }
            let path = setting(builder, kind, color, rgb)?;
            rigs.extend(towns.map(|(actor, _)| row(actor, kind, color, &path)));
        }
    }
    // By rows: each costs the game more than its bytes.
    builder.scale(RIGS, rows, rigs.len())?;
    builder.write(RIGS, &doc.to_binary())
}

/// Writes the setting every light of `kind` in the `color`th color shares,
/// and gives its path.
fn setting(
    builder: &mut ModBuilder,
    kind: Kind,
    color: usize,
    [r, g, b]: [f32; 3],
) -> Result<String> {
    let word = kind.word;
    let name = format!("Rando_{}", kind.prefix(color).trim_end_matches('_'));
    let rgba = [("A", 1.0), ("B", b), ("G", g), ("R", r)];
    let rgba = Byml::from_iter(rgba.map(|(k, v)| (k, Byml::Float(v))));
    let mut setting = vec![
        (field::COLOR.get(), rgba),
        (field::INTENSITY.get(), Byml::Float(kind.bright)),
        (field::IS_ENABLE_EXPOSURE.get(), Byml::Bool(false)),
        (field::IS_VALID_VOLUME_FOG.get(), Byml::Bool(true)),
        ("Name", Byml::String(name.as_str().into())),
        (field::POSITION_OFFSET.get(), axes([0.0; 3])),
        (field::SOURCE_RADIUS.get(), Byml::Float(kind.big)),
    ];
    if word == SPOT.word {
        setting.extend([
            (field::INNER_ANGLE.get(), Byml::Float(10.0)),
            (field::OUTER_ANGLE.get(), Byml::Float(55.0)),
            (field::LONGITUDE.get(), Byml::Float(0.0)),
            (field::LATITUDE.get(), Byml::Float(0.0)),
        ]);
    }
    let dir = format!("{DIR}{word}Setting");
    let like = builder.romfs().files(&dir)?.into_iter().next();
    let like = like.with_context(|| format!("no rig of a {word}"))?;
    let mut doc = BymlDoc::parse(&builder.romfs().read(&like)?)?;
    doc.root = Byml::from_iter(setting);
    let path = format!("Work/{dir}/{name}.game__gfx__LocationalLightRig{word}Setting.gyml");
    builder.add(&pack_path(&path), &doc.to_binary(), &like)?;
    Ok(path)
}

/// The row that lights each bone of `actor` named for `kind` and `color`, by
/// the setting at `path`.
fn row(actor: &str, kind: Kind, color: usize, path: &str) -> Byml {
    let carrier = format!("Work/Actor/{actor}.engine__actor__ActorParam.gyml");
    let prefix = kind.prefix(color);
    Byml::from_iter([
        (field::ACTOR.get(), Byml::String(carrier.into())),
        (field::BONE_PREFIX.get(), Byml::String(prefix.into())),
        (field::IS_EXACT_MATCH_BONE_NAME.get(), Byml::Bool(false)),
        (field::LIGHT_TYPE.get(), Byml::U32(murmur3(kind.word))),
        (field::REFINE_TYPE.get(), Byml::U32(murmur3("Actor"))),
        (kind.hash.get(), Byml::U32(murmur3(path))),
        (kind.setting.get(), Byml::String(path.into())),
    ])
}
