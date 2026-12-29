//! BoolExps a seed adds or rewrites: postfix programs over Bools and
//! other BoolExps.

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, Fields, murmur3};

use super::super::exps::op;
use super::*;

/// One instruction of a BoolExp program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Push a Bool, by hash.
    Bool(u32),
    /// Push another BoolExp, by hash.
    Exp(u32),
    /// Push whether an Int, by hash, is a number.
    IntIs(u32, i64),
    /// Push whether an Int, by hash, is above a number.
    IntAbove(u32, i64),
    Not,
    And,
    Or,
}

impl Op {
    /// Push `name`'s entry, a Bool or a BoolExp in `gd`.
    pub fn read(gd: &GameData, name: &str) -> Result<Self> {
        let hash = murmur3(name);
        match gd.kind(hash) {
            Some("Bool") => Ok(Self::Bool(hash)),
            Some(k) if k == BOOL_EXP.get() => Ok(Self::Exp(hash)),
            other => bail!("{name} is {other:?}, not a Bool or a {}", field::BOOL_EXP),
        }
    }
}

/// Append a BoolExp named each of `exps`, running its program. A Presence
/// names one flag, so this is how one reads a Bool whose name isn't known
/// (a chest's opened flag), or two Bools at once.
///
/// One that reads a BoolExp as a Bool is refused, since the two are entries
/// of different tables.
pub fn add_exps(root: &mut Byml, exps: &[(String, Vec<Op>)]) -> Result<()> {
    let mut taken = taken(root)?;
    let table = table(root, BOOL_EXP.get())?;
    let first = table
        .first()
        .with_context(|| format!("the {} table is empty", field::BOOL_EXP))?
        .as_map()?
        .clone();
    let template = (table.iter())
        .filter_map(|e| e.look("Values")?.as_array().ok())
        .find_map(template)
        .context("no BoolExp reads an entry")?;
    let named = table
        .iter()
        .filter_map(|e| e.look("Hash")?.as_int::<u32>().ok());
    let known: HashSet<u32> = named.chain(exps.iter().map(|(n, _)| murmur3(n))).collect();
    for (name, program) in exps {
        let wrong = program
            .iter()
            .find(|op| matches!(op, Op::Bool(of) if known.contains(of)));
        ensure!(
            wrong.is_none(),
            "{name} reads a BoolExp as a Bool: {wrong:?}"
        );
        let hash = new_hash(&mut taken, name)?;
        let mut entry = first.clone();
        set(&mut entry, "Hash", hash)?;
        let values = instructions(&template, program)?;
        entry.insert("Values".into(), Byml::Array(values));
        table.push(Byml::Map(entry));
    }
    Ok(())
}

/// BoolExp `name` runs `program` instead of its own.
pub fn rewrite(root: &mut Byml, name: &str, program: &[Op]) -> Result<()> {
    let values = program_mut(root, name)?;
    *values = instructions(&template_of(values, name)?, program)?;
    Ok(())
}

/// BoolExp `name` runs `more` after its own program, whose value is on the
/// stack by then.
pub fn extend(root: &mut Byml, name: &str, more: &[Op]) -> Result<()> {
    let values = program_mut(root, name)?;
    values.extend(instructions(&template_of(values, name)?, more)?);
    Ok(())
}

/// Make BoolExp `name` always false, as `e && !e` of its own program, so
/// it still reads only what it read before.
pub fn never(root: &mut Byml, name: &str) -> Result<()> {
    let values = program_mut(root, name)?;
    values.extend_from_within(..);
    extend(root, name, &[Op::Not, Op::And])
}

/// Every BoolExp that reads the Bool `from` reads the Bool `to` instead.
/// Returns how many reads moved.
pub fn read_instead(root: &mut Byml, from: &str, to: &str) -> Result<usize> {
    let [from, to] = [from, to].map(|name| i64::from(murmur3(name)));
    let mut moved = 0;
    for exp in table(root, BOOL_EXP.get())? {
        let Some(values) = exp.as_mut_map()?.get_mut("Values") else {
            continue;
        };
        for i in values.as_mut_array()? {
            let i = i.as_mut_array()?;
            let [code, operand] = &i[..] else { continue };
            if int(code)? == op::BOOL && int(operand)? == from {
                i[1] = like(&i[1], to)?;
                moved += 1;
            }
        }
    }
    Ok(moved)
}

/// BoolExp `name`'s program, a postfix list of instructions, to edit.
pub fn program_mut<'a>(root: &'a mut Byml, name: &str) -> Result<&'a mut Vec<Byml>> {
    let entry = entry_mut(root, BOOL_EXP.get(), murmur3(name), &name)?;
    let values = entry.get_mut("Values");
    Ok(values
        .with_context(|| format!("{name} has no Values"))?
        .as_mut_array()?)
}

/// An instruction's opcode and operand, for their integer types.
type Template = [Byml; 2];

/// The first of `values` with an operand.
fn template(values: &[Byml]) -> Option<Template> {
    (values.iter()).find_map(|step| step.as_array().ok()?.to_vec().try_into().ok())
}

/// [`template`] of BoolExp `name`'s own program.
fn template_of(values: &[Byml], name: &str) -> Result<Template> {
    template(values).with_context(|| format!("{name} reads nothing"))
}

/// `program` as instructions, in the integer types of `template`.
fn instructions(template: &Template, program: &[Op]) -> Result<Vec<Byml>> {
    let [code, arg] = template;
    let bare = |op: i64| Ok(vec![Byml::Array(vec![like(code, op)?])]);
    let reads = |op: i64, of: u32| -> Result<_> {
        Ok(Byml::Array(vec![like(code, op)?, typed(Some(arg), of)?]))
    };
    // An Int constant is an I32 whatever the template holds, as the game
    // keeps its own: one in a read's type reads as 0, so `x > 4` held at 1.
    let compares = |op: i64, of: u32, n: i64| {
        let constant = vec![like(code, op::INT_CONSTANT)?, Byml::I32(i32::try_from(n)?)];
        Ok(vec![reads(op, of)?, Byml::Array(constant)])
    };
    let steps = program.iter().map(|op| match *op {
        Op::Bool(of) => Ok(vec![reads(op::BOOL, of)?]),
        Op::Exp(of) => Ok(vec![reads(op::BOOL_EXP, of)?]),
        Op::IntIs(of, n) => compares(op::INT_EQUAL, of, n),
        Op::IntAbove(of, n) => compares(op::INT_GREATER, of, n),
        Op::Not => bare(op::NOT),
        Op::And => bare(op::AND),
        Op::Or => bare(op::OR),
    });
    Ok(steps.collect::<Result<Vec<_>>>()?.concat())
}

#[cfg(test)]
mod tests {
    use super::super::tests::dump;
    use super::*;
    use crate::known::flag;

    /// The game's own `x > 4` (`#15a92b27`) keeps its constant in the type
    /// ours takes, whatever the read before it holds.
    #[test]
    fn an_int_constant_takes_the_game_s_own_type() {
        let Some(mut doc) = dump() else { return };
        let table = table(&mut doc.root, BOOL_EXP.get()).unwrap();
        let exp = table.iter().find(|e| has_hash(e, 0x15a9_2b27)).unwrap();
        let values = exp.as_map().unwrap()["Values"].as_array().unwrap();
        let [read, constant, _] = values else {
            panic!("#15a92b27 is `!(x > 4)`: {values:?}")
        };
        let template = template(values).unwrap();
        let ours = instructions(&template, &[Op::IntAbove(0, 4)]).unwrap();
        assert_eq!(&ours[1], constant);
        let read = read.as_array().unwrap();
        assert_ne!(
            std::mem::discriminant(&read[1]),
            std::mem::discriminant(&constant.as_array().unwrap()[1]),
            "the read's operand and the constant differ in type"
        );
    }

    #[test]
    fn an_exp_reads_its_bools() {
        let Some(mut doc) = dump() else { return };
        let read = |name: &str| (name.to_string(), murmur3(name));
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
        let nested = murmur3(flag::SAGE_OF_FOREST_IS_AFTER_STEP08_EXP);
        for (name, read, taken) in [
            ("ZootrFakePlain", Op::Bool(nested), false),
            ("ZootrFakeNested", Op::Exp(nested), true),
        ] {
            let added = add_exps(&mut doc.root, &[(name.into(), vec![read])]);
            assert_eq!(added.is_ok(), taken, "{name}");
        }
    }

    /// Only a Bool that alone makes the whole program true implies it: not
    /// one an `!` turns over further on, and one beside an `&&` it's no
    /// part of still does.
    #[test]
    fn a_bool_implies_only_what_it_alone_makes_true() {
        let Some(mut doc) = dump() else { return };
        let (one, two) = (murmur3("ZootrFakeOne"), murmur3("ZootrFakeTwo"));
        let exp = |name: &str, program: Vec<Op>| (name.to_owned(), program);
        let exps = [
            exp(
                "ZootrNeither.1",
                vec![Op::Bool(one), Op::Bool(two), Op::Or, Op::Not],
            ),
            exp(
                "ZootrEither.1",
                vec![Op::Bool(one), Op::Bool(two), Op::Bool(one), Op::And, Op::Or],
            ),
        ];
        add_exps(&mut doc.root, &exps).unwrap();
        let gd = GameData::parse(&doc.to_binary()).unwrap();
        let implied = |exp: &str, name: &str| gd.implied_by(exp, name).unwrap();
        assert!(!implied("ZootrNeither.1", "ZootrFakeOne"), "!(a || b)");
        assert!(!implied("ZootrNeither.1", "ZootrFakeTwo"));
        assert!(implied("ZootrEither.1", "ZootrFakeOne"), "a || (b && a)");
        assert!(!implied("ZootrEither.1", "ZootrFakeTwo"));
    }

    #[test]
    fn an_exp_reads_other_exps_and_ors() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gd = GameData::load(&romfs).unwrap();
        let mut doc = document(&romfs).unwrap();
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
        assert_eq!(program[1], Op::Exp(murmur3(exp_name)));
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
