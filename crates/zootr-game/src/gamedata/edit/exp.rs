//! BoolExps a seed adds or rewrites: postfix programs over Bools and
//! other BoolExps.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::{Byml, murmur3};

use super::*;

/// One instruction of a BoolExp program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Push a Bool, by hash.
    Bool(u32),
    /// Push another BoolExp, by hash.
    Exp(u32),
    /// Push whether an Int, by hash, is above a number.
    IntAbove(u32, i64),
    Not,
    And,
    Or,
}

impl Op {
    /// Push `name`'s entry, a Bool or a BoolExp in `gd`.
    pub fn read(gd: &GameData, name: &str) -> Result<Self> {
        let hash = murmur3(name.as_bytes());
        match gd.kind(hash) {
            Some("Bool") => Ok(Self::Bool(hash)),
            Some(k) if k == BOOL_EXP.get() => Ok(Self::Exp(hash)),
            other => bail!("{name} is {other:?}, not a Bool or a {}", flag::BOOL_EXP),
        }
    }
}

/// Append a BoolExp named each of `exps`, running its program. A Presence
/// names one flag, so this is how one reads a Bool whose name isn't known
/// (a chest's opened flag), or two Bools at once.
pub fn add_exps(root: &mut Byml, exps: &[(String, Vec<Op>)]) -> Result<()> {
    let table = table(root, BOOL_EXP.get())?;
    let first = table
        .first()
        .with_context(|| format!("the {} table is empty", flag::BOOL_EXP))?
        .as_map()?
        .clone();
    // An instruction pushing an entry, for its integer types.
    let template = (table.iter())
        .filter_map(|e| e.as_map().ok()?.get("Values")?.as_array().ok())
        .flatten()
        .filter_map(|i| i.as_array().ok())
        .find(|i| i.len() == 2)
        .context("no BoolExp reads an entry")?
        .to_vec();
    for (name, program) in exps {
        let hash = murmur3(name.as_bytes());
        let taken = table.iter().any(|e| has_hash(e, hash));
        ensure!(!taken, "{} already has {name}", flag::GAME_DATA);
        let mut entry = first.clone();
        entry.insert("Hash".into(), typed(first.get("Hash"), hash)?);
        let values = instructions(&template, program)?;
        entry.insert("Values".into(), Byml::Array(values));
        table.push(Byml::Map(entry));
    }
    Ok(())
}

/// `program` as instructions, in the integer types of `template`, an
/// instruction that reads an entry.
pub fn instructions(template: &[Byml], program: &[Op]) -> Result<Vec<Byml>> {
    let reads = |code: i64, of: u32| -> Result<Byml> {
        let arg = typed(template.get(1), of)?;
        Ok(Byml::Array(vec![like(&template[0], code)?, arg]))
    };
    let mut out = Vec::new();
    for op in program {
        match *op {
            Op::Bool(of) => out.push(reads(op::BOOL, of)?),
            Op::Exp(of) => out.push(reads(op::BOOL_EXP, of)?),
            Op::IntAbove(of, n) => {
                out.push(reads(op::INT_GREATER, of)?);
                out.push(instruction(template, op::INT_CONSTANT, Some(n))?);
            }
            Op::Not => out.push(instruction(template, op::NOT, None)?),
            Op::And => out.push(instruction(template, op::AND, None)?),
            Op::Or => out.push(instruction(template, op::OR, None)?),
        }
    }
    Ok(out)
}

/// BoolExp opcodes, as [`GameData::render`] reads them.
pub mod op {
    pub const BOOL: i64 = 0;
    pub const BOOL_EXP: i64 = 10;
    pub const INT_EQUAL: i64 = 15;
    pub const INT_GREATER: i64 = 19;
    pub const INT_CONSTANT: i64 = 16;
    pub const AND: i64 = 3;
    pub const OR: i64 = 4;
    pub const NOT: i64 = 5;
}

/// BoolExp `name`'s program, a postfix list of instructions, to edit.
pub fn program<'a>(root: &'a mut Byml, name: &str) -> Result<&'a mut Vec<Byml>> {
    let hash = murmur3(name.as_bytes());
    Ok(table(root, BOOL_EXP.get())?
        .iter_mut()
        .find(|e| has_hash(e, hash))
        .with_context(|| format!("no {} {name}", flag::BOOL_EXP))?
        .as_mut_map()?
        .get_mut("Values")
        .with_context(|| format!("{name} has no Values"))?
        .as_mut_array()?)
}

/// Instruction `code`, with `operand` if any, in the integer types of
/// `template`, an instruction of the same program that has an operand.
/// An Int constant is an I32 whatever `template` holds, as the game keeps
/// its own: one in a read's type reads as 0, so `x > 4` held at 1.
pub fn instruction(template: &[Byml], code: i64, operand: Option<i64>) -> Result<Byml> {
    let [op, arg] = template else {
        bail!("a template instruction takes an operand")
    };
    let typed = |n: i64| match code {
        op::INT_CONSTANT => Ok(Byml::I32(i32::try_from(n)?)),
        _ => like(arg, n),
    };
    let mut out = vec![like(op, code)?];
    out.extend(operand.map(typed).transpose()?);
    Ok(Byml::Array(out))
}

/// Every BoolExp that reads the Bool `from` reads the Bool `to` instead.
/// Returns how many reads moved.
pub fn read_instead(root: &mut Byml, from: &str, to: &str) -> Result<usize> {
    let [from, to] = [from, to].map(|name| i64::from(murmur3(name.as_bytes())));
    let mut moved = 0;
    for exp in table(root, BOOL_EXP.get())? {
        let Some(values) = exp.as_mut_map()?.get_mut("Values") else {
            continue;
        };
        for i in values.as_mut_array()? {
            let i = i.as_mut_array()?;
            let [code, operand] = &i[..] else { continue };
            if code.as_int::<i64>()? == op::BOOL && operand.as_int::<i64>()? == from {
                i[1] = like(&i[1], to)?;
                moved += 1;
            }
        }
    }
    Ok(moved)
}

/// Make BoolExp `name` always false, as `e && !e` of its own program, so
/// it still reads only what it read before.
pub fn never(root: &mut Byml, name: &str) -> Result<()> {
    let values = program(root, name)?;
    let template = (values.iter())
        .filter_map(|v| v.as_array().ok())
        .find(|i| i.len() == 2)
        .with_context(|| format!("{name} reads nothing"))?
        .to_vec();
    let e = values.clone();
    values.extend(e);
    values.push(instruction(&template, op::NOT, None)?);
    values.push(instruction(&template, op::AND, None)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ounce_formats::BymlDoc;

    /// The game's own `x > 4` (`#15a92b27`) keeps its constant in the type
    /// ours takes, whatever the read before it holds.
    #[test]
    fn an_int_constant_takes_the_game_s_own_type() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(PATH).unwrap()).unwrap();
        let table = table(&mut doc.root, BOOL_EXP.get()).unwrap();
        let exp = table.iter().find(|e| has_hash(e, 0x15a9_2b27)).unwrap();
        let values = exp.as_map().unwrap()["Values"].as_array().unwrap();
        let [read, constant, _] = values else {
            panic!("#15a92b27 is `!(x > 4)`: {values:?}")
        };
        let read = read.as_array().unwrap();
        let ours = instruction(read, op::INT_CONSTANT, Some(4)).unwrap();
        assert_eq!(&ours, constant);
        assert_ne!(
            std::mem::discriminant(&read[1]),
            std::mem::discriminant(&constant.as_array().unwrap()[1]),
            "the read's operand and the constant differ in type"
        );
    }

    #[test]
    fn an_exp_reads_its_bools() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let mut doc = BymlDoc::parse(&romfs.read(PATH).unwrap()).unwrap();
        let read = |name: &str| (name.to_string(), murmur3(name.as_bytes()));
        let (opened, shut) = (read("ZootrFakeOpened"), read("ZootrFakeShut"));
        let alias = ("ZootrOpened.1".to_string(), opened.1);
        let both = ("ZootrBoth.1".to_string(), shut.1);
        let exps = [
            (alias.0.clone(), vec![Op::Bool(alias.1)]),
            (
                both.0.clone(),
                vec![Op::Bool(alias.1), Op::Bool(both.1), Op::Not, Op::And],
            ),
        ];
        add_exps(&mut doc.root, &exps).unwrap();
        let gd = GameData::parse(&doc.to_binary()).unwrap();
        assert_eq!(gd.expr(&alias.0).unwrap(), Some(gd.name(alias.1)));
        assert!(gd.implied_by(&alias.0, &opened.0).unwrap());
        let (a, b) = (gd.name(alias.1), gd.name(both.1));
        assert_eq!(gd.expr(&both.0).unwrap(), Some(format!("{a} && !{b}")));
        // Only an `||` chain is implied by one of its terms, never an `&&`.
        assert!(!gd.implied_by(&both.0, &opened.0).unwrap());
        assert!(!gd.implied_by(&both.0, &shut.0).unwrap());
        assert!(add_exps(&mut doc.root, &exps[..1]).is_err(), "added twice");
    }

    #[test]
    fn an_exp_reads_other_exps_and_ors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = BymlDoc::parse(&romfs.read(PATH).unwrap()).unwrap();
        let (bool_name, exp_name) = (
            flag::IS_GET_ITEM_DIN_FIRE.get(),
            flag::SAGE_OF_FOREST_IS_COMPLETED_EXP.get(),
        );
        let program = vec![
            Op::read(&gd, bool_name).unwrap(),
            Op::read(&gd, exp_name).unwrap(),
            Op::Not,
            Op::Or,
        ];
        assert_eq!(program[1], Op::Exp(murmur3(exp_name.as_bytes())));
        let name = "ZootrFake.Exp".to_string();
        add_exps(&mut doc.root, &[(name.clone(), program)]).unwrap();
        let mut ours = GameData::parse(&doc.to_binary()).unwrap();
        ours.learn(bool_name);
        ours.learn(exp_name);
        assert_eq!(
            ours.expr(&name).unwrap(),
            Some(format!("{bool_name} || !{exp_name}"))
        );
    }
}
