//! What a palette is set to: Vanilla, Random, or a color. A draft keeps
//! Random as Random; a seed keeps the color it drew, so it reinstalls the
//! same.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::catalog::WHITE;
use super::oklch::{self, Lch};
use super::paint::Color;
use super::{Palette, palette};
use crate::rng::Rng;

/// A palette left alone or drawn when the seed is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Vanilla,
    Random,
}

/// A color picked for a palette's first slot, as `#rrggbb`, and with
/// Split on, one for each slot after it. Without, the other slots follow
/// the first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Picked {
    pub hex: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub split: Vec<String>,
}

/// One palette in a draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(untagged)]
pub enum Pick {
    Mode(Mode),
    Color(Picked),
}

/// The pane's draft: palette id to its pick. A palette not named is
/// Vanilla.
pub type Draft = BTreeMap<String, Pick>;

/// What a seed was built with: palette id to its color, Random already
/// drawn. A palette not named is Vanilla.
pub type Colors = BTreeMap<String, Picked>;

pub fn parse_hex(hex: &str) -> Result<Color> {
    let digits = hex.strip_prefix('#').unwrap_or(hex);
    ensure!(
        digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        "{hex} isn't a color like #2f8f3a"
    );
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).expect("hex digits");
    Ok([byte(0), byte(2), byte(4)])
}

pub fn hex([r, g, b]: Color) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Picked {
    pub fn of(color: Color) -> Self {
        Self {
            hex: hex(color),
            split: Vec::new(),
        }
    }

    /// The color of each of `palette`'s slots: the first picked, the rest
    /// split or following it.
    pub fn slots(&self, palette: &Palette) -> Result<Vec<Color>> {
        let first = parse_hex(&self.hex)?;
        let rest = palette.vanilla.len() - 1;
        if self.split.is_empty() {
            let from = palette.vanilla[0];
            let follow = palette.vanilla[1..]
                .iter()
                .map(|&v| palette.follow(first, from, v));
            return Ok([first].into_iter().chain(follow).collect());
        }
        ensure!(
            self.split.len() == rest,
            "{}: {} split colors for its {rest} other slots",
            palette.id,
            self.split.len()
        );
        let split = self.split.iter().map(|h| parse_hex(h));
        [Ok(first)].into_iter().chain(split).collect()
    }
}

/// One of Random's families: a hue window in OKLCH degrees, and the
/// lightness it needs to read as itself.
struct Family {
    hue: (f32, f32),
    floor: f32,
}

/// Random's families, drawn evenly. A uniform hue drew green or teal a
/// third of the time and never yellow: the green-to-cyan arc spans about
/// 120° of the circle, red about 28°, and yellow only exists lighter than
/// most vanilla parts.
const FAMILIES: [Family; 8] = [
    Family {
        hue: (20.0, 35.0),
        floor: FLOOR,
    }, // red
    Family {
        hue: (50.0, 65.0),
        floor: 0.62,
    }, // orange
    Family {
        hue: (100.0, 112.0),
        floor: 0.82,
    }, // yellow
    Family {
        hue: (130.0, 150.0),
        floor: FLOOR,
    }, // green
    Family {
        hue: (180.0, 200.0),
        floor: FLOOR,
    }, // teal
    Family {
        hue: (240.0, 265.0),
        floor: FLOOR,
    }, // blue
    Family {
        hue: (290.0, 305.0),
        floor: FLOOR,
    }, // purple
    Family {
        hue: (335.0, 355.0),
        floor: FLOOR,
    }, // pink
];

/// Random's chroma: enough to read as a color.
const CHROMA: (f32, f32) = (0.08, 0.22);
/// How far Random's lightness strays from the vanilla color's, so a part
/// stays readable.
const LIGHTNESS: f32 = 0.15;
/// The lightness Random keeps near for light that's white in the game.
const TINT: f32 = 0.65;
/// The lightness no family goes below, so a dark part (Goron Tunic,
/// Hylian Shield) never draws near black.
const FLOOR: f32 = 0.30;
/// How far above its floor a family lifted past the vanilla range reaches.
const LIFT: f32 = 0.10;

/// `t` of the way from `a` to `b`.
fn lerp((a, b): (f32, f32), t: f32) -> f32 {
    a + t * (b - a)
}

/// A color for `palette`, drawn from its own stream: the seed and the
/// palette's id, so it never moves the shuffle, and the same seed draws
/// the same.
fn draw(palette: &Palette, seed: u64) -> Color {
    let id = ounce_formats::fnv1a(palette.id.as_bytes()) as u64;
    let mut rng = Rng::new(seed ^ id.rotate_left(32));
    let family = &FAMILIES[rng.below(FAMILIES.len() as u64) as usize];
    let mut unit = || rng.below(1 << 24) as f32 / (1 << 24) as f32;
    // White light has no lightness to keep: near it, every tint is pale.
    let (vanilla, chroma) = match palette.vanilla[0] {
        WHITE => (TINT, (CHROMA.1, CHROMA.1)),
        part => (oklch::lch(part).l, CHROMA),
    };
    let (h, c, l) = (unit(), unit(), unit());
    let lightness = (
        (vanilla - LIGHTNESS).max(family.floor),
        (vanilla + LIGHTNESS).max(family.floor + LIFT),
    );
    oklch::color(Lch {
        l: lerp(lightness, l).min(0.95),
        c: lerp(chroma, c),
        h: lerp(family.hue, h) / 360.0,
    })
}

/// A Random color for palette `id` from `seed`, as `#rrggbb`: the pane's
/// draw-now, which the player can still tweak.
pub fn drawn(id: &str, seed: u64) -> Result<String> {
    Ok(hex(draw(palette(id)?, seed)))
}

/// `draft` as a seed keeps it: Vanilla left out, Random drawn for `seed`,
/// every color and palette checked.
pub fn resolve(draft: &Draft, seed: u64) -> Result<Colors> {
    let mut out = Colors::new();
    for (id, pick) in draft {
        let palette = palette(id)?;
        let picked = match pick {
            Pick::Mode(Mode::Vanilla) => continue,
            Pick::Mode(Mode::Random) => Picked::of(draw(palette, seed)),
            Pick::Color(picked) => picked.clone(),
        };
        picked
            .slots(palette)
            .with_context(|| format!("palette {id}"))?;
        out.insert(id.clone(), picked);
    }
    Ok(out)
}

/// `draft` as `--color` values, each `ID=VALUE`, Vanilla left out.
pub fn args(draft: &Draft) -> Vec<String> {
    let value = |pick: &Pick| match pick {
        Pick::Mode(Mode::Vanilla) => None,
        Pick::Mode(Mode::Random) => Some("random".to_owned()),
        Pick::Color(p) => Some(
            [p.hex.as_str()]
                .into_iter()
                .chain(p.split.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(","),
        ),
    };
    draft
        .iter()
        .filter_map(|(id, pick)| Some(format!("{id}={}", value(pick)?)))
        .collect()
}

/// The draft that builds `colors` again.
pub fn draft(colors: &Colors) -> Draft {
    colors
        .iter()
        .map(|(id, p)| (id.clone(), Pick::Color(p.clone())))
        .collect()
}

/// One `--color ID=#rrggbb|random|vanilla`, or `ID=#rrggbb,#rrggbb` for a
/// color per slot.
pub fn parse_arg(arg: &str) -> Result<(String, Pick)> {
    let (id, value) = arg
        .split_once('=')
        .context("--color takes ID=#rrggbb or ID=random")?;
    let pick = match value {
        "random" => Pick::Mode(Mode::Random),
        "vanilla" => Pick::Mode(Mode::Vanilla),
        hexes => {
            let mut all = hexes.split(',').map(|h| parse_hex(h).map(hex));
            let first = all.next().context("no color")??;
            let split = all.collect::<Result<_>>()?;
            let picked = Picked { hex: first, split };
            picked.slots(palette(id)?)?;
            Pick::Color(picked)
        }
    };
    palette(id)?;
    Ok((id.to_owned(), pick))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_reads_as_the_pane_writes_it() {
        let json =
            r##"{"kokiri-tunic":"random","zora-tunic":"vanilla","goron-tunic":{"hex":"#3050c8"}}"##;
        let draft: Draft = serde_json::from_str(json).unwrap();
        assert_eq!(draft["kokiri-tunic"], Pick::Mode(Mode::Random));
        assert_eq!(
            draft["goron-tunic"],
            Pick::Color(Picked::of([0x30, 0x50, 0xc8]))
        );
        let back: Draft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
        assert_eq!(back, draft);
    }

    #[test]
    fn random_draws_the_same_for_a_seed_and_vanilla_drops_out() {
        let draft = Draft::from([
            ("kokiri-tunic".into(), Pick::Mode(Mode::Random)),
            ("zora-tunic".into(), Pick::Mode(Mode::Vanilla)),
        ]);
        let a = resolve(&draft, 7).unwrap();
        assert_eq!(a, resolve(&draft, 7).unwrap());
        assert_ne!(a, resolve(&draft, 8).unwrap());
        assert_eq!(a.keys().collect::<Vec<_>>(), ["kokiri-tunic"]);
    }

    /// Which family a drawn color's hue sits in, its gamut easing allowed.
    fn family_of(c: Color) -> Option<usize> {
        let h = oklch::lch(c).h * 360.0;
        FAMILIES
            .iter()
            .position(|f| (f.hue.0 - 3.0..=f.hue.1 + 3.0).contains(&h))
    }

    #[test]
    fn random_draws_every_family_evenly() {
        let tunic = palette("kokiri-tunic").unwrap();
        let mut count = [0; FAMILIES.len()];
        for seed in 0..1600 {
            let c = draw(tunic, seed);
            let family = family_of(c).unwrap_or_else(|| panic!("seed {seed}: {c:?}"));
            count[family] += 1;
        }
        // 200 each, give or take chance.
        assert!(count.iter().all(|&n| (150..=250).contains(&n)), "{count:?}");
    }

    #[test]
    fn random_stays_near_the_vanillas_lightness_or_lifts_to_its_floor() {
        for id in ["kokiri-tunic", "goron-tunic", "hair"] {
            let pal = palette(id).unwrap();
            let vanilla = oklch::lch(pal.vanilla[0]).l;
            for seed in 0..400 {
                let c = draw(pal, seed);
                let floor = FAMILIES[family_of(c).unwrap()].floor;
                let l = oklch::lch(c).l;
                let lo = (vanilla - LIGHTNESS).max(floor) - 0.02;
                let hi = (vanilla + LIGHTNESS).max(floor + LIFT) + 0.02;
                assert!((lo..=hi).contains(&l), "{id} seed {seed}: {l} by {vanilla}");
            }
        }
    }

    /// A slash is light: only what sets its channels apart shows as color.
    #[test]
    fn random_never_draws_a_slash_near_white() {
        let slashes = palette("slashes").unwrap();
        for seed in 0..1600 {
            let c = draw(slashes, seed);
            let lit = super::super::paint::to_linear(c);
            let low = lit.into_iter().fold(f32::MAX, f32::min);
            let high = lit.into_iter().fold(0.0, f32::max);
            assert!(low < high * 0.5, "seed {seed}: {}", hex(c));
        }
    }

    #[test]
    fn a_draft_comes_back_from_its_args() {
        let draft = Draft::from([
            ("kokiri-tunic".into(), Pick::Mode(Mode::Random)),
            ("zora-tunic".into(), Pick::Mode(Mode::Vanilla)),
            ("bow".into(), Pick::Color(Picked::of([1, 2, 3]))),
        ]);
        let back: Draft = args(&draft).iter().map(|a| parse_arg(a).unwrap()).collect();
        let mut want = draft.clone();
        want.remove("zora-tunic");
        assert_eq!(back, want);
    }

    #[test]
    fn a_bad_color_or_palette_is_refused() {
        assert!(parse_arg("kokiri-tunic=#12345").is_err());
        assert!(parse_arg("fake-palette=#123456").is_err());
        assert!(parse_arg("kokiri-tunic").is_err());
        assert_eq!(parse_hex("#2F8f3a").unwrap(), [0x2f, 0x8f, 0x3a]);
        assert_eq!(hex([0x2f, 0x8f, 0x3a]), "#2f8f3a");
    }
}
