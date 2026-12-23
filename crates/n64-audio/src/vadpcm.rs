//! VADPCM, the N64's sample codec, decoded as the game's audio microcode
//! does it: frames of 16 samples, each a header byte (scale above,
//! predictor below) and 4-bit (9-byte frames) or 2-bit (5-byte) residuals,
//! predicted in two halves of 8 from the codebook.

use anyhow::{Result, bail, ensure};

/// A predictor's coefficients, `order` rows of 8 for each predictor.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub order: usize,
    pub predictors: usize,
    pub coefs: Vec<i16>,
}

/// How a sample's frames are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// 9-byte frames, 4-bit residuals.
    Adpcm,
    /// 5-byte frames, 2-bit residuals.
    Small,
}

impl Codec {
    pub fn frame_bytes(self) -> usize {
        match self {
            Codec::Adpcm => 9,
            Codec::Small => 5,
        }
    }
}

/// Every whole frame of `data` decoded, from a silent start. With `tail`,
/// the last frame is one the sample ends inside, its other bytes the next
/// sample's: one naming a predictor past the book reads leftover memory on
/// the console, which nothing here can know, so it predicts nothing.
pub fn decode(codec: Codec, data: &[u8], book: &Book, tail: bool) -> Result<Vec<i16>> {
    ensure!(
        book.order == 2,
        "a codebook of order {} (the game's are 2)",
        book.order
    );
    ensure!(
        book.coefs.len() >= book.predictors * 16,
        "a codebook shorter than its {} predictors",
        book.predictors
    );
    let mut out = Vec::with_capacity(data.len() / codec.frame_bytes() * 16);
    let mut last = [0i16; 2];
    let frames = data.len() / codec.frame_bytes();
    for (i, frame) in data.chunks_exact(codec.frame_bytes()).enumerate() {
        let (head, body) = (frame[0], &frame[1..]);
        let p = usize::from(head & 0xF);
        let coefs = match book.coefs.get(p * 16..p * 16 + 16) {
            Some(c) if p < book.predictors => c,
            _ if tail && i + 1 == frames => &[0; 16],
            _ => bail!("frame names predictor {p} of {}", book.predictors),
        };
        out.extend(self::frame(codec, head, body, coefs, &mut last));
    }
    Ok(out)
}

/// A frame's 16 samples from its header, its residuals and the
/// coefficients of the predictor it names. `last` is the two samples
/// before it, then its own last two.
pub(super) fn frame(
    codec: Codec,
    head: u8,
    body: &[u8],
    coefs: &[i16],
    last: &mut [i16; 2],
) -> [i16; 16] {
    let mut out = residuals(codec, head >> 4, body);
    for half in out.as_chunks_mut::<8>().0 {
        *half = predict(half, coefs, *last);
        *last = [half[6], half[7]];
    }
    out
}

/// A frame's 16 residuals, each shifted up to the top of 16 bits, then
/// down by what its scale leaves: the microcode caps the scale, so a
/// residual never rises past its top bit.
fn residuals(codec: Codec, scale: u8, body: &[u8]) -> [i16; 16] {
    let bits = match codec {
        Codec::Adpcm => 4,
        Codec::Small => 2,
    };
    let down = (16 - bits as u32).saturating_sub(u32::from(scale));
    let mut out = [0i16; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        let at = i * bits;
        let byte = body[at / 8];
        let raw = (byte << (at % 8)) & !(0xFF >> bits);
        *slot = i16::from_be_bytes([raw, 0]) >> down;
    }
    out
}

/// Eight samples from eight residuals, the two samples before them and a
/// predictor's two rows of coefficients.
fn predict(residuals: &[i16], coefs: &[i16], last: [i16; 2]) -> [i16; 8] {
    let (first, second) = coefs.split_at(8);
    let mut out = [0i16; 8];
    for i in 0..8 {
        let mut acc = i32::from(residuals[i]) << 11;
        acc += i32::from(first[i]) * i32::from(last[0]) + i32::from(second[i]) * i32::from(last[1]);
        for j in 0..i {
            acc += i32::from(second[i - 1 - j]) * i32::from(residuals[j]);
        }
        out[i] = (acc >> 11).clamp(i16::MIN.into(), i16::MAX.into()) as i16;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Book {
        Book {
            order: 2,
            predictors: 1,
            coefs: vec![0; 16],
        }
    }

    #[test]
    fn with_no_prediction_a_frame_is_its_residuals_scaled() {
        // Scale 2: each 4-bit residual times 4. 0x7 is 7, 0x8 is -8.
        let mut frame = vec![0x20];
        frame.extend([0x78, 0x10, 0xF0, 0, 0, 0, 0, 0x01]);
        let out = decode(Codec::Adpcm, &frame, &flat(), false).unwrap();
        assert_eq!(out.len(), 16);
        assert_eq!(&out[..6], &[28, -32, 4, 0, -4, 0]);
        assert_eq!(out[15], 4);
    }

    #[test]
    fn a_scale_past_twelve_stops_at_the_top_bit() {
        // The microcode caps the shift: scale 13 reads as 12.
        let frame = [0xD0, 0x10, 0, 0, 0, 0, 0, 0, 0];
        let out = decode(Codec::Adpcm, &frame, &flat(), false).unwrap();
        assert_eq!(out[0], 1 << 12);
    }

    #[test]
    fn small_frames_hold_sixteen_two_bit_residuals() {
        // Scale 0 reads 2-bit residuals at the top of 16 bits, shifted down
        // by 14: 01 is 1, 11 is -1, 10 is -2.
        let frame = [0x00, 0b01_11_10_00, 0, 0, 0b0000_0001];
        let out = decode(Codec::Small, &frame, &flat(), false).unwrap();
        assert_eq!(&out[..4], &[1, -1, -2, 0]);
        assert_eq!(out[15], 1);
    }

    #[test]
    fn prediction_carries_the_last_two_samples_and_earlier_residuals() {
        // First row 2048 (one times the sample two back), second row 1024
        // at its head (a half of the sample one back, and of each earlier
        // residual in turn).
        let mut coefs = vec![0; 16];
        coefs[..8].fill(2048);
        coefs[8] = 1024;
        let book = Book {
            order: 2,
            predictors: 1,
            coefs,
        };
        let last = [100, 40];
        let res = [8, 0, 0, 0, 0, 0, 0, 0];
        let out = predict(&res, &book.coefs, last);
        // out[0] = 8 + 100 + 40/2; out[1] = 0 + 100 + 8/2, the second row
        // reaching the one-back sample only at its head.
        assert_eq!(out[0], 128);
        assert_eq!(out[1], 104);
    }

    #[test]
    fn a_predictor_past_the_book_is_refused_but_in_a_tail() {
        let frame = [0x01, 0x10, 0, 0, 0, 0, 0, 0, 0];
        assert!(decode(Codec::Adpcm, &frame, &flat(), false).is_err());
        let two = [frame, frame].concat();
        assert!(decode(Codec::Adpcm, &two, &flat(), true).is_err());
        let mut tail = [0u8; 9].to_vec();
        tail.extend(frame);
        let out = decode(Codec::Adpcm, &tail, &flat(), true).unwrap();
        assert_eq!(out[16], 1);
    }
}
