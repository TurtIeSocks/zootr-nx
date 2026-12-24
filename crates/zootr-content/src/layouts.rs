//! Editing a layout where its archive holds it.

use anyhow::{Context, Result, ensure};
use ounce_formats::replace_every;

/// `archive` with the layout `file` changed by `edit`, in every copy it
/// keeps. The copies must be alike, or one edit would overwrite the others.
pub(crate) fn edit_layout(
    archive: &[u8],
    file: &str,
    edit: impl FnOnce(&[u8]) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let copies = ounce_formats::copies(archive, file)?;
    let first = &archive[copies[0].clone()];
    ensure!(
        copies.iter().all(|c| archive[c.clone()] == *first),
        "the copies of {file} differ"
    );
    let layout = edit(first).with_context(|| format!("editing {file}"))?;
    replace_every(archive, file, &layout)
}

#[cfg(test)]
mod tests {
    use ounce_formats::{add_file, copies};
    use roead::Endian;
    use roead::sarc::SarcWriter;

    use super::*;

    #[test]
    fn copies_that_differ_are_not_written_over() {
        let empty = SarcWriter::new(Endian::Little).to_binary();
        let archive = add_file(&empty, "Fake.buil", b"same", 2).unwrap();
        let mut other = archive.clone();
        other[copies(&archive, "Fake.buil").unwrap()[1].clone()].copy_from_slice(b"else");
        let new = |_: &[u8]| Ok(b"new!".to_vec());
        assert!(edit_layout(&other, "Fake.buil", new).is_err());
        let edited = edit_layout(&archive, "Fake.buil", new).unwrap();
        for copy in copies(&edited, "Fake.buil").unwrap() {
            assert_eq!(&edited[copy], b"new!");
        }
    }
}
