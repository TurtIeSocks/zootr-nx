//! `defeat`: beating the enemies an entry waits on, whichever kinds the
//! seed drew there (enemy randomizer spec, "Logic: `defeat`"). A rule
//! writes the bare word, and the entry it sits in says whose enemies: a
//! room flag's are its `defeats`, a check's are the ones its chest's gate
//! reads. At load the word takes its entry's scope, `defeat:#1a2b3c4d`
//! for a flag and `defeat:<hash>` for a check, so no entry names a hash in
//! its rule. A link has no enemies of its own, and a keys file's rule sits
//! in no entry: they write the scope out. A link into a room that locks
//! names the flag its enemies set, one past an enemy in the way names that
//! enemy's placement, as `defeat:<hash>` too.
//!
//! A kind whose soul is shuffled asks for that too: a statue can't be beaten.
//!
//! `beaten:<enemy>` is the other way round: having beaten one of a kind,
//! wherever the seed drew it. The Dream World's rematches wait on it.
//!
//! `own:<placement>` is met while the game's own kind stands there, for a
//! way that works on that kind alone: an Anubis lured into its room's fire
//! trap, a Baby Dodongo's blast at a cracked wall.

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use ounce_formats::murmur3;

use super::{Book, Ctx, Expr, Need};
use crate::foes;
use crate::holders::enemies::Defeats;
use crate::names::slug;
use crate::world::{Era, eras_of};

/// The word, as rules write it.
pub const DEFEAT: &str = "defeat";

/// The word for a kind beaten anywhere: `beaten:wolfos`.
pub const BEATEN: &str = "beaten";

/// The word for a placement whose enemy is the game's own.
pub const OWN: &str = "own";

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
    expr.words().any(|w| w == DEFEAT || scope_of(w).is_some())
}

/// What `word` scopes `defeat` to, when it's one.
pub(super) fn scope_of(word: &str) -> Option<&str> {
    word.strip_prefix(DEFEAT)?.strip_prefix(':')
}

fn no_enemy(hash: u64) -> String {
    format!("no enemy is placed at {hash}")
}

/// A room flag's scope.
pub(super) fn flag_scope(hash: u32) -> String {
    format!("#{hash:08x}")
}

impl Book {
    /// What `defeat` scoped to `scope` needs: what beats each kind standing
    /// at its placements, all of them. Always met with no seed's enemies
    /// read.
    pub(super) fn defeat(&self, scope: &str, ctx: &Ctx) -> Result<Need> {
        match self.beats(scope, ctx)? {
            Some(rule) => self.need(&rule, ctx),
            None => Ok(Need::Always),
        }
    }

    /// The rule `defeat` scoped to `scope` stands for: each kind's own, as
    /// this seed drew them. `None` with no seed's enemies read.
    pub(super) fn beats(&self, scope: &str, ctx: &Ctx) -> Result<Option<Expr>> {
        let read = ctx.defeats.as_deref();
        let Some(hex) = scope.strip_prefix('#') else {
            let hash: u64 = scope.parse()?;
            let beat = |read: &Defeats| self.beat(read, read.chest(hash).unwrap_or(&[hash]));
            return read.map(beat).transpose();
        };
        // Looked up with no seed's enemies too, so a wrong flag fails at load.
        let setters = self.setters(u32::from_str_radix(hex, 16)?);
        ensure!(!setters.is_empty(), "no enemy sets room flag {scope}");
        let Some(read) = read else {
            return Ok(None);
        };
        if let [(_, foes)] = setters[..] {
            return self.beat(read, foes).map(Some);
        }
        let ages = setters.into_iter().map(|(eras, foes)| {
            let eras = eras.iter().map(|e| Expr::Word(e.word().to_owned()));
            Ok(Expr::All(vec![
                Expr::Any(eras.collect()),
                self.beat(read, foes)?,
            ]))
        });
        Ok(Some(Expr::Any(ages.collect::<Result<_>>()?)))
    }

    /// The enemies that set room flag `hash`, by the ages they're there
    /// for: an area's two maps each place their own.
    fn setters(&self, hash: u32) -> Vec<(Vec<Era>, &[u64])> {
        let mut found: Vec<(Vec<Era>, &[u64])> = Vec::new();
        for room in &self.rooms {
            let flags = room.file.flag.iter().filter(|f| f.hash == hash);
            for flag in flags.filter(|f| !f.defeats.is_empty()) {
                let setters = (eras_of(&room.node), flag.defeats.as_slice());
                if !found.contains(&setters) {
                    found.push(setters);
                }
            }
        }
        found
    }

    /// What beats every one of the enemies placed at `foes`, each kind's
    /// rule and soul once.
    fn beat(&self, read: &Defeats, foes: &[u64]) -> Result<Expr> {
        let mut rules: Vec<Expr> = Vec::new();
        for foe in foes {
            let kind = (read.kind(*foe)).with_context(|| no_enemy(*foe))?;
            let hash = murmur3(kind);
            let row = (self.kinds.iter().find(|k| k.hash == hash))
                .with_context(|| format!("no kind row for {kind}"))?;
            let soul = foes::soul_of(kind).map(|s| Expr::Word(s.word.word().to_owned()));
            for rule in [Some(row.expr.clone()), soul].into_iter().flatten() {
                if !rules.contains(&rule) {
                    rules.push(rule);
                }
            }
        }
        Ok(Expr::All(rules))
    }

    /// Whether the enemy placed at `hash` is still the game's own kind.
    /// Always met with no seed's enemies read.
    pub(super) fn own(&self, hash: &str, ctx: &Ctx) -> Result<Need> {
        let hash: u64 = hash.parse()?;
        let Some(read) = &ctx.defeats else {
            return Ok(Need::Always);
        };
        Ok(match read.own(hash).with_context(|| no_enemy(hash))? {
            true => Need::Always,
            false => Need::Never,
        })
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
    use oot_api::Placement;

    use super::*;
    use crate::rules::files::ABILITIES;
    use crate::rules::rooms::Link;

    /// A keys file's rule sits in no entry, so it writes the scope out:
    /// a flag that's gone or that no enemy sets fails at load, before a
    /// seed's enemies are known.
    #[test]
    fn a_scope_written_out_is_a_flag_enemies_set() {
        let gone = (ABILITIES, "a = \"defeat:#0badf1a6\"");
        let err = format!("{:#}", Book::from_files(&[gone]).err().unwrap());
        assert!(err.contains("#0badf1a6"), "{err}");
    }

    /// The rooms that shut Link in with an enemy who has a soul, by the end
    /// of their leaf.
    const LOCKING: [(&str, Placement); 8] = [
        ("jabu-jabu/room-06-big-octo-room", Placement::BigOcto),
        (
            "fire-temple/room-03-lower-flare-dancer",
            Placement::FireTempleLowerFlareDancer,
        ),
        (
            "fire-temple/room-24-upper-flare-dancer",
            Placement::FireTempleUpperFlareDancer,
        ),
        ("water-temple/room-22-dark-link-room", Placement::DarkLink),
        (
            "shadow-temple/room-04-dead-hand-room",
            Placement::ShadowTempleDeadHand,
        ),
        (
            "spirit-temple/room-32-nabooru-room",
            Placement::NabooruIronKnuckle,
        ),
        (
            "bottom-of-the-well/room-08-dead-hand-room",
            Placement::WellDeadHand,
        ),
        (
            "bottom-of-the-well/room-11-scrub-chest-room",
            Placement::WellDeadHand,
        ),
    ];

    /// On the way in or on the way out: a rule that asks neither would send
    /// Link through a room its statue holds him in.
    #[test]
    fn every_way_through_a_locking_room_asks_for_its_fight() {
        needs_names!();
        let book = Book::load().unwrap();
        // The enemies `needs` has to have beaten.
        let beaten = |needs: &Expr| -> BTreeSet<u64> {
            let words = book.required(needs);
            let foes = words.iter().flat_map(|w| {
                let scope = scope_of(w).or_else(|| w.strip_prefix("flag:"));
                let scope = scope.unwrap_or_default();
                match scope.strip_prefix('#') {
                    Some(hex) => {
                        let hash = u32::from_str_radix(hex, 16).unwrap();
                        let setters = book.setters(hash).into_iter();
                        setters.flat_map(|(_, foes)| foes.to_vec()).collect()
                    }
                    None => scope.parse().into_iter().collect::<Vec<u64>>(),
                }
            });
            foes.collect()
        };
        let mut wrong = Vec::new();
        for (leaf, foe) in LOCKING {
            let room = book.rooms.iter().find(|r| r.leaf.ends_with(leaf));
            let room = room.unwrap_or_else(|| panic!("no {leaf}"));
            let free = |l: &&Link| !l.off && !beaten(&l.expr).contains(&foe.hash());
            let beside = book.rooms.iter().filter(|r| r.node == room.node);
            let ways_in = beside.flat_map(|r| r.file.link.iter().map(move |l| (r, l)));
            let ways_in = ways_in.filter(|(r, l)| {
                r.file.room != room.file.room && l.to == room.file.room && free(l)
            });
            let ways_in: Vec<_> = ways_in.map(|(r, _)| r.leaf.as_str()).collect();
            let ways_out = room.file.link.iter().filter(|l| l.to != room.file.room);
            let ways_out: Vec<_> = ways_out.filter(free).map(|l| l.to).collect();
            if !ways_in.is_empty() && !ways_out.is_empty() {
                wrong.push(format!("{leaf}: from {ways_in:?} to {ways_out:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
