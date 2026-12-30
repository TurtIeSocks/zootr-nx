//! The quest steps a spot needs first: read from a gate's expressions, or
//! named for a gift's flow.

use oot_api::{Step, SubEventGetSwordBigGoron};

use super::Steps;
use zootr_edits::gifts::Gift;
use zootr_game::gamedata::GameData;
use zootr_game::known::{ActorName, actor};
use zootr_ids::steps;
use zootr_logic::gates;

/// The quest step a gift's flow needs first, where a test preset already
/// records it. Anju gives her egg only before the trades it starts, which
/// Biggoron's leave done.
const STEPS: [(&ActorName, Step); 2] = [
    (
        actor::NPC_GORON_BIGGORON_ADULT,
        SubEventGetSwordBigGoron::Step11,
    ),
    (actor::NPC_HYLIA_049_ADULT, SubEventGetSwordBigGoron::Ready),
];

/// The `(challenge, step)` a BoolExp rendered as `Step_<challenge> ==
/// <step>` asks for, and `None` for any other expression.
pub(super) fn step_of(expr: &str) -> Option<(String, String)> {
    let (saved, step) = compared(expr, "==")?;
    Some((saved.strip_prefix(steps::SAVED)?.into(), step.into()))
}

/// The enum and value a BoolExp rendered as `NAME OP VALUE` compares.
pub(super) fn compared<'a>(expr: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let (name, value) = expr.split_once(&format!(" {op} "))?;
    let one = |s: &str| !s.is_empty() && !s.contains(' ');
    (one(name) && one(value)).then_some((name, value))
}

/// The quest steps that open `expr`: for each quest it reads past a step,
/// directly or through a BoolExp like the Spirit sage's "after step 9" one,
/// the step after it. A boss's heart container appears once its quest is
/// past the boss.
pub(super) fn quests(gd: &GameData, expr: &gates::Expr) -> Steps {
    let past = |atom: &gates::Atom| match atom {
        gates::Atom::After { name, value } => Some((name.clone(), value.clone())),
        gates::Atom::Exp(exp) => {
            let rendered = gd.expr(exp).ok()??;
            let (name, value) = compared(&rendered, ">")?;
            Some((name.to_owned(), value.to_owned()))
        }
        _ => None,
    };
    let next = |(name, value): (String, String)| {
        let order = gd.enum_values(&name)?;
        let after = order.into_iter().skip_while(|s| *s != value).nth(1)?;
        Some((name.strip_prefix(steps::SAVED)?.to_owned(), after))
    };
    expr.quests()
        .into_iter()
        .filter_map(past)
        .filter_map(next)
        .collect()
}

pub(super) fn steps(gift: &Gift) -> Steps {
    let of = STEPS.iter().filter(|(giver, ..)| giver.flow() == gift.flow);
    of.map(|&(_, step)| steps::named(step)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oot_api::GetStoneOfFire;

    #[test]
    fn a_step_is_read_from_its_expression() {
        needs_names!();
        let ruby = steps::named(GetStoneOfFire::Complete);
        let saved = steps::saved(&ruby.0);
        assert_eq!(step_of(&format!("{saved} == {}", ruby.1)), Some(ruby));
        assert_eq!(step_of(&format!("{saved} > Step02")), None);
        assert_eq!(step_of("Step_A == B && Step_C == D"), None);
        assert_eq!(step_of("IsGet.Item_A"), None);
    }
}
