//! The Bools the seed adds for the gifts, and what sets one for a gift the
//! game marks with nothing.

use anyhow::{Result, ensure};
use ounce_formats::Value;
use ounce_romfs::Romfs;

use super::*;
use crate::flows::Model;
use crate::settings::Words;

/// The Bools the gifts' edits set, which a new game adds to its save data.
pub fn flags(on: &Words) -> Vec<String> {
    let own = (OWN.iter())
        .filter(|(_, setting, _)| on.has(*setting))
        .map(|(.., flag)| (*flag).into());
    let added = GIFTS.iter().filter(|g| g.dealt(on)).filter_map(Gift::added);
    own.chain(added).chain(pedestal::flag(on)).collect()
}

/// Sets each dealt gift's added Bool right after its grants, sharing one
/// Bool setter.
#[derive(Default)]
pub(super) struct Marks(Option<Model>);

impl Marks {
    /// Sets `gift`'s added Bool after each event of `took`, if a new game
    /// with `on` deals it.
    pub(super) fn mark(
        &mut self,
        romfs: &Romfs,
        rewrites: &mut Rewrites,
        gift: &Gift,
        took: &[u16],
        on: &Words,
    ) -> Result<()> {
        // A reward's own grant sets its Bool (`rewards::once`).
        let Some(flag) = (gift.added()).filter(|_| gift.dealt(on) && !gift.is_reward()) else {
            return Ok(());
        };
        // A gift whose own scene never plays takes no grant in its flow.
        let moved = gift.pocket(on) || later::lost(gift, on, rewrites)?;
        ensure!(
            moved || !took.is_empty(),
            "no grant of {}'s to set {flag} after",
            gift.giver
        );
        let set_bool = match &self.0 {
            Some(s) => s,
            None => self.0.insert(crate::chest_levels::setter(romfs)?),
        };
        flows::edit(romfs, rewrites, gift.flow, |f| {
            (took.iter()).try_for_each(|&at| {
                flows::set_after(f, set_bool, at, &flag, Value::Bool(vec![true]))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::gifts::tests::written;

    #[test]
    fn a_gift_with_no_grant_to_mark_after_is_an_error() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let on = Words::of([Setting::NpcGifts]);
        let gift = (GIFTS.iter())
            .find(|g| g.dealt(&on) && g.added().is_some() && !g.is_reward())
            .unwrap();
        let marked = Marks::default().mark(&romfs, &mut Rewrites::default(), gift, &[], &on);
        assert!(marked.is_err(), "{} is never marked found", gift.giver);
    }

    #[test]
    fn a_pocketed_gift_needs_no_grant_to_mark_after() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let on = Words::of([Setting::MetZelda, Setting::NpcGifts]);
        let egg = crate::holders::gifts::weird_egg();
        assert!(egg.pocket(&on) && egg.added().is_some());
        let marked = Marks::default().mark(&romfs, &mut Rewrites::default(), egg, &[], &on);
        assert!(marked.is_ok(), "{marked:?}");
    }

    #[test]
    fn each_dealt_gift_the_game_marks_with_nothing_sets_its_own_bool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let all = Flows::shared(&romfs).unwrap();
        let on = Words::of([Setting::NpcGifts, Setting::Merchants, Setting::TradeChain]);
        let added: Vec<&Gift> = (GIFTS.iter())
            .filter(|g| g.dealt(&on) && g.added().is_some())
            .collect();
        assert!(added.len() > 10, "{} gifts", added.len());
        // As dealt, then each holding the next one's item, chained by level.
        let next = |i: usize| (added[(i + 1) % added.len()].hash(), added[i].item);
        let rotated = (0..added.len()).map(|i| (next(i).0, Drop::from(next(i).1)));
        for (drops, progressive) in [(HashMap::new(), false), (rotated.collect(), true)] {
            let mut rewrites = Rewrites::default();
            give_all(
                &romfs,
                &all,
                &mut rewrites,
                &drops,
                crate::progressive::Lines {
                    progressive,
                    ..Default::default()
                },
                crate::gifts::Rules::usual(&on),
                crate::prices::Asking::vanilla(),
            )
            .unwrap();
            for gift in &added {
                let flag = gift.added().unwrap();
                let flow = flows::render(&written(&rewrites, gift.flow));
                assert!(flow.contains(&flag), "{} sets no {flag}", gift.giver);
            }
        }
        let mut rewrites = Rewrites::default();
        give_all(
            &romfs,
            &all,
            &mut rewrites,
            &HashMap::new(),
            crate::progressive::Lines::default(),
            crate::gifts::Rules::usual(&Default::default()),
            crate::prices::Asking::vanilla(),
        )
        .unwrap();
        let flag = added[0].added().unwrap();
        let untouched = rewrites.get(&flows::rel(added[0].flow));
        assert!(untouched.is_none_or(|b| {
            !flows::render(&Flowchart::parse(b).unwrap().unwrap()).contains(&flag)
        }));
    }
}
