//! A font: the instruments, drums and sound effects a sequence plays, each
//! pointing at its samples, their loops and codebooks, and an envelope.
//! Every pointer inside a font counts from the font's start.

use anyhow::{Context, Result, bail, ensure};

use super::vadpcm::{Book, Codec};

/// The most points an envelope may have before its end.
const ENVELOPE_POINTS: usize = 64;

/// A font, as its table entry and bytes describe it.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub instruments: Vec<Option<Instrument>>,
    pub drums: Vec<Option<Drum>>,
    pub effects: Vec<Option<Tuned>>,
}

/// An instrument: three samples split by note, the normal one always there.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    /// The notes below `low_top` play `low`, above `high_bottom` `high`.
    pub low_top: u8,
    pub high_bottom: u8,
    /// The release rate's index into the game's decay table.
    pub release: u8,
    pub envelope: Envelope,
    pub low: Option<Tuned>,
    pub normal: Tuned,
    pub high: Option<Tuned>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drum {
    pub release: u8,
    pub pan: u8,
    pub tuned: Tuned,
    pub envelope: Envelope,
}

/// A sample and the pitch it plays at: `tuning` is its rate over the
/// output's at the note it was made for.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuned {
    pub sample: Sample,
    pub tuning: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub codec: Codec,
    /// The sample bank its data sits in, and where, in bytes.
    pub bank: u8,
    pub at: u32,
    pub size: u32,
    pub looped: Loop,
    pub book: Book,
}

/// Where a sample loops, in samples: from `start` to `end`, `count` times
/// (`None` forever), or no loop when `count` is 0. `state` holds the
/// decoder's last samples at `start`, for a loop that starts mid-frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub start: u32,
    pub end: u32,
    pub count: Option<u32>,
    pub state: Option<[i16; 16]>,
}

/// An envelope's points: (delay, value), ending at a delay of 0 (stop),
/// -1 (hold), -2 (go to the point `value`) or -3 (start over).
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope(pub Vec<(i16, i16)>);

/// How many of each a font holds, and its sample banks.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub instruments: usize,
    pub drums: usize,
    pub effects: usize,
    /// Samples marked for the first bank read from `banks.0`, the second
    /// from `banks.1`.
    pub banks: (u8, u8),
}

/// The font in `data`, laid out as `shape` says.
pub fn read(data: &[u8], shape: Shape) -> Result<Font> {
    let r = Reader(data);
    let (drums, effects) = (r.u32(0)?, r.u32(4)?);
    let instruments = (0..shape.instruments)
        .map(|i| {
            let at = r.u32(8 + 4 * i)?;
            (at != 0)
                .then(|| instrument(&r, at, shape).with_context(|| format!("instrument {i}")))
                .transpose()
        })
        .collect::<Result<_>>()?;
    let drums = (0..shape.drums)
        .map(|i| {
            let at = r.u32(drums as usize + 4 * i)?;
            (at != 0)
                .then(|| drum(&r, at, shape).with_context(|| format!("drum {i}")))
                .transpose()
        })
        .collect::<Result<_>>()?;
    let effects = (0..shape.effects)
        .map(|i| tuned(&r, effects + 8 * i as u32, shape).with_context(|| format!("effect {i}")))
        .collect::<Result<_>>()?;
    Ok(Font {
        instruments,
        drums,
        effects,
    })
}

fn instrument(r: &Reader, at: u32, shape: Shape) -> Result<Instrument> {
    let at = at as usize;
    let normal = tuned(r, at as u32 + 16, shape)?.context("no normal sample")?;
    Ok(Instrument {
        low_top: r.u8(at + 1)?,
        high_bottom: r.u8(at + 2)?,
        release: r.u8(at + 3)?,
        envelope: envelope(r, r.u32(at + 4)?)?,
        low: tuned(r, at as u32 + 8, shape)?,
        normal,
        high: tuned(r, at as u32 + 24, shape)?,
    })
}

fn drum(r: &Reader, at: u32, shape: Shape) -> Result<Drum> {
    let at = at as usize;
    Ok(Drum {
        release: r.u8(at)?,
        pan: r.u8(at + 1)?,
        tuned: tuned(r, at as u32 + 4, shape)?.context("no sample")?,
        envelope: envelope(r, r.u32(at + 12)?)?,
    })
}

/// The tuned sample at `at`, or none when its sample pointer is 0.
fn tuned(r: &Reader, at: u32, shape: Shape) -> Result<Option<Tuned>> {
    let at = at as usize;
    let sample_at = r.u32(at)?;
    if sample_at == 0 {
        return Ok(None);
    }
    Ok(Some(Tuned {
        sample: sample(r, sample_at, shape).context("sample")?,
        tuning: f32::from_bits(r.u32(at + 4)?),
    }))
}

/// A sample's head: codec (4 bits), medium (2), two flags, size (24), then
/// its data's place in the bank and pointers to its loop and codebook.
fn sample(r: &Reader, at: u32, shape: Shape) -> Result<Sample> {
    let at = at as usize;
    let head = r.u32(at)?;
    let codec = match head >> 28 {
        0 => Codec::Adpcm,
        3 => Codec::Small,
        n => bail!("codec {n}, which the game's music doesn't use"),
    };
    let bank = match head >> 26 & 3 {
        0 => shape.banks.0,
        1 => shape.banks.1,
        n => bail!("medium {n}, which the game's music doesn't use"),
    };
    let looped = r.u32(at + 8)? as usize;
    let count = r.u32(looped + 8)?;
    let state = (count != 0)
        .then(|| -> Result<_> {
            let mut s = [0i16; 16];
            for (i, v) in s.iter_mut().enumerate() {
                *v = r.i16(looped + 16 + 2 * i)?;
            }
            Ok(s)
        })
        .transpose()?;
    let book = r.u32(at + 12)? as usize;
    let (order, predictors) = (r.u32(book)? as usize, r.u32(book + 4)? as usize);
    ensure!(
        order <= 8 && predictors <= 16,
        "a codebook {order} by {predictors}"
    );
    let coefs = (0..order * predictors * 8)
        .map(|i| r.i16(book + 8 + 2 * i))
        .collect::<Result<_>>()?;
    Ok(Sample {
        codec,
        bank,
        at: r.u32(at + 4)?,
        size: head & 0xFF_FFFF,
        looped: Loop {
            start: r.u32(looped)?,
            end: r.u32(looped + 4)?,
            count: (count != u32::MAX).then_some(count),
            state,
        },
        book: Book {
            order,
            predictors,
            coefs,
        },
    })
}

fn envelope(r: &Reader, at: u32) -> Result<Envelope> {
    let mut points = Vec::new();
    for i in 0..ENVELOPE_POINTS {
        let at = at as usize + 4 * i;
        let point = (r.i16(at)?, r.i16(at + 2)?);
        points.push(point);
        if point.0 <= 0 {
            return Ok(Envelope(points));
        }
    }
    bail!("an envelope at {at:#x} with no end in {ENVELOPE_POINTS} points")
}

/// Big-endian reads that refuse to run past the font.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N]> {
        let end = at.checked_add(N).context("a pointer past any font")?;
        let slice = self
            .0
            .get(at..end)
            .with_context(|| format!("{at:#x} is past the font's {:#x} bytes", self.0.len()))?;
        Ok(slice.try_into()?)
    }

    fn u8(&self, at: usize) -> Result<u8> {
        Ok(self.bytes::<1>(at)?[0])
    }

    fn i16(&self, at: usize) -> Result<i16> {
        Ok(i16::from_be_bytes(self.bytes(at)?))
    }

    fn u32(&self, at: usize) -> Result<u32> {
        Ok(u32::from_be_bytes(self.bytes(at)?))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A font of one instrument (normal sample only, looping forever from
    /// 16 to 32), one drum on the same sample and one effect slot left
    /// empty. Its sample's data sits at 0x40 in bank 1, 18 bytes.
    pub fn fixture() -> Vec<u8> {
        let mut f = vec![0u8; 0x100];
        let put = |f: &mut Vec<u8>, at: usize, v: &[u8]| f[at..at + v.len()].copy_from_slice(v);
        put(&mut f, 0, &0x10u32.to_be_bytes()); // drums
        put(&mut f, 4, &0x18u32.to_be_bytes()); // effects
        put(&mut f, 8, &0x20u32.to_be_bytes()); // instrument 0
        put(&mut f, 0x10, &0x40u32.to_be_bytes()); // drum 0
        // Effects at 0x18: one empty slot.
        // The instrument at 0x20.
        put(&mut f, 0x20, &[0, 0, 127, 239]);
        put(&mut f, 0x24, &0x90u32.to_be_bytes());
        put(&mut f, 0x30, &0x60u32.to_be_bytes());
        put(&mut f, 0x34, &0.5f32.to_be_bytes());
        // The drum at 0x40.
        put(&mut f, 0x40, &[0xF2, 0x40, 0, 0]);
        put(&mut f, 0x44, &0x60u32.to_be_bytes());
        put(&mut f, 0x48, &1.0f32.to_be_bytes());
        put(&mut f, 0x4C, &0x90u32.to_be_bytes());
        // The sample at 0x60: ADPCM, first bank, 18 bytes, at 0x40.
        put(&mut f, 0x60, &18u32.to_be_bytes());
        put(&mut f, 0x64, &0x40u32.to_be_bytes());
        put(&mut f, 0x68, &0xA0u32.to_be_bytes());
        put(&mut f, 0x6C, &0xD0u32.to_be_bytes());
        // The envelope at 0x90: up over 2, then hold.
        put(&mut f, 0x90, &[0, 2, 0x7F, 0xFF, 0xFF, 0xFF, 0, 0]);
        // The loop at 0xA0: 16 to 32, forever, its state counting up.
        put(&mut f, 0xA0, &16u32.to_be_bytes());
        put(&mut f, 0xA4, &32u32.to_be_bytes());
        put(&mut f, 0xA8, &u32::MAX.to_be_bytes());
        for i in 0..16 {
            put(&mut f, 0xB0 + 2 * i, &(i as i16).to_be_bytes());
        }
        // The codebook at 0xD0: order 2, one predictor, all zero.
        put(&mut f, 0xD0, &2u32.to_be_bytes());
        put(&mut f, 0xD4, &1u32.to_be_bytes());
        f
    }

    pub const SHAPE: Shape = Shape {
        instruments: 1,
        drums: 1,
        effects: 1,
        banks: (1, 0xFF),
    };

    #[test]
    fn a_font_reads_its_instrument_drum_and_empty_effect() {
        let font = read(&fixture(), SHAPE).unwrap();
        let inst = font.instruments[0].as_ref().unwrap();
        assert_eq!(
            (inst.low_top, inst.high_bottom, inst.release),
            (0, 127, 239)
        );
        assert!(inst.low.is_none() && inst.high.is_none());
        assert_eq!(inst.normal.tuning, 0.5);
        assert_eq!(inst.envelope, Envelope(vec![(2, 0x7FFF), (-1, 0)]));
        let s = &inst.normal.sample;
        assert_eq!((s.codec, s.bank, s.at, s.size), (Codec::Adpcm, 1, 0x40, 18));
        assert_eq!(
            (s.looped.start, s.looped.end, s.looped.count),
            (16, 32, None)
        );
        assert_eq!(s.looped.state.unwrap()[15], 15);
        assert_eq!(s.book.coefs.len(), 16);
        let drum = font.drums[0].as_ref().unwrap();
        assert_eq!((drum.release, drum.pan), (0xF2, 0x40));
        assert_eq!(drum.tuned.sample, *s);
        assert_eq!(font.effects, vec![None]);
    }

    #[test]
    fn a_pointer_past_the_font_names_where() {
        let mut f = fixture();
        f[0x64 - 4..0x64].copy_from_slice(&(1u32 << 28 | 18).to_be_bytes());
        let err = read(&f, SHAPE).unwrap_err();
        assert!(format!("{err:#}").contains("codec 1"), "{err:#}");
        let mut f = fixture();
        f[0x24..0x28].copy_from_slice(&0x1000u32.to_be_bytes());
        let err = read(&f, SHAPE).unwrap_err();
        assert!(format!("{err:#}").contains("past the font"), "{err:#}");
    }
}
