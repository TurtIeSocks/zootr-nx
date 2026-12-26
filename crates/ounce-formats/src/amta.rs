//! A sound's AMTA, as a [`crate::bars`] bank holds it: its size at 0x08,
//! then its sections' offsets (0 for one it lacks), the marker table's at
//! 0x14. That table is a count, then 16 bytes a marker, by time: its id,
//! its name's offset (from that field), the sample it comes at and how many
//! it lasts. The names sit at the file's end, past the other sections.

use anyhow::{Context, Result, ensure};

use crate::reader::{Reader, put};

/// The sections' offsets.
const SECTIONS: std::ops::Range<usize> = 0x0C..0x24;
const MARKERS: usize = 0x14;
/// The sound's own name's offset, from this field.
const NAME: usize = 0x24;
const ROW: usize = 16;

/// One marker, `name` where its text sits in the AMTA.
struct Marker {
    id: u32,
    name: usize,
    at: u32,
    lasts: u32,
}

/// The marker table's place and rows, none for a sound without one.
fn markers(amta: &[u8]) -> Result<(usize, Vec<Marker>)> {
    let r = Reader(amta);
    let table = r.offset(MARKERS)?;
    if table == 0 {
        return Ok((0, vec![]));
    }
    let rows = (0..r.offset(table)?)
        .map(|i| {
            let row = table + 4 + ROW * i;
            Ok(Marker {
                id: r.u32(row)?,
                name: row + 4 + r.offset(row + 4)?,
                at: r.u32(row + 8)?,
                lasts: r.u32(row + 12)?,
            })
        })
        .collect::<Result<_>>()?;
    Ok((table, rows))
}

/// The samples the markers named `name` come at, in order.
pub fn marks(amta: &[u8], name: &str) -> Result<Vec<u32>> {
    let mut out = vec![];
    for m in markers(amta)?.1 {
        if Reader(amta).cstr(m.name)? == name {
            out.push(m.at);
        }
    }
    Ok(out)
}

/// `amta` with at least `count` markers named `name`: those it lacks follow
/// its last, each as far on as that one was from the one before.
pub fn with_marks(amta: &[u8], name: &str, count: usize) -> Result<Vec<u8>> {
    let has = marks(amta, name)?;
    let more = count.saturating_sub(has.len());
    if more == 0 {
        return Ok(amta.to_vec());
    }
    let [.., before, last] = has[..] else {
        anyhow::bail!("{} markers named {name}: no beat to go on from", has.len());
    };
    let (table, mut rows) = markers(amta)?;
    let end = table + 4 + ROW * rows.len();
    ensure!(
        rows.iter().all(|m| m.name >= end),
        "a marker's name before the table's end"
    );
    let text = (rows.iter().find(|m| m.at == last))
        .context("the last marker")?
        .name;
    let id = rows.iter().map(|m| m.id).max().unwrap_or_default();
    rows.extend((1..=more as u32).map(|i| Marker {
        id: id + i,
        name: text,
        at: last + i * (last - before),
        lasts: 0,
    }));
    rows.sort_by_key(|m| m.at);

    // Everything past the table moves on by what it gains.
    let grown = ROW * more;
    let mut out = amta[..table].to_vec();
    out.extend((rows.len() as u32).to_le_bytes());
    for m in &rows {
        let from = out.len() + 4;
        let name = (m.name + grown - from) as u32;
        out.extend(
            [m.id, name, m.at, m.lasts]
                .iter()
                .flat_map(|v| v.to_le_bytes()),
        );
    }
    out.extend_from_slice(&amta[end..]);
    for field in SECTIONS.step_by(4) {
        let at = Reader(amta).offset(field)?;
        if at >= end {
            put(&mut out, field, &((at + grown) as u32).to_le_bytes());
        }
    }
    let own = Reader(amta).offset(NAME)? + grown;
    put(&mut out, NAME, &(own as u32).to_le_bytes());
    let size = out.len() as u32;
    put(&mut out, 8, &size.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An AMTA of `rows` (name, sample) markers, a section after them and
    /// the names last, as the game's are.
    fn fake(rows: &[(&str, u32)]) -> Vec<u8> {
        let table = 0x50;
        let section = table + 4 + ROW * rows.len();
        let mut out = b"AMTA\xff\xfe\0\x05".to_vec();
        out.resize(table, 0);
        put(&mut out, MARKERS, &(table as u32).to_le_bytes());
        put(&mut out, 0x18, &(section as u32).to_le_bytes());
        out.extend((rows.len() as u32).to_le_bytes());
        let mut names = section + 4;
        for (i, (name, at)) in rows.iter().enumerate() {
            let from = out.len() + 4;
            out.extend((i as u32 + 1).to_le_bytes());
            out.extend(((names - from) as u32).to_le_bytes());
            out.extend(at.to_le_bytes());
            out.extend(0u32.to_le_bytes());
            names += name.len() + 1;
        }
        out.extend(b"MINF");
        for (name, _) in rows {
            out.extend(name.as_bytes());
            out.push(0);
        }
        let own = (out.len() - NAME) as u32;
        put(&mut out, NAME, &own.to_le_bytes());
        out.extend(b"Fake_Song\0");
        let size = out.len() as u32;
        put(&mut out, 8, &size.to_le_bytes());
        out
    }

    #[test]
    fn missing_marks_follow_the_last_on_its_beat_and_the_rest_stay() {
        let song = fake(&[("Note", 0), ("Note", 100), ("Tune", 120), ("Tune", 500)]);
        let out = with_marks(&song, "Note", 4).unwrap();
        assert_eq!(marks(&out, "Note").unwrap(), [0, 100, 200, 300]);
        assert_eq!(marks(&out, "Tune").unwrap(), [120, 500]);
        let r = Reader(&out);
        assert_eq!(r.offset(8).unwrap(), out.len());
        let section = r.offset(0x18).unwrap();
        assert_eq!(r.bytes(section, 4).unwrap(), b"MINF");
        let name = NAME + r.offset(NAME).unwrap();
        assert_eq!(r.cstr(name).unwrap(), "Fake_Song");
        let times: Vec<u32> = markers(&out).unwrap().1.iter().map(|m| m.at).collect();
        assert!(times.is_sorted(), "{times:?}");
    }

    #[test]
    fn a_song_with_enough_marks_stays_as_it_was() {
        let song = fake(&[("Note", 0), ("Note", 100)]);
        assert_eq!(with_marks(&song, "Note", 1).unwrap(), song);
        assert!(with_marks(&song, "Tune", 1).is_err(), "no beat to follow");
    }
}
