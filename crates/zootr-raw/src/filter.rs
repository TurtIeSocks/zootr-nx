//! What the game lets touch Link, read from its collision filter: the
//! Phive config in the Bootup pack. A shape touches Link on foot when
//! its layer mask holds his layer and its sub-layer mask his sub-layer.
//! Each mask is its rigid body's `Enable` mask (none means all) ANDed
//! with its material's, and a mask is named in the config's mask
//! lists, bit n being entry n of its layer list. A shape
//! tagged unridable pushes Link off: a wall, never floor.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlMap};
use ounce_romfs::{ActorPack, Romfs};

use crate::key::{Field, Key};
use crate::physics::{array, maps};

/// The pack holding the config, by the stem of its file (named for its
/// platform).
pub const BOOTUP: &str = "Pack/Bootup.";

/// The config in the [`BOOTUP`] pack.
const CONFIG: &str = "Phive/Config/PhiveConfig.byml";

/// An entry's name, in every list of the config.
const NAME: Key = Key(0x1229_523b_f2a5_20e3);
/// A mask's value.
const MASK_VALUE: Key = Key(0x4c1b_b4be_a6f3_6a36);

/// The config's lists.
const LAYERS: Key = Key(0x2780_ead6_272b_bf71);
const SUB_LAYERS: Key = Key(0xb261_98f0_a2e7_95c1);
const LAYER_MASKS: Key = Key(0x3269_912a_e14a_8c40);
const SUB_LAYER_MASKS: Key = Key(0x8818_677a_be1d_ec70);
const PRESETS: Key = Key(0x974d_9694_70c6_f02f);
const TAGS: Key = Key(0xebfa_ab3e_8f42_a1d1);
const MATERIALS: Key = Key(0x76da_3024_da68_471c);
const SUB_MATERIALS: Key = Key(0x0b36_7f21_449f_ef2c);

/// The masks and the tags a preset names.
const PRESET_LAYERS: Key = Key(0x763b_2606_a8df_953c);
const PRESET_SUB_LAYERS: Key = Key(0xec43_ff45_e5aa_280c);
const PRESET_TAGS: Key = Key(0x8f45_111f_536c_fec9);

/// The layer Link is on, his sub-layers on foot and climbing, and the tag
/// of a shape that pushes him off.
const PLAYER: Key = Key(0x333d_c56d_dffd_8ea0);
const ON_FOOT: Key = Key(0xee7e_5431_ccf7_6ccc);
const CLIMBING: Key = Key(0x092a_3df0_cd17_1a3f);
const UNRIDABLE: Key = Key(0x6d98_a511_ebb6_d295);

/// What a shape does to Link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touch {
    /// It stops him walking, jumping or falling.
    pub on_foot: bool,
    /// It stops him climbing.
    pub climbing: bool,
    /// He stands on it, where it faces up: no unridable tag.
    pub ridable: bool,
}

/// A material preset's masks (`None` leaves the other side's alone) and
/// its shape tags, by bit.
#[derive(Clone, Debug, Default)]
pub struct Preset {
    pub layers: Option<u64>,
    pub sub_layers: Option<u64>,
    pub tags: u64,
}

/// The config's layers, masks, presets and names.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub layers: Vec<String>,
    pub sub_layers: Vec<String>,
    pub layer_masks: HashMap<String, u64>,
    pub sub_layer_masks: HashMap<String, u64>,
    pub presets: HashMap<String, Preset>,
    pub tags: Vec<String>,
    pub materials: Vec<String>,
    pub sub_materials: Vec<String>,
}

/// A list of names, each entry n of the list.
fn names(config: &BymlMap, key: Key) -> Vec<String> {
    array(config, key)
        .map(|v| match v {
            Byml::String(s) => s.to_string(),
            v => v
                .as_map()
                .ok()
                .and_then(|m| NAME.text(m))
                .unwrap_or_default()
                .to_owned(),
        })
        .collect()
}

/// A mask list: each entry's name and value.
fn masks(config: &BymlMap, key: Key) -> HashMap<String, u64> {
    maps(config, key)
        .filter_map(|m| {
            let name = NAME.text(m)?;
            let value = match MASK_VALUE.find(m)? {
                Byml::U64(v) => *v,
                Byml::I64(v) => *v as u64,
                Byml::U32(v) => u64::from(*v),
                Byml::I32(v) => *v as u64,
                _ => return None,
            };
            Some((name.to_owned(), value))
        })
        .collect()
}

/// The bit of the name `is` takes in `list`, or 0 when it isn't there.
fn bit(list: &[String], is: impl Fn(&str) -> bool) -> u64 {
    list.iter().position(|n| is(n)).map_or(0, |i| 1 << i)
}

/// A mask by its name: `None` for no name or an empty one, all ones for
/// a name the config doesn't list.
fn named(masks: &HashMap<String, u64>, name: Option<&str>) -> Option<u64> {
    name.filter(|n| !n.is_empty())
        .map(|n| masks.get(n).copied().unwrap_or(u64::MAX))
}

impl Filter {
    /// The filter read from the dump `romfs` holds.
    pub fn read(romfs: &Romfs) -> Result<Self> {
        let rel = (romfs.files(BOOTUP)?.into_iter().next())
            .with_context(|| format!("no {BOOTUP}* pack"))?;
        let pack = ActorPack::from_bytes("Bootup", romfs.read(&rel)?)?;
        let raw = pack.raw(CONFIG).with_context(|| format!("no {CONFIG}"))?;
        let doc = Byml::from_binary(raw)?;
        Ok(Self::of(doc.as_map()?))
    }

    /// The filter for the dump `romfs` holds, read once a process.
    pub fn get(romfs: &Romfs) -> Result<&'static Self> {
        static FILTER: OnceLock<Filter> = OnceLock::new();
        if let Some(f) = FILTER.get() {
            return Ok(f);
        }
        let read = Self::read(romfs)?;
        Ok(FILTER.get_or_init(|| read))
    }

    /// The filter a parsed config holds.
    pub fn of(config: &BymlMap) -> Self {
        let tags = names(config, TAGS);
        let layer_masks = masks(config, LAYER_MASKS);
        let sub_layer_masks = masks(config, SUB_LAYER_MASKS);
        let presets = maps(config, PRESETS)
            .filter_map(|m| {
                let name = NAME.text(m)?;
                let tag_names = array(m, PRESET_TAGS).filter_map(|v| v.as_string().ok());
                let preset = Preset {
                    layers: named(&layer_masks, PRESET_LAYERS.text(m)),
                    sub_layers: named(&sub_layer_masks, PRESET_SUB_LAYERS.text(m)),
                    tags: tag_names
                        .map(|t| bit(&tags, |n| n == t))
                        .fold(0, |a, b| a | b),
                };
                Some((name.to_owned(), preset))
            })
            .collect();
        Self {
            layers: names(config, LAYERS),
            sub_layers: names(config, SUB_LAYERS),
            layer_masks,
            sub_layer_masks,
            presets,
            tags,
            materials: names(config, MATERIALS),
            sub_materials: names(config, SUB_MATERIALS),
        }
    }

    /// A layer mask by its name: all ones for none.
    pub fn layer_mask(&self, name: Option<&str>) -> u64 {
        named(&self.layer_masks, name).unwrap_or(u64::MAX)
    }

    /// A sub-layer mask by its name: all ones for none.
    pub fn sub_layer_mask(&self, name: Option<&str>) -> u64 {
        named(&self.sub_layer_masks, name).unwrap_or(u64::MAX)
    }

    /// What a shape with these masks and tags does to Link: on foot he is
    /// layer `Player`, sub-layer `Unspecified`; climbing, `ClimbingPlayer`.
    /// Those are read off the names: nothing here checks that his body is
    /// on them.
    pub fn touch(&self, layers: u64, sub_layers: u64, tags: u64) -> Touch {
        let player = layers & bit(&self.layers, |n| PLAYER.is(n)) != 0;
        let has = |sub: Key| sub_layers & bit(&self.sub_layers, |n| sub.is(n)) != 0;
        Touch {
            on_foot: player && has(ON_FOOT),
            climbing: player && has(CLIMBING),
            ridable: tags & bit(&self.tags, |n| UNRIDABLE.is(n)) == 0,
        }
    }

    /// What a primitive with these material presets does to Link, under a
    /// rigid body with these `Enable` masks.
    pub fn presets<'p>(&self, body: [u64; 2], presets: impl IntoIterator<Item = &'p str>) -> Touch {
        let [mut layers, mut sub_layers] = body;
        let mut tags = 0;
        for p in presets.into_iter().filter_map(|p| self.presets.get(p)) {
            layers &= p.layers.unwrap_or(u64::MAX);
            sub_layers &= p.sub_layers.unwrap_or(u64::MAX);
            tags |= p.tags;
        }
        self.touch(layers, sub_layers, tags)
    }

    /// The names of the tags set in `tags`.
    pub fn tag_names(&self, tags: u64) -> Vec<&str> {
        (self.tags.iter().enumerate())
            .filter(|(i, _)| tags >> i & 1 != 0)
            .map(|(_, t)| t.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake() -> Filter {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Filter {
            layers: s(&["FakeGround", "FakeCamera", "FakeHand", "Player"]),
            sub_layers: s(&["Unspecified", "FakeAnimal", "ClimbingPlayer"]),
            tags: s(&["FakeSlip", "Unridable"]),
            ..Filter::default()
        }
    }

    #[test]
    fn a_shape_touches_link_by_both_masks() {
        let f = fake();
        let t = f.touch(0b1000, 0b001, 0);
        assert_eq!((t.on_foot, t.climbing, t.ridable), (true, false, true));
        assert!(!f.touch(0b0111, u64::MAX, 0).on_foot, "no player bit");
        let t = f.touch(u64::MAX, 0b100, 0b10);
        assert_eq!((t.on_foot, t.climbing, t.ridable), (false, true, false));
    }
}
