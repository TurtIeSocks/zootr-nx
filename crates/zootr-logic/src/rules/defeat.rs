//! `defeat`: beating the enemies an entry waits on, whichever kinds the
//! seed drew there (enemy randomizer spec, "Logic: `defeat`"). A rule
//! writes the bare word, and the entry it sits in says whose enemies: a
//! room flag's are its `defeats`, a check's are the ones its chest's gate
//! reads. At load the word takes its entry's scope, `defeat:#1a2b3c4d`
//! for a flag and `defeat:<hash>` for a check, so no entry names a hash in
//! its rule. A keys file's rule sits in no entry: it writes the scope out.
//!
//! `beaten:<enemy>` is the other way round: having beaten one of a kind,
//! wherever the seed drew it. The Dream World's rematches wait on it.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;

use super::{Book, Ctx, Expr, Need};
use crate::names::slug;

/// The word, as rules write it.
pub const DEFEAT: &str = "defeat";

/// The word for a kind beaten anywhere: `beaten:wolfos`.
pub const BEATEN: &str = "beaten";

/// `expr` with each bare `defeat` scoped to `scope`. Whether it had one.
pub(super) fn scope(expr: &mut Expr, scope: &str) -> bool {
    let mut found = false;
    for word in expr.words_mut().filter(|w| *w == DEFEAT) {
        *word = format!("{DEFEAT}:{scope}");
        found = true;
    }
    found
}

/// Whether `expr` asks to `defeat`, scoped or not.
pub(super) fn asks(expr: &Expr) -> bool {
    let scoped = |w: &str| (w.strip_prefix(DEFEAT)).is_some_and(|s| s.starts_with(':'));
    expr.words().any(|w| w == DEFEAT || scoped(w))
}

/// A room flag's scope.
pub(super) fn flag_scope(hash: u32) -> String {
    format!("#{hash:08x}")
}

impl Book {
    /// What `defeat` scoped to `scope` needs: what beats each kind standing
    /// at its placements, all of them.
    pub(super) fn defeat(&self, scope: &str, ctx: &Ctx) -> Result<Need> {
        // Looked up with no seed's enemies too, so a wrong scope fails at load.
        let foes: Vec<u64> = match scope.strip_prefix('#') {
            Some(hex) => {
                let hash = u32::from_str_radix(hex, 16)?;
                let flags = self.rooms.iter().flat_map(|r| &r.file.flag);
                let flag = (flags.into_iter().find(|f| f.hash == hash))
                    .with_context(|| format!("no room flag {scope} to defeat for"))?;
                flag.defeats.clone()
            }
            None => {
                let hash: u64 = scope.parse()?;
                let Some(read) = &ctx.defeats else {
                    return Ok(Need::Always);
                };
                let foes = read.chest(hash);
                foes.with_context(|| format!("check {hash}'s gate waits on no enemy"))?
                    .to_vec()
            }
        };
        ensure!(!foes.is_empty(), "`defeat` for {scope} names no enemy");
        let Some(read) = &ctx.defeats else {
            return Ok(Need::Always);
        };
        let needs = foes.iter().map(|foe| {
            let kind = read
                .kind(*foe)
                .with_context(|| format!("{foe} isn't drawn"))?;
            let hash = murmur3(kind);
            let kind = (self.kinds.iter().find(|k| k.hash == hash))
                .with_context(|| format!("no kind row for {kind}"))?;
            self.need(&kind.expr, ctx)
        });
        Ok(Need::All(needs.collect::<Result<_>>()?))
    }

    /// What having beaten one `enemy` needs, named as its kind row is
    /// (`wolfos` for `Enemy Wolfos`): any room flag set as one falls, where
    /// this seed's draw left it. One that sets no flag isn't counted, so a
    /// seed that drew none by a flag never meets it.
    pub(super) fn beaten(&self, enemy: &str, ctx: &Ctx) -> Result<Need> {
        let Some(read) = &ctx.defeats else {
            return Ok(Need::Always);
        };
        let row = format!("enemy-{enemy}");
        let kind = (self.kinds.iter().find(|k| slug(&k.name) == row))
            .with_context(|| format!("no enemy `{enemy}` to have beaten"))?;
        let is_kind = |foe: &u64| read.kind(*foe).is_some_and(|k| murmur3(k) == kind.hash);
        let flags = self.rooms.iter().filter(|r| r.live);
        let flags = flags.flat_map(|r| &r.file.flag);
        let set: BTreeSet<u32> = (flags.filter(|f| f.defeats.iter().any(is_kind)))
            .map(|f| f.hash)
            .collect();
        Ok(match set.is_empty() {
            true => Need::Never,
            false => Need::Any(
                (set.into_iter())
                    .map(|h| Need::Flag(flag_scope(h)))
                    .collect(),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::files::ABILITIES;

    /// A keys file's rule sits in no entry, so it writes the scope out:
    /// a flag that's gone or that no enemy sets fails at load, before a
    /// seed's enemies are known.
    #[test]
    fn a_scope_written_out_is_a_flag_enemies_set() {
        let gone = (ABILITIES, "a = \"defeat:#0badf1a6\"");
        let err = format!("{:#}", Book::from_files(&[gone]).err().unwrap());
        assert!(err.contains("#0badf1a6"), "{err}");
    }
}
