//! The Shops panel: shops, scrubs, merchants and Great Fairies, and their
//! prices.

use zootr_game::worded::Worded;

use crate::prices::{MOST, Mode, Part, Seller};
use crate::settings::{self, Beans, Pick, Place, Requires, Scrubs, Setting, SettingDef};

mod great_fairies;
mod merchants;
mod scrubs;
mod store;

pub(crate) use great_fairies::GREAT_FAIRIES_PLACE;
pub(crate) use merchants::MERCHANTS_PLACE;
pub(crate) use scrubs::SCRUBS_PLACE;
pub(crate) use store::SHOPS_PLACE;

/// What each seller's checks are and ask.
pub(crate) const SHOPS_GROUP: &str = "Shops";

/// The panel's sections, in the order the app shows them.
pub(crate) const SECTIONS: [Place; 4] = [
    SHOPS_PLACE,
    SCRUBS_PLACE,
    MERCHANTS_PLACE,
    GREAT_FAIRIES_PLACE,
];

pub(super) fn shop_defs() -> Vec<SettingDef> {
    let mut all = store::defs();
    all.extend(scrubs::defs());
    all.extend(merchants::defs());
    all.extend(great_fairies::defs());
    all
}

/// What each seller's checks ask while it sells them, and the mode each
/// starts at: shops their roll from before the blocks, scrubs 40 each,
/// merchants and Great Fairies their own. A Great Fairy asks hers whether
/// her gift is a check or not, so her block needs no setting on.
pub(super) fn price_block(seller: Seller) -> Vec<SettingDef> {
    let (label, description, default, sells): (_, _, _, &[Requires]) = match seller {
        Seller::Shop => (
            "Shop Prices",
            "What each shop slot's check asks, with Shopsanity on. Vanilla asks what the slot sold for",
            Mode::Balanced,
            &[Requires::on(Setting::Shopsanity)],
        ),
        Seller::Scrub => (
            "Scrub Prices",
            "What each Business Scrub's check asks, with Business Scrubs on. Vanilla asks what the scrub sold first",
            Mode::Fixed,
            &[Requires::not(Scrubs::Off)],
        ),
        Seller::Merchant => (
            "Merchant Prices",
            "What each merchant's check asks. Vanilla asks his own price. Later sales keep his own price",
            Mode::Vanilla,
            &[
                Requires::on(Setting::Merchants),
                Requires::not(Beans::Vanilla),
            ],
        ),
        Seller::Fairy => (
            "Great Fairy Prices",
            "What each Great Fairy's offering asks, whether her gift is a check or her own. Vanilla asks her own: 25 to 500 rupees",
            Mode::Vanilla,
            &[],
        ),
    };
    let place = match seller {
        Seller::Shop => SHOPS_PLACE,
        Seller::Scrub => SCRUBS_PLACE,
        Seller::Merchant => MERCHANTS_PLACE,
        Seller::Fairy => GREAT_FAIRIES_PLACE,
    };
    let id = |part| seller.id(part);
    let at = |mode: Mode| Requires::is(Pick(id(Part::Mode), mode.word()));
    let price = |part, label, description, default| {
        settings::number(id(part), place, label, description, (0, MOST, 5), default)
    };
    let mode = settings::choice(id(Part::Mode), place, label, description, Mode::label);
    let mut block = vec![
        settings::any_of(sells, settings::starting_at(mode, default)),
        settings::any_of(
            &[at(Mode::Fixed)],
            price(Part::Fixed, "Fixed Price", "What every check asks", 40),
        ),
        settings::any_of(
            &[at(Mode::Range)],
            price(Part::Low, "Lowest Price", "The cheapest a check can ask", 0),
        ),
        settings::any_of(
            &[at(Mode::Range)],
            price(
                Part::High,
                "Highest Price",
                "The dearest a check can ask. Either end can be the higher",
                100,
            ),
        ),
    ];
    for (part, (label, description)) in Part::WEIGHTS.into_iter().zip(WEIGHTS) {
        let weight = settings::number(id(part), place, label, description, (0, 100, 1), 25);
        block.push(settings::any_of(&[at(Mode::ByWallet)], weight));
    }
    let rolled: Vec<Requires> = (Mode::ALL.iter())
        .filter(|m| m.rolls())
        .map(|&m| at(m))
        .collect();
    block.push(settings::any_of(
        &rolled,
        settings::toggle(
            id(Part::Affordable),
            place,
            "Affordable",
            "A rolled price drops to the cheapest its wallet holds beyond the last: free stays free, then 5, 205 or 505 rupees. Leaves Vanilla and Fixed alone",
        ),
    ));
    block
}

/// Set By Wallet's weights, each tier's label and what it weighs.
const WEIGHTS: [(&str, &str); 4] = [
    ("Free Weight", "How often Set By Wallet makes a check free"),
    (
        "Kokiri Wallet Weight",
        "How often it picks a price the Kokiri Wallet holds: 5 to 200",
    ),
    (
        "Adult's Wallet Weight",
        "How often it picks a price only the Adult's Wallet holds: 205 to 500",
    ),
    (
        "Giant's Wallet Weight",
        "How often it picks a price only the Giant's Wallet holds: 505 to 1000. With every weight at 0, any price from 0 to 1000",
    ),
];
