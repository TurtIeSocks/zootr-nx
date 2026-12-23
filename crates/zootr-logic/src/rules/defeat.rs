//! `defeat`: beating the enemies an entry waits on, whichever kinds the
//! seed drew there (enemy randomizer spec, "Logic: `defeat`"). A rule
//! writes the bare word, and the entry it sits in says whose enemies: a
//! room flag's are its `defeats`, a check's are the ones its chest's gate
//! reads. At load the word takes its entry's scope, `defeat:#1a2b3c4d`
//! for a flag and `defeat:<hash>` for a check, so no entry names a hash in
//! its rule. A keys file's rule sits in no entry: it writes the scope out.

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;

use super::{Book, Ctx, Expr, Need};

/// The word, as rules write it.
pub const DEFEAT: &str = "defeat";

/// `expr` with each bare `defeat` scoped to `scope`. Whether it had one.
pub(super) fn scope(expr: &mut Expr, scope: &str) -> bool {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => {
            (exprs.iter_mut()).fold(false, |found, e| self::scope(e, scope) | found)
        }
        Expr::Word(word) if word == DEFEAT => {
            *word = format!("{DEFEAT}:{scope}");
            true
        }
        Expr::Word(_) => false,
    }
}

/// Whether `expr` asks to `defeat`, scoped or not.
pub(super) fn asks(expr: &Expr) -> bool {
    match expr {
        Expr::All(exprs) | Expr::Any(exprs) => exprs.iter().any(asks),
        Expr::Word(word) => word == DEFEAT || word.starts_with(&format!("{DEFEAT}:")),
    }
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
