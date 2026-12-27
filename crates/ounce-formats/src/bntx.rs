//! BNTX textures, decoded to RGBA8, and redrawn in place. Decoding reads
//! the first mip level and array layer, which is all a UI icon has.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result, anyhow, bail, ensure};
use texture2ddecoder as tex;

use crate::blocks::{self, Rgba};
use crate::par::{par_map, threads};
use crate::reader::Reader;

#[derive(Clone)]
pub struct Texture {
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// Row-major RGBA8.
    pub rgba: Vec<u8>,
}

pub fn textures(data: &[u8]) -> Result<Vec<Texture>> {
    textures_named(data, |_| true)
}

/// Only the textures whose names `keep` takes, so a big file costs only
/// what's wanted from it.
pub fn textures_named(data: &[u8], keep: impl Fn(&str) -> bool) -> Result<Vec<Texture>> {
    let mut out = Vec::new();
    for brti in brtis(data)? {
        let brti = brti?;
        if keep(&name(data, brti)?) {
            out.push(texture(data, brti)?);
        }
    }
    Ok(out)
}

/// Where each texture's BRTI is.
fn brtis(data: &[u8]) -> Result<impl Iterator<Item = Result<usize>>> {
    ensure!(data.get(..4) == Some(b"BNTX"), "not a BNTX file");
    let r = Reader(data);
    let infos = r.ptr(0x28)?;
    Ok((0..r.offset(0x24)?).map(move |i| r.ptr(infos + i * 8)))
}

/// The name of the texture at `brti`.
fn name(data: &[u8], brti: usize) -> Result<String> {
    let r = Reader(data);
    let name = r.pool_string(r.ptr(brti + 0x60)?)?;
    Ok(String::from_utf8_lossy(name).into_owned())
}

/// The texture at `brti`'s first level, read as [`top_level`] reads it.
fn texture(data: &[u8], brti: usize) -> Result<Texture> {
    let info = Info::read(data, brti)?;
    level(data, &info, 0)
}

/// The tallest block the console's textures have: 2^5 GOBs.
const MAX_GOBS: u32 = 5;

/// The most levels of detail a texture has: a full chain from 32768 texels.
const MAX_LEVELS: usize = 16;

/// What a BRTI says about its texture.
#[derive(Clone)]
struct Info {
    name: String,
    format: u32,
    width: usize,
    height: usize,
    levels: usize,
    /// In GOBs, for the first level.
    block_height: usize,
    size: usize,
    /// Array layers, one after the other, each with all its levels.
    layers: usize,
    /// Where the data starts, and where each level does.
    start: usize,
    level_starts: Vec<usize>,
}

impl Info {
    fn read(data: &[u8], brti: usize) -> Result<Self> {
        ensure!(
            data.get(brti..brti + 4) == Some(b"BRTI"),
            "no BRTI at {brti:#x}"
        );
        let r = Reader(data);
        let field = |off| r.offset(brti + off);
        let levels = (r.u16(brti + 0x16)? as usize).max(1);
        ensure!(levels <= MAX_LEVELS, "{levels} levels of detail");
        let offsets = r.ptr(brti + 0x70)?;
        let level_starts = (0..levels)
            .map(|i| r.ptr(offsets + 8 * i))
            .collect::<Result<Vec<_>>>()?;
        let format = r.u32(brti + 0x1c)?;
        let gobs = r.u32(brti + 0x34)?;
        ensure!(gobs <= MAX_GOBS, "a block height of 2^{gobs} GOBs");
        Ok(Self {
            name: name(data, brti)?,
            format,
            width: field(0x24)?,
            height: field(0x28)?,
            levels,
            block_height: 1 << gobs,
            size: field(0x50)?,
            layers: field(0x30)?.max(1),
            start: level_starts[0],
            level_starts,
        })
    }

    fn kind(&self) -> Result<Kind> {
        Kind::of(self.format)
    }

    /// The bytes a layer takes.
    fn stride(&self) -> usize {
        self.size.div_ceil(self.layers)
    }

    /// Layer `i` as a texture of its own.
    fn layer(&self, i: usize) -> Self {
        let past = i * self.stride();
        Self {
            size: self.stride(),
            layers: 1,
            start: self.start + past,
            level_starts: self.level_starts.iter().map(|at| at + past).collect(),
            ..self.clone()
        }
    }

    /// Level `i`'s size in texels, its block height in GOBs and its bytes.
    fn level(&self, i: usize) -> Result<(usize, usize, usize, usize)> {
        let (bw, bh, unit) = self.kind()?.block();
        let (w, h) = ((self.width >> i).max(1), (self.height >> i).max(1));
        let rows = h.div_ceil(bh);
        let mut gobs = self.block_height;
        while gobs > 1 && rows <= gobs / 2 * 8 {
            gobs /= 2;
        }
        let gobs_wide = (w.div_ceil(bw) * unit).div_ceil(64);
        let bytes = gobs_wide * rows.div_ceil(8 * gobs) * gobs * 512;
        Ok((w, h, gobs, bytes))
    }
}

/// One level's swizzled `raw` bytes, decoded to row-major RGBA8.
fn decode(
    info: &Info,
    kind: Kind,
    raw: &[u8],
    (width, height): (usize, usize),
    gobs: usize,
) -> Result<Vec<u8>> {
    let (bw, bh, bytes) = kind.block();
    let (cols, rows) = (width.div_ceil(bw), height.div_ceil(bh));
    let linear = deswizzle(raw, cols * bytes, rows, bytes, gobs)?;
    decode_linear(kind, &linear, width, height).map_err(|e| anyhow!("{}: {e}", info.name))
}

/// `linear`, a level's blocks row by row, decoded to row-major RGBA8.
pub(crate) fn decode_linear(
    kind: Kind,
    linear: &[u8],
    width: usize,
    height: usize,
) -> Result<Vec<u8>, &'static str> {
    let (_, bh, _) = kind.block();
    let rows = height.div_ceil(bh);
    let band = match width * height < BANDED {
        true => rows,
        false => rows.div_ceil(2 * threads()),
    };
    decode_bands(kind, linear, width, height, band.max(1))
}

/// [`decode_linear`], `band` rows of blocks to a core: a block decodes alone, so the texels
/// are the same however the rows are shared out.
fn decode_bands(
    kind: Kind,
    linear: &[u8],
    width: usize,
    height: usize,
    band: usize,
) -> Result<Vec<u8>, &'static str> {
    if kind == Kind::Rgba8 {
        return Ok(linear[..width * height * 4].to_vec());
    }
    if kind == Kind::Rg8 {
        let texels = linear[..width * height * 2].chunks(2);
        return Ok(texels.flat_map(|t| [t[0], t[1], 0, 255]).collect());
    }
    let (bw, bh, bytes) = kind.block();
    let (cols, rows) = (width.div_ceil(bw), height.div_ceil(bh));
    let bands: Vec<usize> = (0..rows).step_by(band).collect();
    let decoded = par_map(&bands, |&from| {
        let to = (from + band).min(rows);
        let tall = (to * bh).min(height) - from * bh;
        let blocks = &linear[from * cols * bytes..to * cols * bytes];
        let mut pixels = vec![0u32; width * tall];
        match kind {
            Kind::Rgba8 | Kind::Rg8 => unreachable!("returned above"),
            Kind::Bc1 => tex::decode_bc1(blocks, width, tall, &mut pixels),
            Kind::Bc1Cutout => tex::decode_bc1a(blocks, width, tall, &mut pixels),
            Kind::Bc2 => tex::decode_bc2(blocks, width, tall, &mut pixels),
            Kind::Bc3 => tex::decode_bc3(blocks, width, tall, &mut pixels),
            Kind::Bc4 => tex::decode_bc4(blocks, width, tall, &mut pixels),
            Kind::Bc5 => tex::decode_bc5(blocks, width, tall, &mut pixels),
            Kind::Bc7 => tex::decode_bc7(blocks, width, tall, &mut pixels),
            Kind::Astc(..) => tex::decode_astc(blocks, width, tall, bw, bh, &mut pixels),
        }?;
        let rgba = pixels.iter().flat_map(|&p| blocks::from_packed(p));
        Ok(rgba.collect::<Vec<u8>>())
    });
    let mut rgba = Vec::with_capacity(width * height * 4);
    for band in decoded {
        rgba.extend(band?);
    }
    Ok(rgba)
}

/// The fewest texels a level has for its rows to be decoded on more than
/// one core: under it, starting the threads costs more than they save.
const BANDED: usize = 1 << 16;

/// Every mip level of a file's first texture, decoded.
pub fn levels(data: &[u8]) -> Result<Vec<Texture>> {
    let info = Info::read(data, first(data)?)?;
    (0..info.levels).map(|i| level(data, &info, i)).collect()
}

/// A file's first texture's first mip level, decoded: the one [`redraw`]
/// takes.
pub fn top_level(data: &[u8]) -> Result<Texture> {
    texture(data, first(data)?)
}

/// [`top_level`], with the texels a BC1 texture leaves out clear, for one
/// whose material cuts them out. They're black in the rest.
pub fn cutout(data: &[u8]) -> Result<Texture> {
    let info = Info::read(data, first(data)?)?;
    let kind = match info.kind()? {
        Kind::Bc1 => Kind::Bc1Cutout,
        kind => kind,
    };
    level_as(data, &info, 0, kind)
}

/// A file's first texture's largest mip level no wider or higher than
/// `side`, or its smallest, decoded: read as [`cutout`] with `cuts`.
pub fn small(data: &[u8], side: usize, cuts: bool) -> Result<Texture> {
    let info = Info::read(data, first(data)?)?;
    let mut at = 0;
    for i in 0..info.levels {
        at = i;
        let (w, h, ..) = info.level(i)?;
        if w.max(h) <= side {
            break;
        }
    }
    let kind = match info.kind()? {
        Kind::Bc1 if cuts => Kind::Bc1Cutout,
        kind => kind,
    };
    level_as(data, &info, at, kind)
}

/// The first mip level of each layer of a file's first texture, decoded: a
/// far tree's are the same tree from its other sides.
pub fn layers(data: &[u8]) -> Result<Vec<Texture>> {
    let info = Info::read(data, first(data)?)?;
    (0..info.layers)
        .map(|i| level(data, &info.layer(i), 0))
        .collect()
}

fn level(data: &[u8], info: &Info, i: usize) -> Result<Texture> {
    level_as(data, info, i, info.kind()?)
}

fn level_as(data: &[u8], info: &Info, i: usize, kind: Kind) -> Result<Texture> {
    let (w, h, gobs, bytes) = info.level(i)?;
    let at = info.level_starts[i];
    let raw = data.get(at..at + bytes).context("level past the end")?;
    Ok(Texture {
        name: info.name.clone(),
        width: w,
        height: h,
        rgba: decode(info, kind, raw, (w, h), gobs)?,
    })
}

fn first(data: &[u8]) -> Result<usize> {
    brtis(data)?.next().context("a BNTX without a texture")?
}

/// A file's first texture's format, as its BRTI stores it.
pub fn texture_format(data: &[u8]) -> Result<u32> {
    Ok(Info::read(data, first(data)?)?.format)
}

/// A texture format's kind, its high byte: what decodes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Rgba8,
    /// Two plain bytes a texel, red and green.
    Rg8,
    Bc1,
    /// BC1, read by [`cutout`].
    Bc1Cutout,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
    /// ASTC, by its block's width and height.
    Astc(usize, usize),
}

impl Kind {
    fn of(format: u32) -> Result<Self> {
        const ASTC: [(usize, usize); 14] = [
            (4, 4),
            (5, 4),
            (5, 5),
            (6, 5),
            (6, 6),
            (8, 5),
            (8, 6),
            (8, 8),
            (10, 5),
            (10, 6),
            (10, 8),
            (10, 10),
            (12, 10),
            (12, 12),
        ];
        Ok(match format >> 8 {
            0x0b => Kind::Rgba8,
            0x09 => Kind::Rg8,
            0x1a => Kind::Bc1,
            0x1b => Kind::Bc2,
            0x1c => Kind::Bc3,
            0x1d => Kind::Bc4,
            0x1e => Kind::Bc5,
            0x20 => Kind::Bc7,
            f @ 0x2d..=0x3a => {
                let (w, h) = ASTC[f as usize - 0x2d];
                Kind::Astc(w, h)
            }
            _ => bail!("texture format {format:#06x} isn't decoded"),
        })
    }

    /// Block width, height and bytes per block.
    pub(crate) fn block(self) -> (usize, usize, usize) {
        match self {
            Kind::Rgba8 => (1, 1, 4),
            Kind::Rg8 => (1, 1, 2),
            Kind::Bc1 | Kind::Bc1Cutout | Kind::Bc4 => (4, 4, 8),
            Kind::Bc2 | Kind::Bc3 | Kind::Bc5 | Kind::Bc7 => (4, 4, 16),
            Kind::Astc(w, h) => (w, h, 16),
        }
    }
}

/// Whether [`redraw`] redraws a texture of `format`: RGBA8, ASTC, BC1,
/// BC3, BC4 or BC7 (as ASTC).
pub fn redraws(format: u32) -> bool {
    matches!(
        Kind::of(format),
        Ok(Kind::Rgba8 | Kind::Bc1 | Kind::Bc3 | Kind::Bc4 | Kind::Bc7 | Kind::Astc(..))
    )
}

/// ASTC 4x4's format byte. Its blocks are BC7's size and shape, so a BC7
/// texture becomes one in place: same levels, same layout, every block
/// encoded again and the format word changed.
const ASTC_4X4: u32 = 0x2d;

/// A file of one texture with its texels redrawn from `rgba`, its first
/// level row-major at its size, in every mip level, each level the one
/// above box-filtered. A block whose texels `keep` (by first-level x and y)
/// all takes keeps its bytes. The layout stays byte for byte: only blocks
/// change. An RGBA8 texel is written as it is. Each ASTC block is the
/// closest of one color or two, each BC1 block of four. BC4 takes the
/// red channel. BC7, which isn't encoded, comes back as ASTC 4x4, every
/// block encoded and `keep` ignored.
///
/// Each redraw is kept for the process, by its inputs: a seed redraws the
/// same textures in the same colors (a key's dungeon, a mark's kind), and
/// a process makes many seeds (the app, the tests), so each encodes once.
pub fn redraw(
    data: &[u8],
    rgba: &[u8],
    keep: impl Fn(usize, usize) -> bool + Sync,
) -> Result<Vec<u8>> {
    let brti = first(data)?;
    let (info, kept) = prepared(data, brti, rgba, keep)?;
    encode_once(data, brti, &info, &[(rgba.to_vec(), kept)])
}

/// [`redraw`] for every layer of a file's first texture, each as `paint`
/// leaves it, given its number: a texel it doesn't change is kept.
pub fn repaint(data: &[u8], paint: impl Fn(usize, &mut Texture) + Sync) -> Result<Vec<u8>> {
    let brti = first(data)?;
    let info = Info::read(data, brti)?;
    let numbers: Vec<usize> = (0..info.layers).collect();
    let painted = par_map(&numbers, |&i| -> Result<Painted> {
        let was = level(data, &info.layer(i), 0)?;
        let mut picture = was.clone();
        paint(i, &mut picture);
        let texels = was.rgba.chunks(4).zip(picture.rgba.chunks(4));
        let kept = texels.map(|(was, now)| was == now).collect();
        Ok((picture.rgba, kept))
    });
    let painted: Vec<Painted> = painted.into_iter().collect::<Result<_>>()?;
    encode_once(data, brti, &info, &painted)
}

/// A file of one BC3 texture with the two colors each block blends between
/// as `to` gives them, by the array layer they're in, in every level. Alpha
/// and pattern stay, so an edge or a cutout is as sharp as it was, and it's
/// far quicker than [`redraw`].
pub fn recolor(data: &[u8], to: impl Fn(usize, [u8; 3]) -> [u8; 3]) -> Result<Vec<u8>> {
    let info = Info::read(data, first(data)?)?;
    ensure!(info.kind()? == Kind::Bc3, "{}: not BC3", info.name);
    let mut out = data.to_vec();
    let texels = out.get_mut(info.start..info.start + info.size);
    let texels = texels.with_context(|| format!("{}: texture data past the end", info.name))?;
    for (layer, texels) in texels.chunks_mut(info.stride()).enumerate() {
        for block in texels.as_chunks_mut::<16>().0 {
            // Its alpha's 8 bytes, then its colors and their pattern.
            for at in [8, 10] {
                let color = blocks::rgb888(u16::from_le_bytes([block[at], block[at + 1]]));
                let [r, g, b] = to(layer, color.map(|c| c as u8));
                let new = blocks::rgb565(&[r, g, b, 255]);
                block[at..at + 2].copy_from_slice(&new.to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// [`redraw`] for the texture named `name` in a file of many (the UI's
/// atlas): the rest of the file stays byte for byte. Not kept for the
/// process: a copy of a file that big for each color would pile up.
pub fn redraw_named(
    data: &[u8],
    name: &str,
    rgba: &[u8],
    keep: impl Fn(usize, usize) -> bool + Sync,
) -> Result<Vec<u8>> {
    let brti = brti_named(data, name)?;
    let (info, kept) = prepared(data, brti, rgba, keep)?;
    let mut out = data.to_vec();
    encode(&mut out, brti, &info, rgba, &kept)?;
    Ok(out)
}

/// The texture named `name` in a file of many.
pub fn texture_named(data: &[u8], name: &str) -> Result<Texture> {
    texture(data, brti_named(data, name)?)
}

/// Where the BRTI of the texture named `wanted` is.
fn brti_named(data: &[u8], wanted: &str) -> Result<usize> {
    for brti in brtis(data)? {
        let brti = brti?;
        if name(data, brti)? == wanted {
            return Ok(brti);
        }
    }
    bail!("no texture {wanted}")
}

/// The BRTI at `brti` read, checked against `rgba`'s size, and `keep`
/// asked of each first-level texel, row-major.
fn prepared(
    data: &[u8],
    brti: usize,
    rgba: &[u8],
    keep: impl Fn(usize, usize) -> bool + Sync,
) -> Result<(Info, Vec<bool>)> {
    let info = Info::read(data, brti)?;
    let (width, height) = (info.width, info.height);
    ensure!(
        rgba.len() == width * height * 4,
        "{}: wrong image size",
        info.name
    );
    let kept = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| keep(x, y))
        .collect();
    Ok((info, kept))
}

/// A layer's first level as it's to be, and which of its texels are kept.
type Painted = (Vec<u8>, Vec<bool>);

/// `data` with each of its first layers as `painted` ([`encode`]), or what
/// that made of the same inputs before.
fn encode_once(data: &[u8], brti: usize, info: &Info, painted: &[Painted]) -> Result<Vec<u8>> {
    let key = redraw_key(data, info.start, painted);
    if let Some(out) = REDRAWN.lock().unwrap().get(&key) {
        return Ok(out.clone());
    }
    let mut out = data.to_vec();
    for (i, (rgba, kept)) in painted.iter().enumerate() {
        encode(&mut out, brti, &info.layer(i), rgba, kept)?;
    }
    REDRAWN.lock().unwrap().insert(key, out.clone());
    Ok(out)
}

/// The files [`encode_once`] made, by [`redraw_key`].
static REDRAWN: LazyLock<Mutex<HashMap<[u64; 2], Vec<u8>>>> = LazyLock::new(Mutex::default);

/// A redraw's inputs hashed twice over, salted apart: 128 bits, so two
/// different redraws never share a key in practice.
fn redraw_key(data: &[u8], start: usize, painted: &[Painted]) -> [u64; 2] {
    [0u8, 1].map(|salt| {
        let mut h = DefaultHasher::new();
        (salt, data, start, painted).hash(&mut h);
        h.finish()
    })
}

/// [`redraw`]'s work on the texture whose BRTI is at `brti`: `kept` is
/// `keep` for each first-level texel, row-major.
fn encode(out: &mut [u8], brti: usize, info: &Info, rgba: &[u8], kept: &[bool]) -> Result<()> {
    let (width, height) = (info.width, info.height);
    ensure!(
        redraws(info.format),
        "{}: only RGBA8, ASTC, BC1, BC3, BC4 and BC7 are redrawn",
        info.name
    );
    let from_bc7 = info.kind()? == Kind::Bc7;
    let kind = if from_bc7 {
        Kind::Astc(4, 4)
    } else {
        info.kind()?
    };
    let (bw, bh, unit) = kind.block();
    ensure!(
        info.start + info.size <= out.len(),
        "{}: texture data past the end",
        info.name
    );
    if from_bc7 {
        let at = brti + 0x1c;
        let format = ASTC_4X4 << 8 | info.format & 0xff;
        out[at..at + 4].copy_from_slice(&format.to_le_bytes());
    }
    // Each level's image, where it's written and its blocks: every level
    // is laid out first, so their blocks encode together.
    let mut levels: Vec<(Vec<Rgba>, usize, usize, usize, usize)> = Vec::new();
    let mut at_blocks: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..info.levels {
        let (w, h, gobs, bytes) = info.level(i)?;
        let at = info.level_starts[i];
        if let Some(next) = info.level_starts.get(i + 1) {
            ensure!(
                at + bytes <= *next,
                "{}: level {i} overruns the next",
                info.name
            );
        }
        ensure!(
            at + bytes <= info.start + info.size,
            "{}: level {i} past the data",
            info.name
        );
        let image = match levels.last() {
            None => blocks::texels(rgba),
            Some((above, ..)) => {
                halve(above, (width >> (i - 1)).max(1), (height >> (i - 1)).max(1))
            }
        };
        let (cols, rows) = (w.div_ceil(bw), h.div_ceil(bh));
        at_blocks.extend((0..rows).flat_map(|by| (0..cols).map(move |bx| (i, bx, by))));
        levels.push((image, w, h, at, gobs));
    }
    // Each block encodes on its own, so they encode at once: every level's
    // in one go, since a level of its own is a few blocks a thread, and
    // starting the threads cost more than encoding them.
    let encoded = par_map(&at_blocks, |&(i, bx, by)| {
        let (image, w, h, ..) = &levels[i];
        // The first level's texels the block covers.
        let (x0, y0) = ((bx * bw) << i, (by * bh) << i);
        let (x1, y1) = (((bx + 1) * bw) << i, ((by + 1) * bh) << i);
        let all_kept =
            (y0..y1.min(height)).all(|y| (x0..x1.min(width)).all(|x| kept[y * width + x]));
        if all_kept && !from_bc7 {
            return None;
        }
        let texels: Vec<Rgba> = (0..bh)
            .flat_map(|y| (0..bw).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (x, y) = ((bx * bw + x).min(w - 1), (by * bh + y).min(h - 1));
                image[y * w + x]
            })
            .collect();
        Some(match kind {
            Kind::Rgba8 => texels[0].to_vec(),
            Kind::Bc1 => blocks::bc1(&texels).to_vec(),
            Kind::Bc4 => {
                let red: [u8; 16] = std::array::from_fn(|t| texels[t][0]);
                blocks::bc4(&red).to_vec()
            }
            Kind::Bc3 => blocks::bc3(&texels).to_vec(),
            // ASTC, the one kind left that `redraws` takes.
            _ => blocks::astc(&texels, bw, bh).to_vec(),
        })
    });
    for (&(i, bx, by), encoded) in at_blocks.iter().zip(encoded) {
        let Some(encoded) = encoded else { continue };
        let (_, w, _, at, gobs) = &levels[i];
        let gobs_wide = (w.div_ceil(bw) * unit).div_ceil(64);
        let (x, y) = (bx * unit, by);
        let to = at + gob_address(x, y, gobs_wide, *gobs) + gob_offset(x, y);
        out[to..to + unit].copy_from_slice(&encoded);
    }
    Ok(())
}

/// `image` at half its size, each texel the average of the two by two it
/// covers. An odd edge's last column or row is dropped; a one-texel edge
/// repeats its texel.
fn halve(image: &[Rgba], w: usize, h: usize) -> Vec<Rgba> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            let near = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                let (x, y) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                image[y * w + x]
            });
            out.push(blocks::average(&near));
        }
    }
    out
}

/// Tegra block-linear to row-major. `row_bytes` is one row of blocks,
/// `rows` the rows of blocks, `block_height` in GOBs.
fn deswizzle(
    raw: &[u8],
    row_bytes: usize,
    rows: usize,
    unit: usize,
    block_height: usize,
) -> Result<Vec<u8>> {
    let gobs_wide = row_bytes.div_ceil(64);
    let mut out = vec![0; row_bytes * rows];
    for y in 0..rows {
        for x in (0..row_bytes).step_by(unit) {
            let from = gob_address(x, y, gobs_wide, block_height) + gob_offset(x, y);
            let src = raw
                .get(from..from + unit)
                .context("swizzled data too short")?;
            out[y * row_bytes + x..][..unit].copy_from_slice(src);
        }
    }
    Ok(out)
}

/// Each GOB is 64 bytes by 8 rows, stacked `block_height` high.
fn gob_address(x: usize, y: usize, gobs_wide: usize, block_height: usize) -> usize {
    let tall = 8 * block_height;
    (y / tall) * 512 * block_height * gobs_wide
        + (x / 64) * 512 * block_height
        + (y % tall / 8) * 512
}

fn gob_offset(x: usize, y: usize) -> usize {
    (x % 64 / 32) * 256
        + (y % 8 / 4) * 128
        + (x % 32 / 16) * 64
        + (y % 4 / 2) * 32
        + (y % 2) * 16
        + x % 16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gob_offsets_follow_the_tegra_layout() {
        assert_eq!(gob_offset(16, 0), 64);
        assert_eq!(gob_offset(0, 1), 16);
        assert_eq!(gob_offset(0, 2), 32);
        assert_eq!(gob_offset(0, 4), 128);
        assert_eq!(gob_offset(32, 0), 256);
        assert_eq!(gob_offset(63, 7), 511);
    }

    #[test]
    fn gobs_stack_down_a_block_before_moving_right() {
        assert_eq!(gob_address(0, 8, 4, 2), 512);
        assert_eq!(gob_address(64, 0, 4, 2), 1024);
        assert_eq!(gob_address(0, 16, 4, 2), 4096);
    }

    /// Any blocks at all, whole or a few rows at a time, decode to the
    /// same texels, at a size no block divides.
    #[test]
    fn rows_of_blocks_decode_alike_however_they_are_shared_out() {
        let kinds = [
            Kind::Bc1,
            Kind::Bc2,
            Kind::Bc3,
            Kind::Bc4,
            Kind::Bc5,
            Kind::Bc7,
            Kind::Astc(4, 4),
            Kind::Astc(6, 6),
            Kind::Astc(8, 8),
        ];
        let (width, height) = (70usize, 45usize);
        for kind in kinds {
            let (bw, bh, bytes) = kind.block();
            let (cols, rows) = (width.div_ceil(bw), height.div_ceil(bh));
            let mut state = 0x2545_f491_4f6c_dd1du64;
            let mut any = || {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (state >> 56) as u8
            };
            // Bytes at random are a block to every format but ASTC, whose
            // blocks are encoded from texels at random, every other one
            // of one color.
            let linear: Vec<u8> = (0..cols * rows)
                .flat_map(|block| match kind {
                    Kind::Astc(..) => {
                        let flat = [any(), any(), any(), any()];
                        let texels: Vec<Rgba> = (0..bw * bh)
                            .map(|_| match block % 2 {
                                0 => [any(), any(), any(), any()],
                                _ => flat,
                            })
                            .collect();
                        blocks::astc(&texels, bw, bh).to_vec()
                    }
                    _ => (0..bytes).map(|_| any()).collect(),
                })
                .collect();
            let whole = decode_bands(kind, &linear, width, height, rows).unwrap();
            assert_eq!(whole.len(), width * height * 4, "{kind:?}");
            for band in [1, 3] {
                let banded = decode_bands(kind, &linear, width, height, band).unwrap();
                assert!(banded == whole, "{kind:?} in bands of {band}");
            }
        }
    }

    #[test]
    fn kinds_name_their_blocks_and_which_redraw() {
        assert_eq!(Kind::of(0x2d06).unwrap().block(), (4, 4, 16));
        assert_eq!(Kind::of(0x3a06).unwrap().block(), (12, 12, 16));
        assert_eq!(Kind::of(0x1a01).unwrap().block(), (4, 4, 8));
        assert!(Kind::of(0x2101).is_err());
        assert!(redraws(0x1d01) && redraws(0x3001) && redraws(0x1c06) && redraws(0x2001));
        assert!(redraws(0x0b01) && redraws(0x0b06));
        assert!(!redraws(0x1e01));
    }

    /// A file of one 16x16 RGBA8 texture with two levels, as its BRTI
    /// lays it out: one GOB high, each level at its own start.
    fn rgba8_file() -> Vec<u8> {
        let mut data = vec![0u8; 0x800];
        let put = |data: &mut Vec<u8>, at: usize, bytes: &[u8]| {
            data[at..at + bytes.len()].copy_from_slice(bytes)
        };
        put(&mut data, 0, b"BNTX");
        put(&mut data, 0x24, &1u32.to_le_bytes());
        put(&mut data, 0x28, &0x30u64.to_le_bytes());
        put(&mut data, 0x30, &0x40u64.to_le_bytes());
        put(&mut data, 0x40, b"BRTI");
        put(&mut data, 0x40 + 0x16, &2u16.to_le_bytes());
        put(&mut data, 0x40 + 0x1c, &0x0b06u32.to_le_bytes());
        put(&mut data, 0x40 + 0x24, &16u32.to_le_bytes());
        put(&mut data, 0x40 + 0x28, &16u32.to_le_bytes());
        put(&mut data, 0x40 + 0x50, &0x600u32.to_le_bytes());
        put(&mut data, 0x40 + 0x60, &0x100u64.to_le_bytes());
        put(&mut data, 0x40 + 0x70, &0x120u64.to_le_bytes());
        put(&mut data, 0x100, &[4, 0, b'F', b'a', b'k', b'e']);
        put(&mut data, 0x120, &0x200u64.to_le_bytes());
        put(&mut data, 0x128, &0x600u64.to_le_bytes());
        data
    }

    #[test]
    fn more_levels_than_any_size_has_are_refused() {
        let mut data = rgba8_file();
        data[0x56] = 16;
        assert!(texture_format(&data).is_ok());
        data[0x56] = 70;
        assert!(texture_format(&data).is_err());
    }

    #[test]
    fn an_rgba8_texture_is_redrawn_texel_for_texel() {
        let rgba: Vec<u8> = (0..16 * 16 * 4).map(|i| (i * 7 % 251) as u8).collect();
        let drawn = redraw(&rgba8_file(), &rgba, |_, _| false).unwrap();
        let got = levels(&drawn).unwrap();
        assert_eq!(got[0].rgba, rgba);
        assert_eq!(got[1].rgba, halve(&blocks::texels(&rgba), 16, 16).concat());
    }

    /// Every block of a BC3 texture, whichever level it's in: its two end
    /// colors each go through, its alpha and its pattern stay.
    #[test]
    fn a_bc3_textures_end_colors_change_and_the_rest_stays() {
        let mut data = rgba8_file();
        data[0x40 + 0x1c..0x40 + 0x20].copy_from_slice(&0x1c06u32.to_le_bytes());
        let block = [
            1, 2, 3, 4, 5, 6, 7, 8, 0x00, 0xf8, 0xe0, 0x07, 9, 10, 11, 12,
        ];
        for at in (0x200..0x800).step_by(16) {
            data[at..at + 16].copy_from_slice(&block);
        }
        let green_to_white = |_, c: [u8; 3]| if c == [0, 255, 0] { [255; 3] } else { c };
        let out = recolor(&data, green_to_white).unwrap();
        assert_eq!(out[..0x200], data[..0x200]);
        for got in out[0x200..].chunks(16) {
            assert_eq!(got[..8], block[..8], "alpha");
            assert_eq!(
                got[8..12],
                [0x00, 0xf8, 0xff, 0xff],
                "red stays, green turns"
            );
            assert_eq!(got[12..], block[12..], "pattern");
        }
    }

    #[test]
    fn an_arrays_layers_are_recolored_apart() {
        let mut data = rgba8_file();
        data[0x40 + 0x1c..0x40 + 0x20].copy_from_slice(&0x1c06u32.to_le_bytes());
        data[0x40 + 0x30..0x40 + 0x34].copy_from_slice(&2u32.to_le_bytes());
        data[0x200..].fill(0);
        let info = Info::read(&data, first(&data).unwrap()).unwrap();
        let second = info.start + info.size / 2;
        let white = |layer, c| if layer == 1 { [255; 3] } else { c };
        let out = recolor(&data, white).unwrap();
        assert_eq!(out[..second], data[..second], "the first layer stays");
        let ends = |b: &[u8]| b[8..12] == [255; 4];
        assert!(out[second..info.start + info.size].chunks(16).all(ends));
    }

    /// Each layer is painted from its own picture, in all its levels.
    #[test]
    fn an_arrays_layers_are_each_repainted() {
        let mut data = rgba8_file();
        data[0x40 + 0x30..0x40 + 0x34].copy_from_slice(&2u32.to_le_bytes());
        let one = data[0x200..].to_vec();
        let size = u32::from_le_bytes(data[0x90..0x94].try_into().unwrap());
        data[0x90..0x94].copy_from_slice(&(size * 2).to_le_bytes());
        data[0x200..].fill(10);
        data.extend(vec![20; one.len()]);
        let add = |layer: usize, t: &mut Texture| {
            let by = 5 + layer as u8;
            t.rgba.iter_mut().for_each(|c| *c += by);
        };
        let out = repaint(&data, add).unwrap();
        let info = Info::read(&out, first(&out).unwrap()).unwrap();
        for (i, want) in [(0, 15), (1, 26)] {
            for l in 0..info.levels {
                let got = level(&out, &info.layer(i), l).unwrap().rgba;
                assert!(got.iter().all(|&c| c == want), "layer {i}, level {l}");
            }
        }
        let tops: Vec<u8> = layers(&out).unwrap().iter().map(|t| t.rgba[0]).collect();
        assert_eq!(tops, [15, 26]);
    }

    /// Encoding a block again loses some of it, so one the paint leaves
    /// alone stays byte for byte.
    #[test]
    fn a_block_no_paint_touched_is_kept() {
        let mut data = rgba8_file();
        data[0x40 + 0x1c..0x40 + 0x20].copy_from_slice(&0x1c06u32.to_le_bytes());
        let block = [
            1, 2, 3, 4, 5, 6, 7, 8, 0x00, 0xf8, 0xe0, 0x07, 9, 10, 11, 12,
        ];
        for at in (0x200..0x800).step_by(16) {
            data[at..at + 16].copy_from_slice(&block);
        }
        let corner = |_, t: &mut Texture| t.rgba[..4].copy_from_slice(&[9, 9, 9, 255]);
        let out = repaint(&data, corner).unwrap();
        assert_ne!(out[0x200..0x210], block, "the painted one");
        assert_eq!(out[0x210..0x600], data[0x210..0x600], "the rest");
    }

    #[test]
    fn only_a_bc3_texture_is_recolored_by_its_end_colors() {
        assert!(recolor(&rgba8_file(), |_, c| c).is_err());
    }

    #[test]
    fn halving_drops_an_odd_edge_and_repeats_a_thin_one() {
        let px = |v: u8| [v, v, v, 255];
        let image = [px(0), px(10), px(90), px(20), px(30), px(90)];
        assert_eq!(halve(&image, 3, 2), [px(15)]);
        assert_eq!(halve(&[px(8), px(4)], 1, 2), [px(6)]);
    }

    /// A dungeon floor's room mask is R8G8: each texel's two bytes come out
    /// as red and green, from wherever the GOB layout put them.
    #[test]
    fn an_r8g8_texture_decodes_from_its_gobs() {
        let mut data = rgba8_file();
        data[0x40 + 0x1c..0x40 + 0x20].copy_from_slice(&0x0901u32.to_le_bytes());
        let texel = |x: usize, y: usize| [(x * 16 + y) as u8, (255 - x - y) as u8];
        for (x, y) in (0..16).flat_map(|x| (0..16).map(move |y| (x, y))) {
            let at = 0x200 + (y / 8) * 512 + gob_offset(x * 2, y % 8);
            data[at..at + 2].copy_from_slice(&texel(x, y));
        }
        let got = levels(&data).unwrap();
        let want: Vec<u8> = (0..16)
            .flat_map(|y| (0..16).flat_map(move |x| [texel(x, y)[0], texel(x, y)[1], 0, 255]))
            .collect();
        assert_eq!(got[0].rgba, want);
    }

    #[test]
    fn rejects_what_isnt_bntx() {
        assert!(textures(b"SARC....").is_err());
    }

    #[test]
    fn a_block_taller_than_any_texture_has_is_refused() {
        let mut data = rgba8_file();
        data[0x40 + 0x34..0x40 + 0x38].copy_from_slice(&5u32.to_le_bytes());
        assert!(Info::read(&data, 0x40).is_ok());
        data[0x40 + 0x34..0x40 + 0x38].copy_from_slice(&63u32.to_le_bytes());
        assert!(Info::read(&data, 0x40).is_err());
    }
}
