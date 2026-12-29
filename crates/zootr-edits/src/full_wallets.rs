//! Full Wallets: Link starts with as many rupees as his wallet holds, and
//! each wallet arrives full. The fill on get is the hook's
//! ([`zootr_hook::FULL_WALLETS`]), which `hook_flags` turns on.

use crate::prices::CAPS;
use crate::starting::Start;
use crate::vocab::Item;

/// The wallets, highest first, with what each holds.
const STARTS: [(Item, i32); 3] = [
    (Item::GiantsWallet, CAPS[2]),
    (Item::AdultsWallet, CAPS[1]),
    (Item::KokiriWallet, CAPS[0]),
];

/// Fill `start`'s rupees to the wallet it holds: the Kokiri Wallet's 200
/// unless it's `shuffled` away and not in `start`. Rupees it names already
/// stay if more.
pub fn fill(start: &mut Start, shuffled: bool) {
    let kokiri = (!shuffled).then_some(CAPS[0]);
    let held = STARTS
        .iter()
        .find(|(i, _)| start.holds(*i))
        .map(|&(_, n)| n);
    if let Some(cap) = held.or(kokiri) {
        start.at_least_rupees(cap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rupees a start's defaults set, if any.
    fn rupees(start: &Start) -> Option<i32> {
        (start.defaults().iter())
            .find_map(|d| d.strip_prefix(&format!("{}=", crate::saved::RUPEES)))
            .map(|n| n.parse().unwrap())
    }

    #[test]
    fn a_start_fills_the_wallet_it_holds() {
        let filled = |items: &[Item], shuffled| {
            let mut start = Start::of(items);
            fill(&mut start, shuffled);
            rupees(&start)
        };
        assert_eq!(filled(&[], false), Some(200));
        assert_eq!(filled(&[], true), None);
        assert_eq!(filled(&[Item::KokiriWallet], true), Some(200));
        assert_eq!(filled(&[Item::AdultsWallet], true), Some(500));
        assert_eq!(filled(&[Item::GiantsWallet], false), Some(1000));
        let mut rich = Start::of(&[]);
        rich.at_least_rupees(900);
        fill(&mut rich, false);
        assert_eq!(rupees(&rich), Some(900));
    }
}
