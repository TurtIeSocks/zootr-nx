//! The dogs: Richard, and the Market's strays by the names a seed gives them.
//! The strays share two coats, so each colored dog's goes on a copy, named by
//! a model of its own.

use zootr_ids::dogs::Dog;

use super::*;
use crate::paint::Cut;

/// What each palette's id begins with, its dog's word after it.
const PREFIX: &str = "dog-";

/// The dog palette `id` colors.
pub fn dog(id: &str) -> Option<Dog> {
    Dog::from_word(id.strip_prefix(PREFIX)?)
}

const FACE: u8 = 1;
const KEPT: u8 = 2;

/// The coat's pieces, from where each part of the model has its UVs (`probe
/// uvs`). What's in no box is the coat's: the body, belly, legs and tail.
const PIECES: Cut = &[
    // The four paw pads.
    ([299, 6, 325, 32], KEPT),
    ([383, 6, 407, 32], KEPT),
    ([298, 132, 325, 158], KEPT),
    ([382, 132, 410, 158], KEPT),
    // The eyeballs, then the mouth and tongue.
    ([244, 0, 298, 50], KEPT),
    ([411, 0, 512, 100], KEPT),
    ([422, 307, 456, 332], KEPT),
    // The head, the ears and the beard, its strips on the left.
    ([290, 170, 512, 512], FACE),
    ([0, 330, 82, 512], FACE),
    ([78, 392, 222, 466], FACE),
    ([412, 100, 450, 170], FACE),
];

/// A palette for each dog, on a copy of coat `$coat`, whose own colors are
/// `$vanilla`.
macro_rules! dogs {
    ($($coat:ident $vanilla:ident {
        $($TEX:ident = $Dog:ident, $id:literal, $label:literal;)+
    })+) => {
        $($(const $TEX: Tex = Tex {
            copy: Some(SharedPaint {
                mark: Dog::$Dog.mark(),
                models: Models::Named(path_of!(Dog::$Dog.model())),
                aliases: &[],
            }),
            ..$coat
        };)+)+

        pub const PALETTES: &[Palette] = &[$($(Palette {
            id: $id,
            label: $label,
            group: Group::Dogs,
            vanilla: &$vanilla,
            names: &["Coat", "Face"],
            writes: &[
                dye(&$TEX, Part::ALL.piece(PIECES, 0), $vanilla[0]),
                dye(&$TEX, Part::ALL.piece(PIECES, FACE), $vanilla[1]).at(1),
            ],
        },)+)+];
    };
}

const BROWN_DOG: [Color; 2] = [[76, 65, 63], [82, 69, 65]];
const WHITE_DOG: [Color; 2] = [[178, 175, 166], [189, 185, 174]];

dogs! {
    DOG_BROWN BROWN_DOG {
        BISCUIT = Biscuit, "dog-biscuit", "Biscuit";
        MOCHI = Mochi, "dog-mochi", "Mochi";
        PRETZEL = Pretzel, "dog-pretzel", "Pretzel";
        MAPLE = Maple, "dog-maple", "Maple";
        PUDDING = Pudding, "dog-pudding", "Pudding";
        CROISSANT = Croissant, "dog-croissant", "Croissant";
        BEANS = Beans, "dog-beans", "Beans";
        PICKLE = Pickle, "dog-pickle", "Pickle";
    }
    DOG_WHITE WHITE_DOG {
        DUMPLING = Dumpling, "dog-dumpling", "Dumpling";
        NOODLE = Noodle, "dog-noodle", "Noodle";
        WAFFLES = Waffles, "dog-waffles", "Waffles";
        RICHARD = Richard, "dog-richard", "Richard";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::{Picked, jobs, paint_jobs};
    use crate::known::actor;

    /// The mouth, nose and pads stay as the game has them, and nothing else.
    #[test]
    fn a_painted_dog_keeps_its_tongue_nose_and_pads() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        for palette in [&PALETTES[0], &PALETTES[8]] {
            let texture = palette.writes[0].texture().unwrap();
            let was = texture.texels(&romfs.read(texture.path()).unwrap());
            let was = was.unwrap().rgba;
            let mut now = was.clone();
            let teal = Picked::of([20, 200, 190]);
            paint_jobs(&mut now, &jobs(palette, &teal).unwrap(), true).unwrap();
            let kept = Part::ALL.piece(PIECES, KEPT);
            assert!(kept.texels(&now).eq(kept.texels(&was)), "{}", palette.id);
            for piece in [0, FACE] {
                let part = Part::ALL.piece(PIECES, piece);
                let blue = part.texels(&now).filter(|px| px[2] > px[0]).count();
                assert_eq!(blue, part.texels(&was).count(), "{} {piece}", palette.id);
            }
        }
    }

    #[test]
    fn every_dog_has_a_palette_on_its_own_coat() {
        let dogs: Vec<Dog> = PALETTES.iter().filter_map(|p| dog(p.id)).collect();
        assert_eq!(dogs, Dog::ALL);
        for (palette, dog) in PALETTES.iter().zip(dogs) {
            assert_eq!(palette.label.to_lowercase(), dog.word());
            let brown = dog
                .stray()
                .is_some_and(|s| s.actor == actor::ANIMAL_DOG_BROWN);
            let vanilla = if brown { BROWN_DOG } else { WHITE_DOG };
            assert_eq!(palette.vanilla, vanilla, "{dog}");
        }
    }
}
