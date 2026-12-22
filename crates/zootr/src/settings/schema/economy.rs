//! The economy panel: shops, scrubs, merchants and Great Fairies, and their
//! prices.

use super::*;
use crate::prices::{MOST, Mode, Part, Seller};

/// The economy: what shops, scrubs and merchants sell, what it costs, and
/// the wallet that holds it.
pub(super) fn economy_defs() -> Vec<SettingDef> {
    let mut all = vec![
        toggle(
            Setting::Shopsanity,
            place::ECONOMY,
            "Shopsanity",
            "Shelf slots in the eight shops sell checks, each once, at a random price. Prices over 99 rupees need a bigger wallet in logic",
        ),
        requires(
            Setting::Shopsanity,
            choice(
                Setting::ShopSlots,
                place::ECONOMY,
                "Shop Slots",
                "How many slots of each shop sell a check with Shopsanity on. The rest sell what they always did. Random rolls 1 to 8 for each shop from the seed",
                ShopSlots::label,
            ),
        ),
        toggle(
            Setting::GateShopShields,
            place::ECONOMY,
            "Gate Shop Shields & Tunics",
            "A shop's own Deku Shield, Hylian Shield, Goron Tunic and Zora Tunic stay off sale until Link holds that item from somewhere else",
        ),
        base(
            choice(
                Setting::Scrubs,
                place::ECONOMY,
                "Business Scrubs",
                "Which Business Scrubs outside the Dream World sell a check once. One-Time Only: the ones that sell once in the vanilla game, the bag upgrades and the heart pieces. All: every one, and those that sold ammo on repeat sell their one item and leave",
                Scrubs::label,
            ),
            Scrubs::Off,
        ),
        toggle(
            Setting::Merchants,
            place::ECONOMY,
            "Merchants",
            "People who sell one thing sell a check once: Medigoron's Giant's Knife, the carpet merchant's Bombchus and Granny's Blue Potion. Granny's check needs no bottle. Bombchus and Blue Potions stay on sale after that",
        ),
        requires(
            Setting::Merchants,
            toggle(
                Setting::EarlyGranny,
                place::ECONOMY,
                "Early Granny's Shop",
                "Granny's shop opens from the start. Off, it opens as in the game, once Fado takes the Odd Powder",
            ),
        ),
        base(
            choice(
                Setting::Beans,
                place::ECONOMY,
                "Shuffle Beans",
                "On, the bean seller's first sale is a check and a pack of ten Magic Beans is in the pool. He's sold out after it. Off, he sells them one at a time, less any Link starts with",
                Beans::label,
            ),
            Beans::Vanilla,
        ),
        any_of(
            &[
                Requires::not(Setting::Beans, BEANS_VANILLA_PICK),
                Requires::holds(Item::MagicBeans),
            ],
            toggle(
                Setting::PlantBeans,
                place::ECONOMY,
                "Plant Beans",
                "Every soft soil is planted for Link: once he gets the pack with Beans shuffled, else from the start with starting beans. The beans he holds stay his",
            ),
        ),
        toggle(
            Setting::Beggar,
            place::ECONOMY,
            "Shuffle the Beggar",
            "The first bottled bug, fish or Blue Fire Link sells the Beggar, in the Market or Kakariko, also gives a check. Off, he only pays, as in the game",
        ),
        toggle(
            Setting::FishermansHat,
            place::ECONOMY,
            "Shuffle the Fisherman's Hat",
            "Handing the fishing pond owner back the hat Link snagged gives a check. Off, he only thanks Link, as in the game",
        ),
        toggle(
            Setting::ShuffleKokiriWallet,
            place::ECONOMY,
            "Shuffle the Kokiri Wallet",
            "The Kokiri Wallet is an item in the pool, and Link holds no rupees until he finds it. Off, a new game starts with it, as in the game",
        ),
        toggle(
            Setting::FullWallets,
            place::ECONOMY,
            "Full Wallets",
            "A new game starts with as many rupees as its wallet holds, and each wallet Link gets arrives full",
        ),
    ];
    // Each seller's prices after its last row: Shop Slots, Business Scrubs
    // and Plant Beans. The Great Fairies have no row of their own: theirs
    // follow the merchants'.
    for (after, seller) in [
        (Setting::ShopSlots, Seller::Shop),
        (Setting::Scrubs, Seller::Scrub),
        (Setting::PlantBeans, Seller::Merchant),
        (Seller::Merchant.id(Part::Affordable), Seller::Fairy),
    ] {
        let at = all
            .iter()
            .position(|d| d.id == after)
            .expect("a row in Shops & Merchants");
        all.splice(at + 1..at + 1, price_block(seller));
    }
    all
}

/// What each seller's checks ask while it sells them, and the mode each
/// starts at: shops their roll from before the blocks, scrubs 40 each,
/// merchants and Great Fairies their own. A Great Fairy asks hers whether
/// her gift is a check or not, so her block needs no setting on.
fn price_block(seller: Seller) -> Vec<SettingDef> {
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
            &[Requires::not(Setting::Scrubs, SCRUBS_OFF_PICK)],
        ),
        Seller::Merchant => (
            "Merchant Prices",
            "What each merchant's check asks. Vanilla asks his own price. Later sales keep his own price",
            Mode::Vanilla,
            &[
                Requires::on(Setting::Merchants),
                Requires::not(Setting::Beans, BEANS_VANILLA_PICK),
            ],
        ),
        Seller::Fairy => (
            "Great Fairy Prices",
            "What each Great Fairy's offering asks, whether her gift is a check or her own. Vanilla asks her own: 25 to 500 rupees",
            Mode::Vanilla,
            &[],
        ),
    };
    let id = |part| seller.id(part);
    let at = |mode: Mode| Requires::is(id(Part::Mode), mode.pick());
    let price = |part, label, description, default| {
        number(
            id(part),
            place::ECONOMY,
            label,
            description,
            (0, MOST, 5),
            default,
        )
    };
    let mut mode = choice(
        id(Part::Mode),
        place::ECONOMY,
        label,
        description,
        Mode::label,
    );
    if let Kind::Choice { default: d, .. } = &mut mode.kind {
        *d = choice_id(default);
    }
    let mut block = vec![
        any_of(sells, mode),
        any_of(
            &[at(Mode::Fixed)],
            price(Part::Fixed, "Fixed Price", "What every check asks", 40),
        ),
        any_of(
            &[at(Mode::Range)],
            price(Part::Low, "Lowest Price", "The cheapest a check can ask", 0),
        ),
        any_of(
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
        let weight = number(
            id(part),
            place::ECONOMY,
            label,
            description,
            (0, 100, 1),
            25,
        );
        block.push(any_of(&[at(Mode::ByWallet)], weight));
    }
    let rolled: Vec<Requires> = (Mode::value_variants().iter())
        .filter(|m| m.rolls())
        .map(|&m| at(m))
        .collect();
    block.push(any_of(
        &rolled,
        toggle(
            id(Part::Affordable),
            place::ECONOMY,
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
