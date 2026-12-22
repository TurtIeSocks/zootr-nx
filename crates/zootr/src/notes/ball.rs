//! What a note's glass reflects: the glass's reflection ball, painted in
//! the song's color. The game looks it up by which way the glass faces,
//! the ball's middle being toward the camera, and adds it to what's
//! behind. So a face turned to the camera is nearly clear, its rims are
//! bright, and the host ball's brightest highlights flash as it turns.

use ounce_formats::Texture;

use crate::colors::paint::Color;
use crate::colors::{from_linear, to_linear};

/// How much of the song's color the glass shows face on, and how much
/// more at the ball's edge. A fainter face lost the yellows on mist.
const FILL: f32 = 0.14;
const RIM: f32 = 0.7;
/// The light a highlight starts at, in linear light. The host ball's
/// grays below it, kept, turned the glass milky.
const GLINT: f32 = 0.3;
/// The ball's radius in its texture, of half the texture's width, and the
/// part of it the highlights fade out before: past it the host's is white.
const RADIUS: f32 = 0.95;
const FADE: [f32; 2] = [0.91, 0.97];

/// `ball`'s texels painted for a song of `color`.
pub fn paint(ball: &Texture, color: Color) -> Vec<u8> {
    let color = to_linear(color);
    let (w, h) = (ball.width, ball.height);
    let across = |k: usize, size: usize| ((k as f32 + 0.5) / size as f32 * 2.0 - 1.0) / RADIUS;
    (ball.rgba.as_chunks::<4>().0.iter().enumerate())
        .flat_map(|(k, was)| {
            let out = across(k % w, w).hypot(across(k / w, h)).min(1.0);
            let body = FILL + RIM * out.powi(4);
            let shown = ((FADE[1] - out) / (FADE[1] - FADE[0])).clamp(0.0, 1.0);
            let [red, green, blue, alpha] = *was;
            let light = to_linear([red, green, blue]);
            let [r, g, b] = from_linear([0, 1, 2].map(|c| {
                let glint = ((light[c] - GLINT) / (1.0 - GLINT)).max(0.0);
                color[c] * body + glint * shown
            }));
            [r, g, b, alpha]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 64;
    const GREEN: Color = [0, 255, 0];

    /// A ball of one gray, painted green: the texel at `x`, `y`.
    fn painted(gray: u8, x: usize, y: usize) -> [u8; 4] {
        let ball = Texture {
            name: String::new(),
            width: SIZE,
            height: SIZE,
            rgba: [gray, gray, gray, 200].repeat(SIZE * SIZE),
        };
        let at = 4 * (y * SIZE + x);
        paint(&ball, GREEN)[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn the_glass_is_its_songs_color_and_brightest_at_the_rim() {
        let (middle, rim) = (painted(0, 32, 32), painted(0, 2, 32));
        assert_eq!([middle[0], middle[2]], [0, 0]);
        assert!(
            middle[1] > 0 && rim[1] > 2 * middle[1],
            "{middle:?} {rim:?}"
        );
        assert_eq!(middle[3], 200, "the alpha is the host's");
    }

    #[test]
    fn only_the_balls_highlights_are_kept() {
        assert_eq!(painted(120, 32, 32), painted(0, 32, 32), "a gray goes");
        assert_eq!(painted(255, 32, 32)[..3], [255; 3], "white stays");
        assert_eq!(painted(255, 0, 32), painted(0, 0, 32), "none off the ball");
    }
}
