//! Full Wallets: Link starts with as many rupees as his wallet holds, and
//! each wallet arrives full. The fill on get is the hook's
//! ([`zootr_hook::FULL_WALLETS`]), which `hook_flags` turns on.

use crate::shops::CAPS;
use crate::starting::Start;

/// The start words for the wallets past the Kokiri Wallet, highest first,
/// with what each holds.
const STARTS: [(&str, i32); 2] = [("giants-wallet", CAPS[2]), ("adults-wallet", CAPS[1])];

/// Fill `start`'s rupees to the wallet it holds: the Kokiri Wallet's 200
/// unless it's `shuffled` away. Rupees it names already stay if more.
pub fn fill(start: &mut Start, shuffled: bool) {
    let kokiri = (!shuffled).then_some(CAPS[0]);
    let held = STARTS.iter().find(|(w, _)| start.holds(w)).map(|&(_, n)| n);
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
            .find_map(|d| d.strip_prefix(&format!("#{:08x}=", crate::save_editor::RUPEES)))
            .map(|n| n.parse().unwrap())
    }

    #[test]
    fn a_start_fills_the_wallet_it_holds() {
        let filled = |words: &[&str], shuffled| {
            let mut start = Start::of(words);
            fill(&mut start, shuffled);
            rupees(&start)
        };
        assert_eq!(filled(&[], false), Some(200));
        assert_eq!(filled(&[], true), None);
        assert_eq!(filled(&["adults-wallet"], true), Some(500));
        assert_eq!(filled(&["giants-wallet"], false), Some(1000));
        let mut rich = Start::of(&[]);
        rich.at_least_rupees(900);
        fill(&mut rich, false);
        assert_eq!(rupees(&rich), Some(900));
    }
}
