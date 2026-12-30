//! Buying from a keeper: moving the shop cursor over the shelves and
//! pressing through the price line and the get window.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::judge::Judge;
use super::spot::{ALONE, BEAT, Step, Sweeper};
use super::verdict::Evidence;
use super::watch::Watch;
use crate::live;
use crate::nav::drive::Drive;
use crate::play::Input;
use zootr_game::known::{FlagName, ItemName, flag};
use zootr_game::saved::{RUPEES, SHOP_PRICE};

/// The shop cursor: the shelf spot browsing points at, -1 before it.
pub(super) const CURSOR: &FlagName = flag::SHOP_SELECT_ITEM_INDEX;
/// What the shelf spot under the cursor sells, by actor name.
pub(super) const GOODS: &FlagName = flag::SHOP_SELECT_ITEM_NAME;
/// The stick pushes that move the shop cursor.
pub(super) const MOVES: [&str; 4] = ["LRight", "LDown", "LLeft", "LUp"];
/// A push that moves the cursor one spot, and the wait for it to land.
pub(super) const NUDGE_MS: u64 = 120;
pub(super) const NUDGE: Duration = Duration::from_millis(500);
/// Beats of A on the goods, through the price line and the get window,
/// before the buy has had its chance. The Goron keeper says two more lines
/// than the Kokiri one, a warning and a haggle, and 8 ran out before his
/// get window (Mac, 2026-11-14). The loop ends as the get lands, so spare beats cost nothing.
pub(super) const BUY: usize = 16;

/// How long the keeper's talk gets to reach browsing: on a new file Kokiri's
/// says his first lines and Navi hers, past [`ALONE`] (other machine,
/// 2026-12-29), and A pressed on from there bought the first shelf.
const BROWSES: Duration = ALONE.saturating_mul(4);

impl<I: Input, J: Judge> Sweeper<'_, I, J> {
    /// Buy `watch`'s item off a shop shelf: A through the keeper's talk into
    /// browsing ("I'd like to browse" is its first line), move the cursor
    /// onto the goods, A through the price line and the get window, then B
    /// out, which backs out of browsing, says goodbye and ends the talk.
    /// The judge bought Hob's Token but left Link browsing, where A buys
    /// again, a stall (2026-11-14). Unresolved for the judge to go on when
    /// browsing never starts. What the keeper gave before that isn't the
    /// buy: Kokiri's hands his own gift over first, and the buy backed out
    /// at the price line for it (other machine, 2026-12-29).
    pub(super) fn buy(
        &mut self,
        watch: &Watch,
        keeper: [f32; 3],
        evidence: &mut Evidence,
    ) -> Result<Step> {
        let item = &watch.item;
        let (game, global) = (self.dev.game(), self.dev.global());
        live::set(game, global, live::hash(CURSOR)?, "-1")?;
        let start = Instant::now();
        while self.cursor()? < 0 {
            if start.elapsed() > BROWSES {
                return Ok(Step::Unresolved);
            }
            // Faced to the shelves, Link had no "Talk" and A did nothing
            // for good (Kokiri Shop, other machine, 2026-12-29).
            if !self.dev.state()?.event {
                Drive::new(self.dev, &mut *self.input).face(keeper)?;
            }
            self.input.press("A")?;
            sleep(BEAT);
        }
        if self.shelve(&watch.items, &mut evidence.judge)? {
            // Exactly the price: a buy that leaves more than the wallet
            // holds is refused as a full bag, rupees the most often (Mac,
            // 2026-11-14).
            self.dev.write(RUPEES, self.dev.read(SHOP_PRICE)?)?;
            let before = watch.read(self.dev, self.gd)?;
            for _ in 0..BUY {
                self.input.press("A")?;
                sleep(BEAT);
                if watch.read(self.dev, self.gd)? != before {
                    break;
                }
            }
        } else {
            let note = format!("no shelf the cursor reached shows {item}");
            evidence.notes.push(note);
        }
        Ok(Step::stalled(self.finish("B", None)?))
    }

    /// Move the shop cursor onto goods that shelve as one of `items`, trying each
    /// push from each shelf spot seen and reached until one does, and say
    /// whether it found them. Each spot's goods go to `seen`. The shelves aren't a
    /// grid one push a spot: Kokiri's cursor went 0, 1, 4, 5 pushed right
    /// (Mac, 2026-11-14), so where a push goes is learned, not assumed.
    pub(super) fn shelve(&mut self, items: &[ItemName], seen: &mut Vec<String>) -> Result<bool> {
        let mut pushes = BTreeMap::new();
        let mut spots = BTreeSet::new();
        loop {
            let at = self.cursor()?;
            if spots.insert(at) {
                let goods = self.goods()?;
                seen.push(format!("shelf spot {at}: {goods}"));
                if items.iter().any(|item| shelves_as(item, &goods)) {
                    return Ok(true);
                }
            }
            let untried = (spots.iter())
                .flat_map(|&spot| (0..MOVES.len()).map(move |m| (spot, m)))
                .filter(|push| !pushes.contains_key(push))
                .find_map(|(from, m)| Some((from, m, route(&pushes, at, from)?)));
            let Some((from, m, path)) = untried else {
                return Ok(false);
            };
            for step in path {
                self.nudge(step)?;
            }
            if self.cursor()? != from {
                return Ok(false);
            }
            self.nudge(m)?;
            pushes.insert((from, m), self.cursor()?);
        }
    }

    pub(super) fn nudge(&mut self, m: usize) -> Result<()> {
        self.input.stick(MOVES[m], NUDGE_MS)?;
        sleep(NUDGE);
        Ok(())
    }

    pub(super) fn cursor(&self) -> Result<i64> {
        let value = self.value(CURSOR)?;
        value
            .parse()
            .with_context(|| format!("{CURSOR} reads {value}"))
    }

    pub(super) fn goods(&self) -> Result<String> {
        let value = self.value(GOODS)?;
        Ok(value.trim_matches('"').trim_end_matches("\\0").to_owned())
    }

    pub(super) fn value(&self, name: &str) -> Result<String> {
        let hash = live::hash(name)?;
        live::read(self.dev.game(), self.gd, self.dev.global(), hash)
    }
}

/// Whether a shelf shows `item` as `goods`: a chest's rupee shelves as the
/// rupee itself (`item::T_BOX_RUPEE_RED` as `item::OBJ_RUPEE_RED`), so the name past
/// its kind decides.
pub(super) fn shelves_as(item: &ItemName, goods: &str) -> bool {
    fn bare(name: &str) -> &str {
        name.split_once('_').map_or(name, |(_, rest)| rest)
    }
    bare(item) == bare(goods)
}

/// The pushes that take the shop cursor from `from` to `to`, over the
/// ones seen so far (`pushes` maps a spot and push to where it went).
pub(super) fn route(
    pushes: &BTreeMap<(i64, usize), i64>,
    from: i64,
    to: i64,
) -> Option<Vec<usize>> {
    let mut paths = BTreeMap::from([(from, vec![])]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            return paths.remove(&to);
        }
        for (&(_, m), &next) in pushes.range((at, 0)..(at + 1, 0)) {
            if !paths.contains_key(&next) {
                let mut path = paths[&at].clone();
                path.push(m);
                paths.insert(next, path);
                queue.push_back(next);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use zootr_game::known::item;

    #[test]
    fn a_chest_rupee_shelves_as_the_rupee_and_a_token_as_itself() {
        needs_names!();
        assert!(shelves_as(item::T_BOX_RUPEE_RED, item::OBJ_RUPEE_RED));
        assert!(shelves_as(item::TOKEN_GOLD, item::TOKEN_GOLD));
        assert!(!shelves_as(item::T_BOX_RUPEE_RED, item::OBJ_RUPEE_PURPLE));
    }

    #[test]
    fn the_shop_cursor_is_routed_over_the_pushes_seen() {
        // Kokiri's shelf on the Mac: right from 0 went to 1, from 1 to 4.
        let pushes = BTreeMap::from([((0, 0), 1), ((1, 0), 4), ((4, 2), 1), ((1, 2), 0)]);
        assert_eq!(route(&pushes, 0, 4), Some(vec![0, 0]));
        assert_eq!(route(&pushes, 4, 0), Some(vec![2, 2]));
        assert_eq!(route(&pushes, 4, 4), Some(vec![]));
        assert_eq!(route(&pushes, 0, 6), None);
    }
}
