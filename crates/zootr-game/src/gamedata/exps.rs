//! What a `BoolExp` says. It's a derived flag, stored as a postfix program
//! over other entries: a Presence or a map swap names one, and the program
//! reads quest step enums, counts and Bools.

use std::collections::HashSet;

use anyhow::{Context, Result, bail};
use ounce_formats::{Byml, murmur3};

use super::{BOOL_EXP, GameData, int};
use crate::known::field;

/// The opcodes. Flag names give them away: `HaveDefeatedEnemy_X` is an Int's
/// `> 0`, `IsAfter_` and a step an Enum's `>`, `IsCompleted` its `==`.
pub(super) mod op {
    /// Push a Bool.
    pub const BOOL: i64 = 0;
    pub const BOOL_ARRAY: i64 = 8;
    /// Push another BoolExp.
    pub const BOOL_EXP: i64 = 10;
    /// Compare an Enum with the [`ENUM_CONSTANT`] that comes next.
    pub const ENUM_EQUAL: i64 = 1;
    pub const ENUM_LESS: i64 = 11;
    pub const ENUM_GREATER: i64 = 12;
    pub const ENUM_CONSTANT: i64 = 2;
    /// Compare an Int with the [`INT_CONSTANT`] that comes next.
    pub const INT_EQUAL: i64 = 15;
    pub const INT_LESS: i64 = 18;
    pub const INT_GREATER: i64 = 19;
    pub const INT_CONSTANT: i64 = 16;
    pub const NOT: i64 = 5;
    pub const AND: i64 = 3;
    pub const OR: i64 = 4;
}

/// One instruction: its opcode, and its operand if it has one.
type Step = (i64, Option<i64>);

/// The program of BoolExp `entry`.
fn steps(entry: &Byml) -> Result<Vec<Step>> {
    let values = entry.as_map()?.get("Values").context("no Values")?;
    (values.as_array()?.iter())
        .map(|step| {
            let step = step.as_array()?;
            let code = int(step.first().context("an empty instruction")?)?;
            Ok((code, step.get(1).map(int).transpose()?))
        })
        .collect()
}

/// A rendered operand and its top-level operator, which decides whether it
/// needs parens inside a bigger expression.
type Term = (String, Option<&'static str>);

fn pop(stack: &mut Vec<Term>) -> Result<Term> {
    stack
        .pop()
        .with_context(|| format!("{} stack underflow", field::BOOL_EXP))
}

/// `t` as an operand of `op`. Chains of one operator stay flat, and a
/// comparison only needs parens under `!`.
fn operand((text, top): Term, op: &str) -> String {
    match top {
        Some("cmp") if op != "!" => text,
        Some(t) if t != op => format!("({text})"),
        _ => text,
    }
}

impl GameData {
    /// The BoolExp `hash`, `None` for any other kind of entry.
    fn exp(&self, hash: u32) -> Option<&Byml> {
        self.entry(hash)
            .filter(|_| self.kind(hash) == Some(BOOL_EXP.get()))
    }

    /// Every BoolExp, in no order.
    fn exps(&self) -> impl Iterator<Item = &Byml> {
        self.of_kind(BOOL_EXP.get()).filter_map(|h| self.entry(h))
    }

    /// A BoolExp as infix, or `None` for any other kind of entry.
    pub fn expr(&self, name: &str) -> Result<Option<String>> {
        self.expr_of(murmur3(name))
    }

    /// [`Self::expr`] by hash.
    pub fn expr_of(&self, hash: u32) -> Result<Option<String>> {
        let render = |e| self.render(e).with_context(|| self.bare(hash));
        self.exp(hash).map(render).transpose()
    }

    /// BoolExp `entry` as infix.
    fn render(&self, entry: &Byml) -> Result<String> {
        let mut stack: Vec<Term> = Vec::new();
        for (code, arg) in steps(entry)? {
            let arg = || arg.context("missing operand");
            let name = || -> Result<String> { Ok(self.name(arg()? as u32)) };
            let cmp = |op| -> Result<Term> { Ok((format!("{} {op}", name()?), Some("cmp"))) };
            let term = match code {
                op::BOOL | op::BOOL_ARRAY | op::BOOL_EXP => (name()?, None),
                op::ENUM_EQUAL | op::INT_EQUAL => cmp("==")?,
                op::ENUM_LESS | op::INT_LESS => cmp("<")?,
                op::ENUM_GREATER | op::INT_GREATER => cmp(">")?,
                // Constants complete the comparison pushed just before.
                op::ENUM_CONSTANT => (format!("{} {}", pop(&mut stack)?.0, name()?), Some("cmp")),
                op::INT_CONSTANT => (format!("{} {}", pop(&mut stack)?.0, arg()?), Some("cmp")),
                op::NOT => (format!("!{}", operand(pop(&mut stack)?, "!")), None),
                op::AND | op::OR => {
                    let op = if code == op::AND { "&&" } else { "||" };
                    let (b, a) = (pop(&mut stack)?, pop(&mut stack)?);
                    let text = format!("{} {op} {}", operand(a, op), operand(b, op));
                    (text, Some(op))
                }
                code => bail!("unknown {} opcode {code}", field::BOOL_EXP),
            };
            stack.push(term);
        }
        match stack.pop() {
            Some((text, _)) if stack.is_empty() => Ok(text),
            _ => bail!("{} left {} values", field::BOOL_EXP, stack.len() + 1),
        }
    }

    /// Whether setting Bool `name` makes BoolExp `exp` true: `exp` is an
    /// `||` chain with `name` as one plain term.
    pub fn implied_by(&self, exp: &str, name: &str) -> Result<bool> {
        let Some(exp) = self.exp(murmur3(exp)) else {
            return Ok(false);
        };
        let (steps, hash) = (steps(exp)?, murmur3(name));
        let reads = |&(code, arg): &Step| code == op::BOOL && arg.map(|a| a as u32) == Some(hash);
        let negated = |i: usize| steps.get(i + 1).is_some_and(|s| s.0 == op::NOT);
        let plain = (steps.iter().enumerate()).any(|(i, s)| reads(s) && !negated(i));
        Ok(plain && steps.iter().all(|s| s.0 != op::AND))
    }

    /// Every hash a BoolExp reads, plus its constants: enough to tell
    /// whether any derived flag depends on a given one.
    pub fn read_by_exps(&self) -> HashSet<u32> {
        self.exps()
            .filter_map(|e| steps(e).ok())
            .flatten()
            .filter_map(|(_, arg)| arg)
            .map(|h| h as u32)
            .collect()
    }

    /// The entries BoolExp `hash` reads, without its constants, or none
    /// for any other kind of entry.
    pub fn exp_inputs(&self, hash: u32) -> Vec<u32> {
        let steps = self.exp(hash).and_then(|e| steps(e).ok());
        let mut inputs: Vec<u32> = (steps.into_iter().flatten())
            .filter(|(code, _)| ![op::ENUM_CONSTANT, op::INT_CONSTANT].contains(code))
            .filter_map(|(_, arg)| Some(arg? as u32))
            .filter(|&h| self.entry(h).is_some())
            .collect();
        inputs.sort_unstable();
        inputs.dedup();
        inputs
    }

    /// Every BoolExp, rendered, so a bad opcode shows up in selftest.
    /// Returns how many there are.
    pub fn check_all(&self) -> Result<usize> {
        self.exps()
            .try_fold(0, |n, exp| self.render(exp).map(|_| n + 1))
    }
}
