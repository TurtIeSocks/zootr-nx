//! The stored forms of vertex values: packed normals and tangents, half
//! floats and 16-bit unorms and snorms, and the [`Slot`] a vertex holds
//! an attribute's in.

use anyhow::{Context, Result, bail, ensure};

use crate::reader::Reader;

/// A normal or tangent as stored: x, y and z in 10 signed bits each, over
/// 511, and w (a tangent's handedness) in the top 2.
pub fn unpack(packed: u32) -> [f32; 4] {
    let signed = |shift: u32, bits: u32| {
        let v = (packed >> shift) & ((1 << bits) - 1);
        (v as i32) << (32 - bits) >> (32 - bits)
    };
    let xyz = |shift| (signed(shift, 10) as f32 / 511.0).max(-1.0);
    [xyz(0), xyz(10), xyz(20), signed(30, 2) as f32]
}

/// [`unpack`]'s inverse, each value rounded.
pub fn pack(v: [f32; 4]) -> u32 {
    let field = |f: f32, scale: f32, bits: u32| {
        let max = (1 << (bits - 1)) - 1;
        ((f * scale).round() as i32).clamp(-max, max) as u32 & ((1 << bits) - 1)
    };
    field(v[0], 511.0, 10)
        | field(v[1], 511.0, 10) << 10
        | field(v[2], 511.0, 10) << 20
        | field(v[3], 1.0, 2) << 30
}

/// The attribute formats the game's models use for floats: three and two
/// of them, four and two halves, two 16-bit unorms or snorms, 10:10:10:2
/// snorms, and four 8-bit unorms (colours).
pub(super) const FLOAT3: u32 = 0x1805;
pub(super) const FLOAT2: u32 = 0x1705;
pub(super) const HALF4: u32 = 0x1505;
pub(super) const HALF2: u32 = 0x1205;
pub(super) const UNORM16X2: u32 = 0x1201;
pub(super) const SNORM16X2: u32 = 0x1202;
pub(super) const SNORM10X3_2: u32 = 0xe02;
const UNORM8X4: u32 = 0xb01;

/// One attribute of a vertex: where it sits and its format. A vertex is
/// given by the byte it starts at, or as its own bytes to write in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slot {
    pub offset: usize,
    pub format: u32,
}

impl Slot {
    /// Its values in the vertex at `at` as up to four floats, the missing
    /// ones 0.
    pub(super) fn floats(self, r: &Reader, at: usize) -> Result<[f32; 4]> {
        let at = at + self.offset;
        let float = |k: usize| r.f32(at + 4 * k);
        let half = |k: usize| Ok::<_, anyhow::Error>(from_half(r.u16(at + 2 * k)?));
        let unorm = |k: usize| Ok::<_, anyhow::Error>(r.u16(at + 2 * k)? as f32 / 65535.0);
        let snorm = |k: usize| {
            let v = r.u16(at + 2 * k)? as i16;
            Ok::<_, anyhow::Error>((v as f32 / 32767.0).max(-1.0))
        };
        Ok(match self.format {
            FLOAT3 => [float(0)?, float(1)?, float(2)?, 0.0],
            FLOAT2 => [float(0)?, float(1)?, 0.0, 0.0],
            HALF4 => [half(0)?, half(1)?, half(2)?, half(3)?],
            HALF2 => [half(0)?, half(1)?, 0.0, 0.0],
            UNORM16X2 => [unorm(0)?, unorm(1)?, 0.0, 0.0],
            SNORM16X2 => [snorm(0)?, snorm(1)?, 0.0, 0.0],
            SNORM10X3_2 => unpack(r.u32(at)?),
            UNORM8X4 => r.u32(at)?.to_le_bytes().map(|b| b as f32 / 255.0),
            other => bail!("no floats in format {other:#x}"),
        })
    }

    /// The first three of [`Self::floats`]: a position.
    pub(super) fn point(self, r: &Reader, at: usize) -> Result<[f32; 3]> {
        let [x, y, z, _] = self.floats(r, at)?;
        Ok([x, y, z])
    }

    /// `values` written over its first ones in the vertex `raw`. What it
    /// holds past them (a half position's fourth) stays.
    pub(super) fn set_floats(self, raw: &mut [u8], values: &[f32]) -> Result<()> {
        let mut at = self.offset;
        let mut put = |bytes: &[u8]| {
            raw[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
        };
        for &v in values {
            match self.format {
                FLOAT3 | FLOAT2 => put(&v.to_le_bytes()),
                HALF4 | HALF2 => put(&to_half(v)?.to_le_bytes()),
                UNORM16X2 => put(&((v.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes()),
                SNORM16X2 => put(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()),
                other => bail!("no floats to write in format {other:#x}"),
            }
        }
        Ok(())
    }

    /// How many bytes it takes in a vertex, 0 in a format nothing here
    /// reads or writes.
    pub(super) fn width(self) -> usize {
        match self.format >> 8 {
            0x02 => 1,
            0x09 | 0x0a => 2,
            0x0b | 0x0e | 0x12 => 4,
            0x15 | 0x17 => 8,
            0x18 => 12,
            _ => 0,
        }
    }

    /// How many whole numbers a skin attribute holds, and each one's bytes.
    fn shape(self) -> Result<(usize, usize)> {
        Ok(match self.format >> 8 {
            0x02 => (1, 1),
            0x09 => (2, 1),
            0x0b => (4, 1),
            0x0a => (1, 2),
            0x12 => (2, 2),
            0x15 => (4, 2),
            _ => bail!("no whole numbers in format {:#x}", self.format),
        })
    }

    /// How many whole numbers it holds.
    pub(super) fn count(self) -> Result<usize> {
        Ok(self.shape()?.0)
    }

    /// The largest whole number it can hold: a weight's whole.
    pub(super) fn whole(self) -> Result<u32> {
        Ok(if self.shape()?.1 == 1 { 0xff } else { 0xffff })
    }

    /// Its whole numbers in the vertex at `at`, those past its count 0.
    pub(super) fn ints(self, r: &Reader, at: usize) -> Result<[u32; 4]> {
        let (count, width) = self.shape()?;
        let mut out = [0; 4];
        for (k, v) in out.iter_mut().enumerate().take(count) {
            let at = at + self.offset + width * k;
            *v = match width {
                1 => r.u8(at)?.into(),
                _ => r.u16(at)?.into(),
            };
        }
        Ok(out)
    }

    /// `values`, as many as it holds, written over it in the vertex `raw`.
    pub(super) fn set_ints(self, raw: &mut [u8], values: &[u32]) -> Result<()> {
        let (count, width) = self.shape()?;
        ensure!(
            values.len() == count,
            "{} values for {count} components",
            values.len()
        );
        for (k, &v) in values.iter().enumerate() {
            let at = self.offset + width * k;
            match width {
                1 => raw[at] = u8::try_from(v).context("past a byte")?,
                _ => raw[at..at + 2].copy_from_slice(&u16::try_from(v)?.to_le_bytes()),
            }
        }
        Ok(())
    }
}

/// A half float's value.
fn from_half(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exp, mantissa) = ((h >> 10) & 0x1f, (h & 0x3ff) as f32);
    match exp {
        0 => sign * mantissa * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        e => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

/// `f` as a half float, rounded. Too small for a normal half, it's a
/// subnormal one (steps of 2^-24, rounding up into the smallest normal);
/// too big, an error.
fn to_half(f: f32) -> Result<u16> {
    let bits = f.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    if f.abs() < 2f32.powi(-14) {
        return Ok(sign | (f.abs() * 2f32.powi(24)).round() as u16);
    }
    // From here up it's nearer the next step, which is infinity's.
    ensure!(f.abs() < 65520.0, "{f} is past a half");
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    // A carry out of the mantissa rounds up into the exponent, as it should.
    Ok(sign | (((exp as u32) << 10) + (mantissa >> 13) + ((mantissa >> 12) & 1)) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_normals_round_trip() {
        for packed in [0x4000_0000_u32, 0x7fd8_6abc, 0xc19f_8241, 0x5fff_fdff] {
            assert_eq!(pack(unpack(packed)), packed, "{packed:#x}");
        }
        assert_eq!(unpack(pack([1.0, -1.0, 0.0, -1.0])), [1.0, -1.0, 0.0, -1.0]);
    }

    #[test]
    fn halves_round_trip() {
        for h in [
            0x0000, 0x3c00, 0x2283, 0xa283, 0x1c00, 0x7bff, 0x0001, 0x8314,
        ] {
            assert_eq!(to_half(from_half(h)).unwrap(), h, "{h:#x}");
        }
        assert_eq!(from_half(0x3c00), 1.0);
        assert_eq!(to_half(0.013).unwrap(), 0x22a8);
        assert_eq!(to_half(1e-6).unwrap(), 17);
        assert_eq!(to_half(-4.7e-5).unwrap(), 0x8000 | 789);
        assert_eq!(from_half(to_half(6.103e-5).unwrap()), 2f32.powi(-14));
        assert_eq!(to_half(1e-9).unwrap(), 0);
        assert!(to_half(70000.0).is_err());
    }

    #[test]
    fn a_slot_reads_back_the_floats_it_writes() {
        for (format, values) in [
            (FLOAT3, &[0.1, -2.0, 3.5][..]),
            (HALF4, &[0.5, -2.0, 3.5]),
            (FLOAT2, &[0.1, 0.2]),
            (HALF2, &[0.25, -8.0]),
            (UNORM16X2, &[0.0, 1.0]),
            (SNORM16X2, &[-1.0, 1.0]),
        ] {
            let slot = Slot { offset: 2, format };
            let mut raw = [9; 16];
            slot.set_floats(&mut raw, values).unwrap();
            // Behind another vertex of three bytes.
            let data = [&[0; 3][..], &raw].concat();
            let read = slot.floats(&Reader(&data), 3).unwrap();
            assert_eq!(&read[..values.len()], values, "{format:#x}");
            assert_eq!(raw[..2], [9; 2], "{format:#x}");
        }
    }

    #[test]
    fn a_half_position_keeps_its_fourth_value() {
        let slot = Slot {
            offset: 0,
            format: HALF4,
        };
        let mut raw = [7; 8];
        slot.set_floats(&mut raw, &[1.0; 3]).unwrap();
        assert_eq!(raw, [0, 0x3c, 0, 0x3c, 0, 0x3c, 7, 7]);
    }

    #[test]
    fn slots_know_their_whole_numbers() {
        let shape = |format| Slot { offset: 0, format }.shape().unwrap();
        assert_eq!(shape(0xb03), (4, 1));
        assert_eq!(shape(0x1503), (4, 2));
        assert_eq!(shape(0x203), (1, 1));
        let mut raw = vec![0u8; 10];
        let s = Slot {
            offset: 2,
            format: 0x1503,
        };
        s.set_ints(&mut raw, &[1, 2, 300, 4]).unwrap();
        assert_eq!(s.ints(&Reader(&raw), 0).unwrap(), [1, 2, 300, 4]);
    }

    #[test]
    fn a_value_that_rounds_past_the_largest_half_is_refused() {
        assert_eq!(to_half(65519.0).unwrap(), 0x7bff);
        assert!(to_half(65520.0).is_err());
        assert!(to_half(-65520.0).is_err());
    }
}
