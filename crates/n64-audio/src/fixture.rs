//! ROMs for tests: a made-up one, and the dev's own if it's there.

use std::path::Path;

use super::{Build, Entry, KINDS, Rom, bank, tables};

/// Where tests find the dev dump, from a crate's folder.
const DEV_DUMP: &str = "../../dump/oot.nup";

/// The dev's N64 ROM, beside the dump, if it has one.
pub fn dump_rom() -> Option<Rom> {
    Some(Rom::open(&dump_rom_path()?).unwrap())
}

/// Where the dev's N64 ROM is, if it has one beside the dump: the
/// first this reads, past another game's ROM kept there.
pub fn dump_rom_path() -> Option<std::path::PathBuf> {
    let dir = Path::new(DEV_DUMP).parent()?;
    let mut roms: Vec<_> = (std::fs::read_dir(dir).ok()?.flatten())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| KINDS.contains(&e))
        })
        .collect();
    roms.sort();
    roms.into_iter().find(|p| Rom::open(p).is_ok())
}

pub(crate) const FAKE: Build = Build {
    name: "Fake",
    sha1: "",
    files: 0x40,
    code: 6,
    vram: 0x8000_0000,
    fonts: 0x8000_0000,
    seq_fonts: 0x8000_0040,
    seqs: 0x8000_0050,
    banks: 0x8000_0080,
    places: tables::fixture::FAKE,
};

/// A table of `rows` (at, size, data) as the code holds it.
fn table_bytes(rows: &[(u32, u32, [u16; 3])]) -> Vec<u8> {
    let mut out = (rows.len() as u16).to_be_bytes().to_vec();
    out.resize(16, 0);
    for (at, size, data) in rows {
        out.extend(at.to_be_bytes());
        out.extend(size.to_be_bytes());
        out.extend([0, 0]);
        data.iter().for_each(|d| out.extend(d.to_be_bytes()));
    }
    out
}

/// A ROM with one font (the bank fixture's), two sequences (the second
/// an alias of the first), two sample banks (the second an alias), and
/// its code kept in Yaz0.
pub fn fake_rom() -> Vec<u8> {
    let mut code = vec![0u8; tables::fixture::FAKE_CODE];
    tables::fixture::fake(&mut code);
    let mut put = |at: usize, v: Vec<u8>| code[at..at + v.len()].copy_from_slice(&v);
    put(0x00, table_bytes(&[(0, 0x100, [0x01FF, 0x0101, 1])]));
    put(0x40, vec![0, 4, 0, 4, 1, 0]);
    put(0x50, table_bytes(&[(0, 4, [0; 3]), (0, 0, [0; 3])]));
    put(0x80, table_bytes(&[(0x10, 0x60, [0; 3]), (0, 0, [0; 3])]));
    // Yaz0 of the code, all literals.
    let mut yaz = b"Yaz0".to_vec();
    yaz.extend((code.len() as u32).to_be_bytes());
    yaz.extend([0; 8]);
    for chunk in code.chunks(8) {
        yaz.push(0xFF);
        yaz.extend(chunk);
    }
    let font = bank::fixture();
    let mut samples = vec![0u8; 0x80];
    samples[0x50] = 0x10; // The sample's first frame: scale 1.
    samples[0x51] = 0x70; // Its first residual 7, times 2.
    let files: [(&[u8], bool); 7] = [
        (&[], false),
        (&[], false),
        (&[], false),
        (&font, false),
        (&[0xD3, 0x60, 0xFF, 0x00], false),
        (&samples, false),
        (&yaz, true),
    ];
    let mut rom = vec![0u8; 0x4000];
    rom[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    let mut at = 0x200;
    for (i, (data, packed)) in files.iter().enumerate() {
        if data.is_empty() {
            continue;
        }
        rom[at..at + data.len()].copy_from_slice(data);
        let unpacked = if *packed { code.len() } else { data.len() };
        let words = [
            at as u32,
            (at + unpacked) as u32,
            at as u32,
            if *packed { (at + data.len()) as u32 } else { 0 },
        ];
        for (n, w) in words.iter().enumerate() {
            rom[0x40 + 16 * i + 4 * n..][..4].copy_from_slice(&w.to_be_bytes());
        }
        at += data.len().next_multiple_of(16);
    }
    rom
}

/// The fake ROM with `seq` as its first sequence.
pub fn rom_with(seq: &[u8]) -> Rom {
    let mut rom = Rom::of(&FAKE, &fake_rom()).unwrap();
    rom.seqs_file = seq.to_vec();
    rom.seqs[0] = Entry {
        at: 0,
        size: seq.len() as u32,
        data: [0; 3],
    };
    rom
}

/// A sequence that plays one note.
#[rustfmt::skip]
pub const ONE_NOTE: &[u8] = &[
    0xDB, 0x7F,             // the player's volume, full
    0xDD, 0x78,             // 120 beats a minute
    0xD7, 0x00, 0x01,       // channel 0 takes the player's font
    0x90, 0x00, 0x0E,       // channel 0 starts at 0x0E
    0xFD, 0x60,             // wait 96 ticks
    0xFF, 0x00,             // end
    0xC1, 0x00,             // channel: instrument 0
    0xDF, 0x7F,             // its volume, full
    0x88, 0x00, 0x1A,       // layer 0 starts at 0x1A
    0xFD, 0x60,             // wait 96 ticks
    0xFF, 0x00, 0x00,       // end
    0xC1, 0x7F,             // layer: short notes at full velocity
    0x27, 0x18,             // note 39 for 24 ticks
    0xFF,                   // end
];
