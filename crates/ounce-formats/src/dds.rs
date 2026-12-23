//! A DDS image's first level, decoded: BC1, BC2 and BC3 (by four-character
//! code or DX10 format), and uncompressed 32-bit texels by their masks.

use anyhow::{Context, Result, bail, ensure};
use texture2ddecoder as tex;

use crate::blocks;
use crate::reader::Reader;

/// Where the header keeps the height and width, the pixel format's flags,
/// four-character code, bits per texel and masks, and where texels start.
const HEIGHT: usize = 12;
const WIDTH: usize = 16;
const FLAGS: usize = 80;
const FOUR_CC: usize = 84;
const BITS: usize = 88;
const MASKS: usize = 92;
const DATA: usize = 128;
/// A DX10 header's extra bytes, and its format's.
const DX10: usize = 20;
/// The error for a file that ends before its texels do.
const CUT: &str = "a DDS cut short";
/// The pixel format flag saying the four-character code is set.
const HAS_FOUR_CC: u32 = 0x4;

/// The image's width, height and first level as row-major RGBA8.
pub fn dds_rgba(data: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    ensure!(data.get(..4) == Some(b"DDS "), "not a DDS file");
    let r = Reader(data);
    let (height, width) = (r.offset(HEIGHT)?, r.offset(WIDTH)?);
    let four_cc = data.get(FOUR_CC..FOUR_CC + 4).context("a cut header")?;
    let compressed = r.u32(FLAGS)? & HAS_FOUR_CC != 0;
    let (kind, start) = match (compressed, four_cc) {
        (true, b"DX10") => (dxgi(r.u32(DATA)?)?, DATA + DX10),
        (true, b"DXT1") => (Block::Bc1, DATA),
        (true, b"DXT3") => (Block::Bc2, DATA),
        (true, b"DXT5") => (Block::Bc3, DATA),
        (true, other) => bail!("a DDS in {}", String::from_utf8_lossy(other)),
        (false, _) => return masked(data, width, height),
    };
    let raw = data.get(start..).context("no texels")?;
    let blocks = (width.div_ceil(4)).checked_mul(height.div_ceil(4));
    let bytes = blocks.and_then(|n| n.checked_mul(kind.bytes()));
    ensure!(bytes.is_some_and(|n| n <= raw.len()), CUT);
    let mut pixels = vec![0u32; width * height];
    let decoded = match kind {
        Block::Bc1 => tex::decode_bc1(raw, width, height, &mut pixels),
        Block::Bc2 => tex::decode_bc2(raw, width, height, &mut pixels),
        Block::Bc3 => tex::decode_bc3(raw, width, height, &mut pixels),
    };
    decoded.map_err(|e| anyhow::anyhow!("DDS: {e}"))?;
    let rgba = pixels
        .iter()
        .flat_map(|&p| blocks::from_packed(p))
        .collect();
    Ok((width, height, rgba))
}

enum Block {
    Bc1,
    Bc2,
    Bc3,
}

impl Block {
    /// The bytes its 4x4 texels take.
    fn bytes(&self) -> usize {
        match self {
            Block::Bc1 => 8,
            Block::Bc2 | Block::Bc3 => 16,
        }
    }
}

/// A DX10 header's format, if it's one of the block formats read here.
fn dxgi(format: u32) -> Result<Block> {
    Ok(match format {
        71 | 72 => Block::Bc1,
        74 | 75 => Block::Bc2,
        77 | 78 => Block::Bc3,
        other => bail!("a DDS in DXGI format {other}"),
    })
}

/// Uncompressed 32-bit texels, each channel where its mask says.
fn masked(data: &[u8], width: usize, height: usize) -> Result<(usize, usize, Vec<u8>)> {
    let r = Reader(data);
    let bits = r.u32(BITS)?;
    ensure!(bits == 32, "a DDS of {bits}-bit texels");
    let masks: Vec<u32> = (0..4)
        .map(|k| r.u32(MASKS + 4 * k))
        .collect::<Result<_>>()?;
    for &mask in &masks {
        let channel = mask.checked_shr(mask.trailing_zeros()).unwrap_or(0);
        ensure!(
            matches!(channel, 0 | 0xff),
            "a DDS channel of mask {mask:#x}"
        );
    }
    let texels = width.checked_mul(height).and_then(|n| n.checked_mul(4));
    let texels = texels
        .and_then(|n| data.get(DATA..)?.get(..n))
        .context(CUT)?;
    let mut rgba = Vec::with_capacity(texels.len());
    for &texel in texels.as_chunks().0 {
        let texel = u32::from_le_bytes(texel);
        for (k, &mask) in masks.iter().enumerate() {
            rgba.push(match mask {
                0 if k == 3 => 0xff,
                0 => 0,
                m => ((texel & m) >> m.trailing_zeros()) as u8,
            });
        }
    }
    Ok((width, height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DDS header of `width` × `height`, its pixel format `flags`, code
    /// and masks, then `texels`.
    fn dds(
        width: u32,
        height: u32,
        flags: u32,
        code: &[u8; 4],
        masks: [u32; 4],
        texels: &[u8],
    ) -> Vec<u8> {
        let mut out = vec![0u8; DATA];
        out[..4].copy_from_slice(b"DDS ");
        out[HEIGHT..HEIGHT + 4].copy_from_slice(&height.to_le_bytes());
        out[WIDTH..WIDTH + 4].copy_from_slice(&width.to_le_bytes());
        out[FLAGS..FLAGS + 4].copy_from_slice(&flags.to_le_bytes());
        out[FOUR_CC..FOUR_CC + 4].copy_from_slice(code);
        out[BITS..BITS + 4].copy_from_slice(&32u32.to_le_bytes());
        for (k, m) in masks.iter().enumerate() {
            out[MASKS + 4 * k..][..4].copy_from_slice(&m.to_le_bytes());
        }
        out.extend_from_slice(texels);
        out
    }

    #[test]
    fn masked_texels_read_by_their_masks() {
        // One texel stored B, G, R, A.
        let file = dds(
            1,
            1,
            0x41,
            &[0; 4],
            [0xff_0000, 0xff00, 0xff, 0xff00_0000],
            &[10, 20, 30, 40],
        );
        assert_eq!(dds_rgba(&file).unwrap(), (1, 1, vec![30, 20, 10, 40]));
    }

    #[test]
    fn a_bc1_block_decodes() {
        // Colour 0 pure red, colour 1 black, every texel index 0.
        let block = [0x00, 0xf8, 0, 0, 0, 0, 0, 0];
        let file = dds(4, 4, HAS_FOUR_CC, b"DXT1", [0; 4], &block);
        let (w, h, rgba) = dds_rgba(&file).unwrap();
        assert_eq!((w, h), (4, 4));
        assert_eq!(&rgba[..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn other_formats_are_refused() {
        assert!(dds_rgba(b"PNG").is_err());
        let file = dds(4, 4, HAS_FOUR_CC, b"ATI2", [0; 4], &[0; 16]);
        assert!(dds_rgba(&file).unwrap_err().to_string().contains("ATI2"));
    }

    #[test]
    fn a_header_that_asks_for_more_than_the_file_holds_is_refused() {
        // A size no memory holds, whichever way its texels are kept.
        let huge = dds(u32::MAX, u32::MAX, HAS_FOUR_CC, b"DXT1", [0; 4], &[0; 8]);
        assert!(dds_rgba(&huge).is_err());
        let huge = dds(u32::MAX, u32::MAX, 0x41, &[0; 4], [0xff; 4], &[0; 4]);
        assert!(dds_rgba(&huge).is_err());
        // Two blocks' texels, one block's bytes.
        let short = dds(8, 4, HAS_FOUR_CC, b"DXT1", [0; 4], &[0; 8]);
        assert!(dds_rgba(&short).is_err());
    }

    #[test]
    fn a_channel_of_more_than_eight_bits_is_refused() {
        let masks = [0x3ff, 0xf_fc00, 0x3ff0_0000, 0xc000_0000];
        let file = dds(1, 1, 0x41, &[0; 4], masks, &[0; 4]);
        assert!(dds_rgba(&file).is_err());
    }
}
