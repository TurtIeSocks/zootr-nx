//! The sales that are gifts: the call that sells the vanilla item sells the
//! dealt one at the same price, and each sells once.

use super::*;

/// Medigoron, who sells the Giant's Knife once.
pub(super) const MEDIGORON: &Name = actor::NPC_GORON_MEDIGORON_ADULT;

/// The call that starts his sale.
pub(super) const MEDIGORON_SALE: Call = call(
    flow::SIMPLE_SHOP,
    flow::SIMPLE_SHOP_ROOT_NPC_GORON_MEDIGORON_ADULT,
);

/// The bean seller, whose first sale is a check.
pub(super) const BEAN_SELLER: &Name = actor::NPC_HYLIA_047_CHILD;

/// The Bool his sale sets, for the tracker: the game's own, set by the
/// shop, is unsaved and clears on the next map load (#1432).
pub(super) const BEAN_SELLER_SOLD: &str = "Randomizer_BeanSeller";

/// The carpet merchant in the Haunted Wasteland, whose first sale is a
/// check.
pub(super) const CARPET_MERCHANT: &Name = actor::NPC_HYLIA_044_ADULT;

/// The plain sale only he calls.
pub(super) const CARPET_SALE: Call = call(flow::SIMPLE_SHOP, flow::SIMPLE_SHOP_ROOT);

/// What he sells: ten Bombchus, shown by the shop's stand-in.
pub(super) const CARPET_BOMBCHUS: &Name = actor::SHOP_BOMBCHU_BUNDLE_01;

/// The Bool every plain sale sets. Only he calls it, so it is his own, but
/// it's unsaved: it clears on the next map load.
const CARPET_BOUGHT: &Name = flag::NPC_HYLIA_044_BUY;

/// The Bool the seed sets beside [`CARPET_BOUGHT`], which the save keeps:
/// his check sells once, and the tracker keeps it ticked (#1432).
pub(super) const CARPET_SOLD: &str = "Randomizer_CarpetMerchant";

/// The flow every simple sale goes through.
pub(super) const SIMPLE_SHOP: &Name = flow::SIMPLE_SHOP;

/// The Bool Medigoron's sale sets, so that a sale of anything else still
/// happens once.
pub(super) const MEDIGORON_SOLD: &str = "Randomizer_Medigoron";

/// Make the call to `call` at `price` that sells `sold` sell `item`, named
/// by its `ActorName` and shown by its `DisplayItemActor` if it has one.
pub(super) fn sell(
    flow: &mut Flowchart,
    call: &[Call],
    sold: &str,
    price: i32,
    item: &str,
) -> Result<()> {
    let mut sells = 0;
    for i in calls_to(flow, call) {
        let params = params_mut(&mut flow.events[i as usize].kind);
        let asks = param_int(params, PRICE) == Some(price);
        if !asks || param(params, NAME) != Some(sold) {
            continue;
        }
        flows::set(params, NAME, string(item))?;
        show(flow, i, item)?;
        sells += 1;
    }
    ensure!(
        sells > 0,
        "{} never sells {sold} at {price} by {}",
        flow.name,
        said(call)
    );
    Ok(())
}

/// What a sale's call asks, and what it takes from the wallet.
const PRICE: &Name = field::PRICE;
const MINUS: &Name = field::MINUS_RUPEE_VALUE;
const SET_INT: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_SET_GAME_DATA_INT,
);

/// Make the sale of `item` at `price` ask and take `to` rupees (Merchant
/// Price): the calls selling `item` at `price`, the local calls passing
/// `price` on to the talk naming it (the bean seller's), and the price Int
/// a talk names. Once the Bool `kept` is set the Int names `price` again,
/// for the merchant's own goods sold after the check.
pub(super) fn reprice(
    flow: &mut Flowchart,
    item: &str,
    price: i32,
    to: i32,
    kept: Option<&str>,
) -> Result<()> {
    if to == price {
        return Ok(());
    }
    let mut asks = 0;
    for event in &mut flow.events {
        let EventKind::SubFlow { params, .. } = &mut event.kind else {
            continue;
        };
        let at = param_int(params, PRICE) == Some(price);
        if !at || param(params, NAME).is_some_and(|n| n != item) {
            continue;
        }
        flows::set(params, PRICE, Value::Int(vec![to]))?;
        if param_int(params, MINUS).is_some() {
            flows::set(params, MINUS, Value::Int(vec![-to]))?;
        }
        asks += 1;
    }
    ensure!(asks > 0, "{} never asks {price} for {item}", flow.name);
    let shown: Vec<u16> = (flows::events(flow, SET_INT).into_iter())
        .filter(|(_, p)| param(p, GAME_DATA) == Some(flag::SIMPLE_SHOP_PRICE))
        .filter(|(_, p)| param_int(p, field::VALUE) == Some(price))
        .map(|(i, _)| i)
        .collect();
    for at in shown {
        let mut new = flow.events[at as usize].kind.clone();
        flows::set(params_mut(&mut new), field::VALUE, Value::Int(vec![to]))?;
        let Some(kept) = kept else {
            flow.events[at as usize].kind = new;
            continue;
        };
        let links = flow.links_to(at);
        let new = flow.push(new);
        let ask = ask_bool(flow, kept, at, new)?;
        links
            .into_iter()
            .try_for_each(|l| flow.link(l, Some(ask)))?;
    }
    Ok(())
}

/// An Int param's one value.
fn param_int(params: &Params, key: &str) -> Option<i32> {
    params.iter().find_map(|(k, v)| match v {
        Value::Int(v) if k == key => v.first().copied(),
        _ => None,
    })
}

/// The param a sale shows its item by.
pub(super) const DISPLAY: &Name = flow::DISPLAY_ITEM_ACTOR;

/// Show `item` in the sale at `at`, if the sale shows its item.
pub(super) fn show(flow: &mut Flowchart, at: u16, item: &str) -> Result<()> {
    let params = params_mut(&mut flow.events[at as usize].kind);
    match params.iter().any(|(k, _)| k == DISPLAY) {
        true => flows::rename_actor(flow, at, DISPLAY, item, str::to_owned),
        false => Ok(()),
    }
}

/// Medigoron asks whether he has sold, by his own Bool, not whether Link
/// holds the knife.
pub(super) fn ask_medigorons_bool(flow: &mut Flowchart) -> Result<()> {
    ask_own_bool(flow, actor::WEAPON_SWORD_GIANT, MEDIGORON_SOLD)
}

/// The sale Medigoron's call leads to hands over `ActorName` plainly and sets
/// his Bool right after.
pub(super) fn set_medigorons_bool(flow: &mut Flowchart) -> Result<()> {
    let knife = [get(flow::GET_IN_EVENT_ITEM_SWORD_MEDIGORON)];
    set_own_bool(flow, &knife, MEDIGORON_SOLD)?;
    buys_into_a_full_pouch(flow)
}

/// Medigoron's sale asks whether the item fits the pouch, and his entry has
/// no message for a full one. A dealt rupee at his price always fills the
/// Adult's Wallet, so the talk ended with nothing said. Every answer buys.
fn buys_into_a_full_pouch(flow: &mut Flowchart) -> Result<()> {
    let fits = pouch_question(flow, MEDIGORON_SALE)?;
    let buy = answer(flow, fits, 0)?;
    cases_mut(flow, fits).iter_mut().for_each(|c| c.1 = buy);
    Ok(())
}

/// The Poe collector's sale that reaches 1000 points asks whether Link's
/// wallet takes the Gold Rupee's 200, and on a full one skips his reward
/// yet completes the quest: a dealt item there was lost for good, and a
/// full wallet is where the sweep sells from. Every answer rewards.
pub(super) fn rewards_into_a_full_wallet(flow: &mut Flowchart) -> Result<()> {
    let rewards = calls_to(flow, &[get(flow::GET_IN_EVENT_POESHOP)]);
    let before: Vec<u16> = (rewards.into_iter())
        .flat_map(|r| flow.links_to(r))
        .filter_map(|l| match l {
            Link::Next(i) => Some(i),
            _ => None,
        })
        .collect();
    let rewarded = |flow: &Flowchart, ask: u16| {
        (cases(flow, ask).iter())
            .map(|c| c.1)
            .find(|to| before.contains(to))
    };
    let asks: Vec<(u16, u16)> = (running(flow, WALLET_TAKES).into_iter())
        .filter_map(|ask| rewarded(&*flow, ask).map(|to| (ask, to)))
        .collect();
    let [(ask, reward)] = asks[..] else {
        bail!(
            "{} asks the wallet before a reward {} times",
            flow.name,
            asks.len()
        );
    };
    cases_mut(flow, ask).iter_mut().for_each(|c| c.1 = reward);
    Ok(())
}

/// The query whether Link's wallet takes a sum without losing any.
const WALLET_TAKES: (&Name, &Name) = (
    field::POUCH_SYSTEM_ACTOR,
    flow::EVENT_QUERY_CHECK_LOSE_MONEY_IF_SELL_SOME,
);

/// The one question whether the item fits the pouch that the sale `call`
/// starts asks. Answer 0 buys, 2 is a full pouch.
fn pouch_question(flow: &Flowchart, Call(_, entry): Call) -> Result<u16> {
    let reach = flows::reachable(flow, entry)?;
    let fits = running(flow, FITS_POUCH);
    let fits: Vec<u16> = fits.into_iter().filter(|i| reach.contains(i)).collect();
    match fits[..] {
        [fits] => Ok(fits),
        _ => bail!("{entry} asks whether the item fits {} times", fits.len()),
    }
}

/// Where the switch at `at` goes on `case`.
pub(super) fn answer(flow: &Flowchart, at: u16, case: u32) -> Result<u16> {
    goes_on(cases(flow, at), case)
        .with_context(|| format!("{} event {at} has no case {case}", flow.name))
}

/// The cases of the switch at `at`.
fn cases(flow: &Flowchart, at: u16) -> &[(u32, u16)] {
    let EventKind::Switch { cases, .. } = &flow.events[at as usize].kind else {
        unreachable!("the question was found as a switch");
    };
    cases
}

/// The cases of the switch at `at`, to edit.
pub(super) fn cases_mut(flow: &mut Flowchart, at: u16) -> &mut [(u32, u16)] {
    let EventKind::Switch { cases, .. } = &mut flow.events[at as usize].kind else {
        unreachable!("the question was found as a switch");
    };
    cases
}

/// The bean seller's one hand-over gives what the sale it's in names, which
/// is a bean in every call but the first sale's, and sets his Bool. That
/// sale, his check, sells all he has: his count of beans sold goes straight
/// to sold out.
pub(super) fn hand_over_the_sold(flow: &mut Flowchart) -> Result<()> {
    sell_out_at_once(flow)?;
    let beans: Vec<u16> = calls_to(flow, &[HAND_OVER])
        .into_iter()
        .filter(|&i| {
            let params = params_mut(&mut flow.events[i as usize].kind);
            param(params, GIVEN) == Some(item::MAGIC_BEAN)
        })
        .collect();
    ensure!(
        beans.len() == 1,
        "{} hands over beans {} times, not once",
        flow.name,
        beans.len()
    );
    let params = params_mut(&mut flow.events[beans[0] as usize].kind);
    flows::set(params, GIVEN, Value::Argument(NAME.to_string()))?;
    flows::set_true_after(flow, beans[0], BEAN_SELLER_SOLD)
}

/// The param a hand-over names its item by.
const GIVEN: &Name = flow::REVEIVE_ITEM;

/// The bean seller's one count of a sale adds all his stock, not one bean.
fn sell_out_at_once(flow: &mut Flowchart) -> Result<()> {
    let adds = flows::events(flow, ADD_INT);
    let counts: Vec<u16> = (adds.into_iter())
        .filter(|(_, p)| param(p, flows::GAME_DATA) == Some(flag::GET_MAGIC_BEANS))
        .map(|(i, _)| i)
        .collect();
    let [count] = counts[..] else {
        bail!(
            "{} counts bean sales {} times, not once",
            flow.name,
            counts.len()
        );
    };
    let params = params_mut(&mut flow.events[count as usize].kind);
    flows::set(params, field::VALUE, Value::Int(vec![crate::beans::PACK]))
}

/// The action adding its `Value` to a GameData Int.
const ADD_INT: (&Name, &Name) = (
    field::GAME_DATA_ACTOR,
    flow::EVENT_TRIGGER_ADD_OR_SUB_GAME_DATA_INT,
);

/// A query on `flow`'s Bool `name`: to `set` when it holds, else to `unset`.
fn ask_bool(flow: &mut Flowchart, name: &str, set: u16, unset: u16) -> Result<u16> {
    let ask = bool_switch(flow, name, vec![(0, set), (1, unset)])?;
    Ok(flow.push(ask))
}

/// The carpet merchant's one sale, now of the dealt item, runs only until
/// he has sold. A copy of it sells his Bombchus after that.
pub(super) fn sell_bombchus_after(flow: &mut Flowchart) -> Result<()> {
    let [sale] = calls_to(flow, &[CARPET_SALE])[..] else {
        bail!("{} has no one sale", flow.name);
    };
    let mut bombchus = flow.events[sale as usize].kind.clone();
    flows::set(params_mut(&mut bombchus), NAME, string(CARPET_BOMBCHUS))?;
    let links = flow.links_to(sale);
    ensure!(!links.is_empty(), "nothing runs {}'s sale", flow.name);
    let bombchus = flow.push(bombchus);
    let ask = ask_bool(flow, CARPET_SOLD, bombchus, sale)?;
    links.into_iter().try_for_each(|l| flow.link(l, Some(ask)))
}

/// The plain sale sets the carpet merchant's Bool beside the game's, and
/// buys while he hasn't sold.
pub(super) fn set_carpet_bool(flow: &mut Flowchart) -> Result<()> {
    let bought: Vec<u16> = (flows::events(flow, SET_BOOL).into_iter())
        .filter(|(_, p)| param(p, GAME_DATA) == Some(CARPET_BOUGHT))
        .map(|(i, _)| i)
        .collect();
    let [bought] = bought[..] else {
        bail!("{} sets {CARPET_BOUGHT} {} times", flow.name, bought.len());
    };
    flows::set_true_after(flow, bought, CARPET_SOLD)?;
    buys_while_unsold(flow)
}

/// The plain sale's full-pouch answer buys while the carpet merchant hasn't
/// sold, so a dealt item that fills its pouch still sells once.
fn buys_while_unsold(flow: &mut Flowchart) -> Result<()> {
    let fits = pouch_question(flow, CARPET_SALE)?;
    let (buy, full) = (answer(flow, fits, 0)?, answer(flow, fits, 2)?);
    let ask = ask_bool(flow, CARPET_SOLD, full, buy)?;
    (cases_mut(flow, fits).iter_mut())
        .filter(|c| c.0 == 2)
        .for_each(|c| c.1 = ask);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{actor, field, flag, flow, item};
    use crate::settings::{At, Beans, Setting, Words};

    fn sale(flow: &str) -> (&'static Gift, &'static [Call], &'static str, i32) {
        let gift = GIFTS.iter().find(|g| g.flow == flow).unwrap();
        let How::Sale {
            call, sold, price, ..
        } = gift.how
        else {
            panic!("{flow} isn't a sale");
        };
        (gift, call, sold, price)
    }

    #[test]
    fn the_poe_collectors_last_reward_is_given_into_a_full_wallet() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let shop = actor::NPC_HYLIA_048_BOTTLE_SHOP;
        let (before, after) = edited(&romfs, shop, rewards_into_a_full_wallet);
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        let (was, now) = lines[0];
        let ask = &**flow::EVENT_QUERY_CHECK_LOSE_MONEY_IF_SELL_SOME;
        assert!(was.contains(ask), "{was}");
        let to = |line: &str| -> Vec<String> {
            let cases = line.rsplit_once("? ").unwrap().1;
            cases
                .split(' ')
                .map(|c| c.split_once(':').unwrap().1.into())
                .collect()
        };
        let (was, now) = (to(was), to(now));
        assert!(was.iter().any(|t| *t != was[0]), "{was:?}");
        assert!(now.iter().all(|t| *t == now[0]) && was.contains(&now[0]));
        // Both of his gifts run it when dealt.
        let (_, twice) = edited(&romfs, shop, |f| {
            rewards_into_a_full_wallet(f)?;
            rewards_into_a_full_wallet(f)
        });
        assert_eq!(twice, after);
    }

    #[test]
    fn each_poe_collector_gift_renames_only_the_call_naming_its_item() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let gifts: Vec<_> = GIFTS
            .iter()
            .filter(|g| g.flow == actor::NPC_HYLIA_048_BOTTLE_SHOP)
            .collect();
        assert_eq!(gifts.len(), 2);
        assert_ne!(gifts[0].hash(), gifts[1].hash());
        for gift in gifts {
            let How::Calls { call, found } = gift.how else {
                panic!("{} is a call gift", gift.giver);
            };
            assert!(found.is_none());
            let (before, after) = edited(&romfs, gift.flow, |f| {
                rename_calls(f, call, gift.item, "Item_A")
            });
            let lines = changed(&before, &after);
            assert_eq!(lines.len(), 1, "{} {lines:#?}", gift.giver);
            let (was, now) = lines[0];
            assert!(was.contains(&format!("=\"{}\"", gift.item)), "{was}");
            assert!(now.contains("=\"Item_A\"") && !now.contains(&**gift.item));
            assert!(now.contains(&format!("::{PLAIN}(")), "{now}");
        }
    }

    #[test]
    fn the_sales_are_dealt_by_merchants_and_beans_alone() {
        let sales: Vec<_> = GIFTS.iter().filter(|g| g.is_sale()).collect();
        let by = |s| sales.iter().filter(|g| g.setting == Some(s)).count();
        assert_eq!(
            (by(At::On(Setting::Merchants)), by(Beans::Shuffled.at())),
            (3, 1)
        );
        assert_eq!(sales.len(), 4);
        let on = |s: &[At]| Words::of(s.iter().copied());
        assert!(
            sales
                .iter()
                .all(|g| g.dealt(&on(&[At::On(Setting::Merchants), Beans::Shuffled.at()])))
        );
        assert!(
            sales
                .iter()
                .all(|g| !g.dealt(&on(&[At::On(Setting::NpcGifts)])))
        );
        // Bonooru's grant is dealt on every seed and marks itself with a Bool
        // the game never names, so it rides along with the sales' own flags.
        let bonooru = (GIFTS.iter())
            .find(|g| g.giver == "Bonooru")
            .and_then(|g| g.found())
            .unwrap();
        assert_eq!(
            flags(&on(&[At::On(Setting::Merchants)])),
            [
                MEDIGORON_SOLD.to_string(),
                CARPET_SOLD.to_string(),
                super::super::granny::SOLD.to_string(),
                bonooru
            ]
        );
        assert!(!flags(&on(&[At::On(Setting::NpcGifts)])).contains(&MEDIGORON_SOLD.to_string()));
    }

    /// Each line of `flow` asking `price` in a param named `key`.
    fn asking<'a>(flow: &'a str, key: &str, price: i32) -> Vec<&'a str> {
        let at = [format!("{key}={price} "), format!("{key}={price})")];
        (flow.lines())
            .filter(|l| at.iter().any(|a| l.contains(a.as_str())))
            .collect()
    }

    /// At Merchant Price 20, each sale's check asks and takes 20, and names
    /// 20 in its talk, while what he sells after keeps his own price.
    #[test]
    fn a_merchant_check_asks_and_takes_merchant_price() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let sales = GIFTS.iter().filter(|g| matches!(g.how, How::Sale { .. }));
        for gift in sales {
            let (_, call, sold, price) = sale(gift.flow);
            let How::Sale { gate, .. } = gift.how else {
                unreachable!()
            };
            let kept = gift.found();
            let (_, after) = edited(&romfs, gift.flow, |f| {
                sell(f, call, sold, price, item::HOOKSHOT)?;
                gate.map_or(Ok(()), |g| g(f))?;
                reprice(f, item::HOOKSHOT, price, 20, kept.as_deref())
            });
            let hook = format!("\"{}\"", item::HOOKSHOT);
            let sells: Vec<&str> = after.lines().filter(|l| l.contains(&hook)).collect();
            assert!(!sells.is_empty(), "{}", gift.giver);
            for line in sells {
                assert!(!asking(line, "Price", 20).is_empty(), "{line}");
                if line.contains(&**MINUS) {
                    assert!(!asking(line, MINUS, -20).is_empty(), "{line}");
                }
            }
            let shown = |p| {
                let shown = asking(&after, field::VALUE, p);
                shown.iter().any(|l| l.contains(&**flag::SIMPLE_SHOP_PRICE))
            };
            match gift.giver {
                // His talk names the price his local call passes on, and
                // only his first sale asked 10.
                "Bean seller" => assert_eq!(asking(&after, "Price", price), [""; 0]),
                // The Int his talk names: the check's price until his Bool
                // is set, then his own.
                _ => assert!(shown(20) && shown(price), "{}", gift.giver),
            }
        }
        let (_, call, sold, price) = sale(CARPET_MERCHANT);
        let (_, after) = edited(&romfs, CARPET_MERCHANT, |f| {
            sell(f, call, sold, price, item::HOOKSHOT)?;
            sell_bombchus_after(f)?;
            reprice(f, item::HOOKSHOT, price, 20, Some(CARPET_SOLD))
        });
        let bombchus = asking(&after, "Price", 90);
        assert!(
            bombchus.iter().any(|l| l.contains(&**CARPET_BOMBCHUS)),
            "{after}"
        );
    }

    #[test]
    fn medigoron_sells_the_dealt_item_once_by_his_own_bool() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (gift, call, sold, price) = sale(MEDIGORON);
        let How::Sale { gate, shop, .. } = gift.how else {
            unreachable!()
        };
        let (before, after) = edited(&romfs, MEDIGORON, |f| {
            sell(f, call, sold, price, "Item_A")?;
            gate.unwrap()(f)
        });
        // The sale's call, and the gate in front of the talk.
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 2, "{lines:#?}");
        let (was, now) = lines[0];
        assert!(was.starts_with("#2 ") && now.starts_with("#2 "), "{now}");
        assert!(was.contains("IsExistInPouch") && was.ends_with("? 0:#35 1:#3"));
        assert!(
            now.contains(&format!("{}(", flow::EVENT_QUERY_IS_GAME_DATA_BOOL))
                && now.contains(MEDIGORON_SOLD)
        );
        assert!(now.ends_with("? 0:#35 1:#3"), "{now}");
        let (_, now) = lines[1];
        assert!(
            now.starts_with("#6 ") && now.contains(&format!("{}=\"Item_A\"", flag::ACTOR_NAME))
        );
        assert!(
            now.contains(&format!("{}=<Item_A >", flow::DISPLAY_ITEM_ACTOR)) && !now.contains(sold)
        );
        // The shop buys whether or not the item fits the pouch, hands it
        // over plainly, then sets the Bool.
        let (before, after) = edited(&romfs, SIMPLE_SHOP, shop);
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 3, "{lines:#?}");
        // Its full-pouch cancel is out of reach.
        let (was, now) = lines[0];
        assert!(was.contains(" #13") && !now.contains(" #13"), "{now}");
        let (was, now) = lines[1];
        assert!(
            was.contains(&format!("{}(", flow::EVENT_QUERY_CAN_ADD_TO_PORCH))
                && was.ends_with("? 0:#18 1:#16 2:#13")
        );
        assert!(now.ends_with("? 0:#18 1:#18 2:#18"), "{now}");
        let (was, now) = lines[2];
        assert!(
            was.contains(&format!("::{}(", flow::GET_IN_EVENT_ITEM_SWORD_MEDIGORON))
                && was.starts_with("#112 ")
        );
        assert!(now.contains(&format!("::{PLAIN}(")) && now.starts_with("#112 "));
        let set = after.lines().find(|l| l.contains(MEDIGORON_SOLD)).unwrap();
        let at = set.split(' ').next().unwrap();
        assert!(now.ends_with(&format!("-> {at}")), "{now}");
        assert!(
            set.contains(&format!("{}(", flow::EVENT_TRIGGER_SET_GAME_DATA_BOOL))
                && set.contains("Value=true")
        );
        assert!(set.ends_with(&was[was.rfind("-> ").unwrap()..]), "{set}");
    }

    #[test]
    fn the_carpet_merchant_sells_the_dealt_item_until_he_has_sold() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (gift, call, sold, price) = sale(CARPET_MERCHANT);
        let How::Sale { gate, shop, .. } = gift.how else {
            unreachable!()
        };
        let (before, after) = edited(&romfs, CARPET_MERCHANT, |f| {
            sell(f, call, sold, price, "Item_A")?;
            gate.unwrap()(f)
        });
        let line = |at: &str| {
            after
                .lines()
                .find(|l| l.starts_with(&format!("{at} ")))
                .unwrap()
        };
        let sold_bool = format!("{}=\"{CARPET_SOLD}\"", field::GAME_DATA_NAME);
        let ask = (after.lines().rev())
            .find(|l| l.contains(&sold_bool))
            .unwrap();
        let ask_at = ask.split(' ').next().unwrap();
        assert!(!before.contains(&format!("{ask_at} ")), "{ask}");
        // Both talks that led to the sale now ask first.
        for talk in ["#12", "#13"] {
            assert!(
                line(talk).ends_with(&format!("-> {ask_at}")),
                "{}",
                line(talk)
            );
        }
        // Sold goes to a Bombchu copy, unsold to the dealt sale.
        let (set, unset) = ask
            .rsplit_once("? 0:")
            .unwrap()
            .1
            .split_once(" 1:")
            .unwrap();
        assert_eq!(unset, "#0");
        assert!(
            line("#0").contains(&format!("{}=\"Item_A\"", flag::ACTOR_NAME))
                && line("#0").contains("Price=90 ")
        );
        assert!(
            line(set).contains(&format!("{}=\"{sold}\"", flag::ACTOR_NAME)),
            "{}",
            line(set)
        );
        assert!(
            line(set).contains("Price=90 ")
                && line(set).contains(&format!("::{}(", flow::SIMPLE_SHOP_ROOT))
        );
        // The plain sale sets his Bool beside the game's, and its full
        // pouch buys until he has sold.
        let (before, after) = edited(&romfs, SIMPLE_SHOP, shop);
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 2, "{lines:#?}");
        let (was, now) = lines[1];
        assert!(was.contains(&format!("\"{CARPET_BOUGHT}\"")), "{was}");
        let (was, now) = sets_after(&after, was, now, CARPET_SOLD);
        assert_eq!(was, now);
        let (was, now) = lines[0];
        assert!(
            was.starts_with("#7 ") && was.ends_with("? 0:#25 1:#8 2:#5"),
            "{was}"
        );
        let ask_at = now.rsplit_once(" 2:").unwrap().1;
        let ask = after
            .lines()
            .find(|l| l.starts_with(&format!("{ask_at} ")))
            .unwrap();
        assert!(
            ask.contains(&sold_bool) && ask.ends_with("? 0:#5 1:#25"),
            "{ask}"
        );
    }

    #[test]
    fn the_bean_seller_gives_the_dealt_item_for_his_first_sale_only() {
        let Some(romfs) = crate::game::dev_dump() else {
            return;
        };
        let (gift, call, sold, price) = sale(BEAN_SELLER);
        let How::Sale { gate, shop, .. } = gift.how else {
            unreachable!()
        };
        assert!(gate.is_none());
        let (before, after) = edited(&romfs, BEAN_SELLER, |f| {
            sell(f, call, sold, price, "Item_A")
        });
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        let (was, now) = lines[0];
        assert!(was.starts_with("#0 ") && now.starts_with("#0 "));
        assert!(
            now.contains("Price=10 ") && now.contains(&format!("{}=\"Item_A\"", flag::ACTOR_NAME))
        );
        // The seven others, at 20 and up, still sell beans.
        let beans = |t: &str| {
            t.matches(&format!("{}=\"{}\"", flag::ACTOR_NAME, item::MAGIC_BEAN))
                .count()
        };
        assert_eq!(beans(&before), beans(&after) + 1);
        assert!(beans(&after) >= 5);
        // That sale counts all ten sold, and the one hand-over gives what
        // its sale names, then sets his Bool.
        let (before, after) = edited(&romfs, SIMPLE_SHOP, shop);
        let lines = changed(&before, &after);
        assert_eq!(lines.len(), 2, "{lines:#?}");
        let (was, now) = lines[0];
        assert!(was.contains(&**flag::GET_MAGIC_BEANS), "{was}");
        let ten = format!("Value={} ", crate::beans::PACK);
        assert_eq!(was.replace("Value=1 ", &ten), now);
        let (was, now) = lines[1];
        assert!(
            was.contains(&format!("{}=\"{}\"", flow::REVEIVE_ITEM, item::MAGIC_BEAN)),
            "{was}"
        );
        let (was, now) = sets_after(&after, was, now, BEAN_SELLER_SOLD);
        assert_eq!(
            was.replace(
                &format!("\"{}\"", item::MAGIC_BEAN),
                &format!("${}", flag::ACTOR_NAME)
            ),
            now
        );
    }

    /// The line `was` became `now` by going on to a set of Bool `name`,
    /// which goes on where `was` did: both without their next.
    fn sets_after<'a>(after: &str, was: &'a str, now: &'a str, name: &str) -> (&'a str, &'a str) {
        let (was, next) = was.rsplit_once(" -> ").unwrap();
        let (now, mark) = now.rsplit_once(" -> ").unwrap();
        let mark = (after.lines())
            .find(|l| l.starts_with(&format!("{mark} ")))
            .unwrap();
        assert!(mark.contains(&format!("\"{name}\"")), "{mark}");
        assert!(mark.ends_with(&format!("-> {next}")), "{mark}");
        (was, now)
    }
}
