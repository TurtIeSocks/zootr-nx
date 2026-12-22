//! Yaz0, the N64 game's file compression: the `code` file that holds the
//! audio tables is kept in it.

use anyhow::{Result, bail, ensure};

/// `data` decompressed. Each group byte's bits, high first, say whether
/// the next item is a literal byte (1) or a copy of earlier output (0).
pub fn decompress(data: &[u8]) -> Result<Vec<u8>> {
    ensure!(data.starts_with(b"Yaz0"), "not Yaz0");
    ensure!(data.len() >= 16, "Yaz0 header cut short");
    let size = u32::from_be_bytes(data[4..8].try_into()?) as usize;
    let mut out = Vec::with_capacity(size);
    let mut at = 16;
    let mut next = || -> Result<usize> {
        let Some(&b) = data.get(at) else {
            bail!("Yaz0 data ends early");
        };
        at += 1;
        Ok(usize::from(b))
    };
    while out.len() < size {
        let group = next()?;
        for bit in (0..8).rev() {
            if out.len() >= size {
                break;
            }
            if group >> bit & 1 == 1 {
                out.push(next()? as u8);
                continue;
            }
            let (a, b) = (next()?, next()?);
            let back = ((a & 0xF) << 8 | b) + 1;
            let len = match a >> 4 {
                0 => next()? + 0x12,
                n => n + 2,
            };
            ensure!(back <= out.len(), "Yaz0 copy reaches before the start");
            for _ in 0..len {
                out.push(out[out.len() - back]);
            }
        }
    }
    out.truncate(size);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(size: u32) -> Vec<u8> {
        let mut out = b"Yaz0".to_vec();
        out.extend(size.to_be_bytes());
        out.extend([0; 8]);
        out
    }

    #[test]
    fn literals_and_both_copy_lengths_rebuild_the_text() {
        // "abc", then a short copy of 3 from 3 back, then a long copy of 20
        // from 6 back.
        let mut data = header(26);
        data.extend([
            0b1110_0000,
            b'a',
            b'b',
            b'c',
            0x10,
            0x02,
            0x00,
            0x05,
            20 - 0x12,
        ]);
        let out = decompress(&data).unwrap();
        assert_eq!(out, b"abcabcabcabcabcabcabcabcab");
    }

    #[test]
    fn a_copy_before_the_start_is_refused() {
        let mut data = header(4);
        data.extend([0x00, 0x10, 0x05]);
        assert!(decompress(&data).is_err());
    }
}
