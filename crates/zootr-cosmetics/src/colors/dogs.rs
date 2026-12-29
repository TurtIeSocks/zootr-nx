//! The dogs' Random colors: drawn together, so no two dogs of a seed look
//! alike, each with a face that goes with its coat.

use anyhow::{Context, Result};
use ounce_romfs::ModBuilder;
use zootr_content::ghosts;
use zootr_ids::dogs::Dog;

use super::oklch::{self, Lch};
use super::paint::Color;
use super::pick::{Colors, Picked, hex, parse_hex};
use super::{PALETTES, Palette, catalog};
use crate::rng::Rng;
use crate::textures::{self, marked};

/// The dogs `colors` changes.
pub fn dogs(colors: &Colors) -> Vec<Dog> {
    let ids = colors.keys().filter_map(|id| catalog::dogs::dog(id));
    ids.collect()
}

/// `dog`'s own palette: its coat, then its face.
pub fn dog_palette(dog: Dog) -> &'static Palette {
    let mut dogs = PALETTES.iter();
    let own = dogs.find(|p| catalog::dogs::dog(p.id) == Some(dog));
    own.expect("every dog has a palette")
}

/// Draws the ghost of each painted dog's soul in its coat, once those are
/// painted.
pub(super) fn souls(builder: &mut ModBuilder, colors: &Colors) -> Result<()> {
    for dog in dogs(colors) {
        let coat = dog_palette(dog).writes[0].texture();
        let coat = coat.context("a dog's palette paints its coat")?;
        let copy = marked(textures::name(coat.path()), dog.mark())?;
        let copy = textures::path(&copy);
        // A mod's coat may not take the paint.
        if !builder.has(&copy) {
            continue;
        }
        ghosts::repaint(builder, dog.soul(), &|builder, path| {
            builder.read(if path == coat.path() { &copy } else { path })
        })?;
    }
    Ok(())
}

/// How many coats each dog is drawn from: the one furthest from every coat
/// already taken is its own.
const TRIES: usize = 48;
/// A coat's lightness and chroma: from a dark dog to a pale one, and from
/// nearly grey to vivid.
const LIGHTNESS: (f32, f32) = (0.35, 0.92);
const CHROMA: (f32, f32) = (0.03, 0.2);
/// How much lighter or darker than its coat a face is.
const CONTRAST: (f32, f32) = (0.18, 0.3);
/// How far round the wheel a face's hue may be from its coat's, in turns: a
/// neighbor's.
const NEIGHBOR: f32 = 0.12;

/// Draws a coat and a face for each of `random`, from `seed` and its own id,
/// into `colors`, which holds the dogs picked by hand.
pub(super) fn draw(random: &[&'static Palette], seed: u64, colors: &mut Colors) -> Result<()> {
    let picked = colors
        .iter()
        .filter(|(id, _)| catalog::dogs::dog(id).is_some());
    let mut taken = picked
        .map(|(_, picked)| parse_hex(&picked.hex))
        .collect::<Result<Vec<Color>>>()?;
    for palette in random {
        let mut rng = Rng::named(seed, palette.id);
        let mut between = |(lo, hi): (f32, f32)| {
            let share = rng.below(1 << 24) as f32 / (1 << 24) as f32;
            lo + share * (hi - lo)
        };
        let mut best: Option<(f32, Color)> = None;
        for _ in 0..TRIES {
            let coat = oklch::color(Lch {
                l: between(LIGHTNESS),
                c: between(CHROMA),
                h: between((0.0, 1.0)),
            });
            let near = (taken.iter().map(|&t| oklch::apart(coat, t))).fold(f32::MAX, f32::min);
            if best.is_none_or(|(least, _)| near > least) {
                best = Some((near, coat));
            }
        }
        let (_, coat) = best.expect("a coat is tried");
        let Lch { l, c, h } = oklch::lch(coat);
        let contrast = between(CONTRAST);
        let middle = (LIGHTNESS.0 + LIGHTNESS.1) / 2.0;
        let face = oklch::color(Lch {
            l: if l > middle {
                l - contrast
            } else {
                l + contrast
            },
            c,
            h: (h + between((-NEIGHBOR, NEIGHBOR))).rem_euclid(1.0),
        });
        taken.push(coat);
        let picked = Picked {
            hex: hex(coat),
            split: vec![hex(face)],
        };
        colors.insert(palette.id.to_owned(), picked);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::catalog::dogs::PALETTES;
    use std::collections::BTreeSet;

    use zootr_content::dog_coat;

    use super::super::pick::{Draft, Mode, Pick, drawn, resolve};
    use super::*;
    use crate::known::flow;
    use crate::paths::model_file;

    /// How far apart any two dogs of a seed are at least: a glance tells
    /// them apart.
    const APART: f32 = 0.1;

    fn all_random() -> Draft {
        let random = |p: &Palette| (p.id.to_owned(), Pick::Mode(Mode::Random));
        PALETTES.iter().map(random).collect()
    }

    fn coats(colors: &Colors) -> Vec<Color> {
        colors
            .values()
            .map(|p| parse_hex(&p.hex).unwrap())
            .collect()
    }

    #[test]
    fn no_two_random_dogs_look_alike_nor_like_one_picked() {
        let mut least = f32::MAX;
        for seed in 0..1000 {
            let mut draft = all_random();
            let picked = Picked::of([200, 60, 60]);
            draft.insert(PALETTES[4].id.to_owned(), Pick::Color(picked.clone()));
            let colors = resolve(&draft, seed).unwrap();
            assert_eq!(colors[PALETTES[4].id], picked);
            let coats = coats(&colors);
            assert_eq!(coats.len(), Dog::ALL.len());
            for (i, &a) in coats.iter().enumerate() {
                for &b in &coats[..i] {
                    least = least.min(oklch::apart(a, b));
                }
            }
        }
        assert!(least >= APART, "{least}");
    }

    #[test]
    fn dogs_drawn_now_stay_apart_from_one_picked() {
        let picked = Picked::of([200, 60, 60]);
        let draft = Draft::from([(PALETTES[0].id.to_owned(), Pick::Color(picked))]);
        let ids: Vec<String> = PALETTES[1..].iter().map(|p| p.id.to_owned()).collect();
        let now = drawn(&ids, draft, 7).unwrap();
        assert!(now.keys().eq(ids.iter().collect::<BTreeSet<_>>()));
        for coat in coats(&now) {
            assert!(oklch::apart(coat, [200, 60, 60]) >= APART);
        }
    }

    #[test]
    fn a_random_face_shows_against_its_coat() {
        for seed in 0..200 {
            for picked in resolve(&all_random(), seed).unwrap().values() {
                let [coat, face] = [&picked.hex, &picked.split[0]].map(|h| parse_hex(h).unwrap());
                assert!(oklch::apart(coat, face) >= APART, "seed {seed}: {picked:?}");
            }
        }
    }

    #[test]
    fn a_painted_dogs_soul_is_drawn_in_its_coat() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let dir = scratch::dir("zootr-dog-souls");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let mut tables = zootr_game::actors::Tables::load(&romfs).unwrap();
        let souls = [Dog::Biscuit, Dog::Richard].map(|dog| *dog.soul().actor);
        (ghosts::OURS.write)(&romfs, &mut builder, &mut tables, &souls).unwrap();
        let game = model_file(flow::ANIMAL_DOG, flow::ANIMAL_DOG);
        let his = dog_coat::brown(&builder.read(&game).unwrap()).unwrap();
        builder.add(&Dog::Biscuit.model(), &his, &game).unwrap();
        let maps = |builder: &ModBuilder, dog: Dog| ghosts::maps(builder, dog.soul()).unwrap();
        let was = [Dog::Biscuit, Dog::Richard].map(|dog| maps(&builder, dog));
        // A coat as dark as its face is light, the other way round from his.
        let picked = Picked {
            hex: hex([20, 20, 60]),
            split: vec![hex([250, 240, 200])],
        };
        let colors = Colors::from([(dog_palette(Dog::Biscuit).id.to_owned(), picked)]);
        super::super::write(&mut builder, &colors, &[]).unwrap();
        assert_ne!(maps(&builder, Dog::Biscuit), was[0]);
        assert_eq!(maps(&builder, Dog::Richard), was[1]);
    }

    #[test]
    fn a_seed_draws_its_dogs_the_same_each_time() {
        let draw = |seed| resolve(&all_random(), seed).unwrap();
        assert_eq!(draw(7), draw(7));
        assert_ne!(draw(7), draw(8));
        assert_eq!(dogs(&draw(7)).len(), Dog::ALL.len());
    }
}
