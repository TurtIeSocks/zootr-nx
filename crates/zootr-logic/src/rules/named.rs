//! What the rules name of the game: its flags, and the things it places.

use std::collections::HashSet;

use super::{Book, Expr, flag_hash, flag_named};

/// The flags and placements a book's rules name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub flags: HashSet<u32>,
    pub placements: HashSet<u64>,
}

impl Named {
    /// The flags and placements the words of `expr` name: `flag:#1a2b3c4d`,
    /// `defeat:#1a2b3c4d`, `defeat:123`.
    fn read(&mut self, expr: &Expr) {
        for word in expr.words() {
            let of = word.split_once(':').map_or("", |(_, of)| of);
            self.flags.extend(flag_named(word));
            if of.starts_with('#') {
                self.flags.extend(flag_hash(of));
            }
            self.placements.extend(of.parse::<u64>());
        }
    }
}

impl Book {
    /// What every rule names, and what each entry with a rule or a note of
    /// its own stands for: a flag, a soil, a water marker, a rupee, a block
    /// to push. A check alone isn't one: that it's there says nothing of
    /// what brings it out. Nor is what an entry's `why` and evidence tell.
    pub fn names(&self) -> Named {
        let mut named = Named::default();
        let all = self.each_rule(&mut |_, expr, _| {
            named.read(expr);
            Ok(())
        });
        all.expect("reading a rule's words can't fail");
        named.flags.extend(self.keepers.keys());
        for file in self.rooms.iter().map(|r| &r.file) {
            named.flags.extend(file.flag.iter().map(|f| f.hash));
            let placed = (file.bean.iter().map(|b| b.soil))
                .chain(file.level.iter().map(|l| l.marker))
                .chain(file.rupee.iter().map(|r| r.rupee))
                .chain(file.pushable.iter().map(|p| p.hash));
            named.placements.extend(placed);
        }
        named
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::parse;

    #[test]
    fn a_rule_names_flags_and_placements() {
        let rule = "flag:#0000fa4e and (swim or defeat:#0000fa4f) and defeat:77";
        let mut named = Named::default();
        named.read(&parse(rule).unwrap());
        let want = Named {
            flags: [0xfa4e, 0xfa4f].into(),
            placements: [77].into(),
        };
        assert_eq!(named, want);
    }
}
