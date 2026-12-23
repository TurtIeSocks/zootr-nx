//! GameData: every flag and count the game saves, as its file lists them.

use anyhow::{Context, Result};
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::Romfs;

use crate::key::Key;

/// An enum's values, by name.
const RAW_VALUES: Key = Key(0x29c5_aada_74b8_5d37);

pub const PATH: &str = "GameData/GameDataList.Product.110.byml.zs";

/// The game's GameData document, every table and entry.
pub fn document(romfs: &Romfs) -> Result<BymlDoc> {
    BymlDoc::parse(&romfs.read(PATH)?).context(PATH)
}

/// `v`, an integer of any width.
pub fn int(v: &Byml) -> Result<i64> {
    Ok(v.as_int::<i64>()?)
}

/// An Enum entry's value names, in order.
pub fn raw_values(entry: &Byml) -> Option<Vec<String>> {
    let raw = RAW_VALUES.of(entry)?.as_array().ok()?;
    raw.iter()
        .map(|v| v.as_string().ok().map(|s| s.to_string()))
        .collect()
}

/// One instruction: its opcode, and its operand if it has one.
pub type Step = (i64, Option<i64>);

/// The program of the derived flag `entry`, a postfix one over other
/// entries. What each opcode does isn't said here: the file gives no names.
pub fn steps(entry: &Byml) -> Result<Vec<Step>> {
    let values = entry.as_map()?.get("Values").context("no Values")?;
    (values.as_array()?.iter())
        .map(|step| {
            let step = step.as_array()?;
            let code = int(step.first().context("an empty instruction")?)?;
            Ok((code, step.get(1).map(int).transpose()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_read_an_instruction_at_a_time() {
        let step = |of: &[i32]| Byml::Array(of.iter().map(|&v| Byml::I32(v)).collect());
        let entry = |steps: Vec<Byml>| Byml::from_iter([("Values", Byml::Array(steps))]);
        let read = steps(&entry(vec![step(&[0, 7]), step(&[5])])).unwrap();
        assert_eq!(read, [(0, Some(7)), (5, None)]);
        assert!(steps(&entry(vec![step(&[])])).is_err());
    }
}
