//! Every shelf slot, read from the maps' placements: the goods, the signs and
//! boards beside them, and the keepers who sell them.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::vec3::dist;
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use super::goods::Bundles;
use super::{SHOPS, SOURCES, Slot};
use crate::actors::buying_price;
use crate::checks::{self, GYAML, actors, bancs, dst, hash_of, links, str_field, vec3};
use crate::known::{ActorName, ItemName, MapName, actor, field, item, map};
use crate::world::{Presence, presence_of};

const GOODS: &str = "Shop_";
/// Not goods: the mask shop lends, so it stays as it is, and boards are
/// the signs on the shelves.
pub const NOT_GOODS: [&str; 2] = ["Shop_Mask_", "Shop_Board_"];

/// Shopkeepers' actors start so. Those near a shop's slots with a shop
/// param are its keepers.
const KEEPER: &str = "Npc_";
/// The link from a keeper to each goods placement he sells.
const FOR_SALE: &str = "ForSale";
/// Copies of one shelf spot sit this close.
const SAME_SLOT: f32 = 0.25;
/// A shop's slots sit this close to another of its slots.
const SAME_SHOP: f32 = 5.0;
/// The "Sold Out" board's actor.
pub const BOARD: &ActorName = actor::SHOP_BOARD_SOLD_OUT;
/// A vanilla board this close to goods is theirs.
const BOARD_NEAR: f32 = 0.4;
/// The link from goods to their sign.
const SIGN: &str = "Reference";

const TOWNS: [(&MapName, &str); 5] = [
    (map::KOKIRI_FOREST, "Kokiri"),
    (map::MARKET, "Market"),
    (map::KAKARIKO_VILLAGE, "Kakariko"),
    (map::GORON_CITY, "Goron"),
    (map::ZORA_DOMAIN, "Zora"),
];

/// The item `goods` is the vanilla source of, if any.
fn source_of(goods: &str) -> Option<&'static str> {
    SOURCES
        .iter()
        .find(|(g, _)| *g == goods)
        .map(|(_, item)| item.get())
}

/// The shop selling `goods` in `area`.
fn shop_name(area: &str, goods: &[&str]) -> Result<&'static str> {
    let (_, town) = TOWNS
        .iter()
        .find(|(a, _)| *a == area)
        .with_context(|| format!("a shop in {area}, which has none"))?;
    let all = |prefix: &str| goods.iter().all(|g| g.starts_with(prefix));
    let name = if all(item::SHOP_BOMBCHU_BUNDLE_01.stem()) {
        "Bombchu Shop".to_owned()
    } else if all("Shop_Bottle_") {
        format!("{town} Potion Shop")
    } else if goods.iter().any(|g| *g == item::SHOP_WEAPON_SHIELD_HYLIAN) {
        format!("{town} Bazaar")
    } else {
        format!("{town} Shop")
    };
    SHOPS
        .into_iter()
        .find(|s| *s == name)
        .with_context(|| format!("{name} isn't a shop"))
}

/// A shelf placement in one map file, before copies of its spot merge.
struct Found {
    /// False on child maps, so they sort first.
    adult: bool,
    area: String,
    goods: String,
    hash: u64,
    pos: [f32; 3],
    rotate: Option<[f32; 3]>,
    goods_index: i32,
    presence: Option<Presence>,
    sign: Option<u64>,
    boarded: bool,
}

/// A keeper's placement: the flag he stands on, if any, and the goods
/// placements he sells.
struct Seller {
    presence: Option<Presence>,
    sells: Vec<u64>,
}

/// The flag every seller of `slot` stands on, when they all stand on the
/// same one. A seller with none, or two sellers on different flags, keep
/// the slot open somewhere.
fn gate_of(slot: &Slot, sellers: &[Seller]) -> Option<Presence> {
    let mut of = sellers
        .iter()
        .filter(|s| s.sells.iter().any(|h| slot.placements.contains(h)))
        .map(|s| s.presence.as_ref().filter(|p| !p.negated));
    let first = of.next()??;
    of.all(|p| p == Some(first)).then(|| first.clone())
}

/// Every shelf slot, read from the maps ([`super::slots`]).
pub fn slots(romfs: &Romfs) -> Result<Vec<Slot>> {
    let mut found = Vec::new();
    let mut npcs = Vec::new();
    let mut sellers = Vec::new();
    let mut vanilla = Vec::new();
    for (file, doc) in bancs(romfs)? {
        let doc = doc?;
        let area = checks::area_of(&file);
        let adult = !checks::is_child(&file);
        let sold_out = sold_out(actors(&doc.root)?);
        for actor in actors(&doc.root)? {
            let goods = str_field(actor, GYAML).unwrap_or_default();
            if goods.starts_with(KEEPER) {
                if let Some(pos) = vec3(actor, "Translate") {
                    npcs.push((area.to_owned(), goods.to_owned(), pos));
                }
                let links = checks::links(actor).iter();
                let sells: Vec<u64> = (links.filter(|l| named(l, FOR_SALE)))
                    .filter_map(checks::dst)
                    .collect();
                if !sells.is_empty() {
                    let presence = presence_of(actor);
                    sellers.push(Seller { presence, sells });
                }
                continue;
            }
            if goods == BOARD.get() {
                vanilla.push(VanillaBoard {
                    adult,
                    area: area.to_owned(),
                    pos: vec3(actor, "Translate").context("a board without Translate")?,
                    presence: presence_of(actor),
                });
                continue;
            }
            if !goods.starts_with(GOODS) || NOT_GOODS.iter().any(|n| goods.starts_with(n)) {
                continue;
            }
            found.push(Found {
                adult,
                area: area.to_owned(),
                goods: goods.to_owned(),
                hash: hash_of(actor).context("a shelf actor without Hash")?,
                pos: vec3(actor, "Translate").context("a shelf actor without Translate")?,
                rotate: vec3(actor, "Rotate"),
                goods_index: goods_index(actor),
                presence: presence_of(actor),
                sign: signs_of(actor).find(|s| !sold_out.contains(s)),
                boarded: false,
            });
        }
    }
    for goods in &mut found {
        goods.boarded = vanilla.iter().any(|b| b.backs(goods));
    }
    let mut out = Vec::new();
    for mut group in by_shop(merge(found)) {
        let goods: Vec<&str> = group.iter().map(|s| s.goods.as_str()).collect();
        let shop = shop_name(&group[0].area, &goods)?;
        let mut keepers: Vec<String> = (npcs.iter())
            .filter(|(area, _, pos)| {
                (group.iter()).any(|s| s.area == *area && dist(s.pos, *pos) < SAME_SHOP)
            })
            .map(|(_, name, _)| name.clone())
            .collect();
        keepers.sort();
        keepers.dedup();
        group.sort_by(|a, b| {
            let key = |s: &Slot| (source_of(&s.goods).is_some(), s.pos);
            let (ka, kb) = (key(a), key(b));
            ka.0.cmp(&kb.0).then_with(|| {
                (0..3)
                    .map(|i| ka.1[i].total_cmp(&kb.1[i]))
                    .find(|o| o.is_ne())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        for (i, slot) in group.iter_mut().enumerate() {
            slot.shop = shop;
            slot.number = i + 1;
            slot.keepers.clone_from(&keepers);
        }
        out.extend(group);
    }
    out.sort_by_key(|s| (SHOPS.iter().position(|n| *n == s.shop), s.number));
    let bundles = Bundles::load(romfs)?;
    for (i, slot) in out.iter_mut().enumerate() {
        slot.index = i;
        slot.brings = *bundles.pool_item(&slot.goods)?.0;
        slot.gate = gate_of(slot, &sellers);
        slot.vanilla = buying_price(romfs, &slot.goods)?;
    }
    Ok(out)
}

/// One slot per shelf spot, child maps' placements first. Its shop,
/// number and index are left for `slots` to fill.
fn merge(mut found: Vec<Found>) -> Vec<Slot> {
    found.sort_by_key(|f| f.adult);
    let mut slots: Vec<Slot> = Vec::new();
    for f in found {
        let same = |s: &&mut Slot| {
            s.area == f.area && s.goods == f.goods && dist(s.pos, f.pos) < SAME_SLOT
        };
        let presence: HashMap<u64, Presence> =
            f.presence.map(|p| (f.hash, p)).into_iter().collect();
        let signs: HashMap<u64, u64> = f.sign.map(|s| (f.hash, s)).into_iter().collect();
        let boarded = f.boarded.then_some(f.hash);
        match slots.iter_mut().find(same) {
            Some(slot) => {
                slot.placements.push(f.hash);
                slot.presence.extend(presence);
                slot.signs.extend(signs);
                slot.boarded.extend(boarded);
            }
            None => slots.push(Slot {
                area: f.area,
                shop: "",
                number: 0,
                goods: f.goods,
                brings: ItemName::of(""),
                placements: vec![f.hash],
                presence,
                signs,
                boarded: boarded.into_iter().collect(),
                pos: f.pos,
                rotate: f.rotate,
                index: 0,
                goods_index: f.goods_index,
                keepers: Vec::new(),
                gate: None,
                vanilla: 0,
            }),
        }
    }
    slots
}

/// `slots` by shop: each sits near another of its group.
fn by_shop(slots: Vec<Slot>) -> Vec<Vec<Slot>> {
    let mut groups: Vec<Vec<Slot>> = Vec::new();
    for slot in slots {
        let near = |g: &Vec<Slot>| {
            g.iter()
                .any(|s| s.area == slot.area && dist(s.pos, slot.pos) < SAME_SHOP)
        };
        let (joined, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(near);
        let mut group: Vec<Slot> = joined.into_iter().flatten().collect();
        group.push(slot);
        groups = rest;
        groups.push(group);
    }
    groups
}

/// A shelf placement's entry in its keeper's goods list. The first
/// entry's placements leave it out.
fn goods_index(actor: &Byml) -> i32 {
    let index = || {
        let dynamic = actor.look(checks::DYNAMIC)?;
        let dynamic = dynamic.as_map().ok()?;
        dynamic.get(field::SHOP_ITEM_INDEX.get())?.as_int().ok()
    };
    index().unwrap_or(0)
}

/// A vanilla board, in one map file.
struct VanillaBoard {
    adult: bool,
    area: String,
    pos: [f32; 3],
    presence: Option<Presence>,
}

impl VanillaBoard {
    /// Whether this board stands behind `goods`, at the same times.
    fn backs(&self, goods: &Found) -> bool {
        self.adult == goods.adult
            && self.area == goods.area
            && self.presence == goods.presence
            && dist(self.pos, goods.pos) < BOARD_NEAR
    }
}

/// The vanilla boards in a map's placements, by hash.
pub fn sold_out(actors: &[Byml]) -> HashSet<u64> {
    (actors.iter())
        .filter(|a| str_field(a, GYAML) == Some(BOARD.get()))
        .filter_map(hash_of)
        .collect()
}

/// Whether `link` is named `name`.
fn named(link: &Byml, name: &str) -> bool {
    str_field(link, "Name") == Some(name)
}

/// Whether `link` goes from goods to a sign.
pub fn is_sign(link: &Byml) -> bool {
    named(link, SIGN)
}

/// The signs a goods placement names: its count's, its "Sold Out" board.
pub fn signs_of(actor: &Byml) -> impl Iterator<Item = u64> {
    links(actor).iter().filter(|l| is_sign(l)).filter_map(dst)
}
