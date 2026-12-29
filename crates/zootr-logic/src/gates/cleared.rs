//! The enemies a room takes away for good once its fight is won: a flag
//! their deaths set is all that deletes them.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use ounce_formats::ainb::NodeKind;
use ounce_romfs::Romfs;

use super::{Atom, Expr, Seen, World};
use crate::checks::Cleared;
use crate::known::field;
use crate::per_dump::PerDump;

/// Each enemy its room takes away for good, by its placement.
pub fn cleared(romfs: &Romfs) -> Result<Arc<HashMap<u64, Cleared>>> {
    static KEPT: PerDump<Arc<HashMap<u64, Cleared>>> = PerDump::new();
    KEPT.get(romfs, || Ok(Arc::new(World::load(romfs)?.cleared())))
}

impl World {
    fn cleared(&self) -> HashMap<u64, Cleared> {
        let mut out = HashMap::new();
        for i in 0..self.instances.len() {
            for (n, node) in self.graph(i).nodes.iter().enumerate() {
                let Some(hash) = (node.input(field::LOGIC_DELETE))
                    .and_then(|_| self.placement(i, node.str(field::INSTANCE_NAME)))
                    .filter(|hash| self.gyaml(*hash).starts_with(crate::actors::ENEMY))
                else {
                    continue;
                };
                let gone = self.takes(i, n);
                let Some(flag) = gone.iter().find_map(won) else {
                    continue;
                };
                let (inst, node, output) = self.heard(i, n);
                let cleared = Cleared {
                    flag: flag.to_owned(),
                    graph: self.instances[inst].graph.clone(),
                    node,
                    output,
                };
                out.insert(hash, cleared);
            }
        }
        out
    }

    /// Whatever takes away the enemy node `n` of instance `i` makes: its own
    /// delete, and, for one in a module, what takes the module away or never
    /// makes it.
    fn takes(&self, i: usize, n: usize) -> Vec<Expr> {
        let read = |i, n, name| self.named_input(i, n, name, &mut Seen::default());
        let mut out = vec![read(i, n, field::LOGIC_DELETE)];
        let mut at = i;
        while let Some((up, node)) = self.instances[at].parent {
            out.push(read(up, node, field::PREFAB_ALL_DELETE));
            let made = read(up, node, field::PREFAB_ALL_CREATE);
            out.push(Expr::Not(Box::new(made)));
            at = up;
        }
        out
    }

    /// Where the death of the enemy node `n` of instance `i` makes is heard
    /// on its own: at that node, or, for one in a module, at the node that
    /// runs the module, as several rooms may run the same one.
    fn heard(&self, i: usize, n: usize) -> (usize, usize, String) {
        let (mut at, mut output) = ((i, n), field::DEAD.to_string());
        while let Some(up) = self.instances[at.0].parent {
            let out = (self.graph(at.0).nodes.iter())
                .filter(|m| m.kind == NodeKind::ModuleOutput)
                .find(|m| {
                    let mut from = m.inputs.iter().flat_map(|i| &i.sources);
                    from.any(|s| s.node == at.1 && s.output == output)
                });
            let Some(name) = out.and_then(|m| m.str("Name")) else {
                break;
            };
            (output, at) = (name.to_owned(), up);
        }
        (at.0, at.1, output)
    }
}

/// The flag `gone`, what deletes an enemy, comes down to, when an enemy's
/// death is part of what sets it.
fn won(gone: &Expr) -> Option<&str> {
    let (flag, dies) = lone_flag(gone)?;
    dies.then_some(flag)
}

/// The one flag `gone` comes down to, and whether an enemy's death is part
/// of what sets it. A flag read twice lists what sets it once.
fn lone_flag(gone: &Expr) -> Option<(&str, bool)> {
    match gone {
        Expr::SetFlag(flag, sets) => {
            let ends = [field::DEAD, field::IS_DEATH_EVENT_PLAY];
            let dead = |a: &Atom| matches!(a, Atom::Actor { output, .. } if ends.iter().any(|e| e.get() == output));
            let mut atoms = sets.iter().flat_map(Expr::atoms);
            Some((flag, atoms.any(|a| dead(a) && a.foe().is_some())))
        }
        Expr::Or(v) if v.len() > 1 => {
            let mut won = v.iter().filter_map(won);
            let first = won.next()?;
            won.all(|flag| flag == first).then_some((first, true))
        }
        Expr::And(v) | Expr::Or(v) => {
            let each: Vec<_> = v.iter().map(lone_flag).collect::<Option<_>>()?;
            let (first, _) = *each.first()?;
            let same = each.iter().all(|(flag, _)| *flag == first);
            same.then(|| (first, each.iter().any(|(_, dies)| *dies)))
        }
        Expr::Not(e) => match e.lone() {
            Expr::Not(e) => lone_flag(e),
            _ => None,
        },
        Expr::Const(_) | Expr::Atom(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(flag: &str) -> Expr {
        let dead = Atom::Actor {
            name: format!("{}Fake", crate::actors::ENEMY),
            output: field::DEAD.to_string(),
            hash: Some(1),
        };
        Expr::SetFlag(flag.into(), vec![Expr::Atom(dead)])
    }

    #[test]
    fn a_room_is_won_by_the_one_flag_that_takes_its_enemies() {
        let not = |e: Expr| Expr::Not(Box::new(e));
        assert_eq!(won(&set("Won")), Some("Won"));
        let again = Expr::SetFlag("Won".into(), vec![]);
        let twice = Expr::And(vec![set("Won"), not(Expr::And(vec![not(again)]))]);
        assert_eq!(won(&twice), Some("Won"));
        assert_eq!(won(&not(set("Won"))), None, "gone until it's won");
        assert_eq!(won(&Expr::Or(vec![set("Won"), set("Other")])), None);
        let by_hand = Expr::SetFlag("Won".into(), vec![Expr::Const(true)]);
        assert_eq!(won(&by_hand), None, "no enemy sets it");
    }
}
