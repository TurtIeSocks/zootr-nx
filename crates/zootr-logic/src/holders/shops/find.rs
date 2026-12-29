//! Every shelf slot, read from the maps' placements: the goods, the signs and
//! boards beside them, and the keepers who sell them.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use ounce_formats::vec3::{dist, flat};
use ounce_formats::{Byml, Fields};
use ounce_romfs::Romfs;

use super::goods::Bundles;
use super::offsets::Offsets;
use super::{SHOPS, SOURCES, Slot};
use crate::actors::buying_price;
use crate::checks::{
    self, GYAML, ROTATE, TRANSLATE, actors, bancs, hash_of, referred, str_field, vec3,
};
use crate::known::{ActorName, AreaName, ItemName, actor, area, field, item};
use crate::shows::NAME;
use crate::world::{Presence, presence_of};

const GOODS: &str = "Shop_";
/// Every mask on the shop's shelf starts so. A "Sold Out" board stands
/// behind each one, in the game's own map.
pub const MASK_SHELF: &str = "Shop_Mask_";
/// Not goods: the mask shop lends, so it stays as it is, and boards are
/// the signs on the shelves.
pub const NOT_GOODS: [&str; 2] = [MASK_SHELF, "Shop_Board_"];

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

const TOWNS: [(&AreaName, &str); 5] = [
    (area::KOKIRI_FOREST, "Kokiri"),
    (area::MARKET, "Market"),
    (area::KAKARIKO_VILLAGE, "Kakariko"),
    (area::GORON_CITY, "Goron"),
    (area::ZORA_DOMAIN, "Zora"),
];

/// The item `goods` is the vanilla source of, if any.
fn source_of(goods: &ItemName) -> Option<&'static ItemName> {
    SOURCES
        .iter()
        .find(|(g, _)| *g == goods)
        .map(|(_, item)| *item)
}

/// The shop selling `goods` in `area`.
fn shop_name(area: &AreaName, goods: &[&ItemName]) -> Result<&'static str> {
    let (_, town) = TOWNS
        .iter()
        .find(|(a, _)| *a == area)
        .with_context(|| format!("a shop in {area}, which has none"))?;
    let all = |prefix: &str| goods.iter().all(|g| g.starts_with(prefix));
    let name = if all(item::SHOP_BOMBCHU_BUNDLE_01.stem()) {
        "Bombchu Shop".to_owned()
    } else if all("Shop_Bottle_") {
        format!("{town} Potion Shop")
    } else if goods.contains(&item::SHOP_WEAPON_SHIELD_HYLIAN) {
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
    area: AreaName,
    goods: ItemName,
    hash: u64,
    pos: [f32; 3],
    rotate: Option<[f32; 3]>,
    goods_index: i32,
    presence: Option<Presence>,
    sign: Option<u64>,
    sign_behind: Option<f32>,
    boarded: Option<u64>,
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
        let area = AreaName::of(checks::area_of(&file));
        let adult = !checks::is_child(&file);
        let sold_out = sold_out(actors(&doc.root)?);
        let spot = |hash: u64| {
            let mut placed = actors(&doc.root).ok()?.iter();
            vec3(placed.find(|a| hash_of(a) == Some(hash))?, TRANSLATE)
        };
        for actor in actors(&doc.root)? {
            let goods = str_field(actor, GYAML).unwrap_or_default();
            if goods.starts_with(KEEPER) {
                if let Some(pos) = vec3(actor, TRANSLATE) {
                    npcs.push((area, goods.to_owned(), pos));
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
                    hash: hash_of(actor).context("a board without Hash")?,
                    adult,
                    area,
                    pos: vec3(actor, TRANSLATE).context("a board without Translate")?,
                    presence: presence_of(actor),
                });
                continue;
            }
            if !goods.starts_with(GOODS) || NOT_GOODS.iter().any(|n| goods.starts_with(n)) {
                continue;
            }
            let pos = vec3(actor, TRANSLATE).context("a shelf actor without Translate")?;
            let sign = signs_of(actor).find(|s| !sold_out.contains(s));
            found.push(Found {
                adult,
                area,
                goods: ItemName::of(goods),
                hash: hash_of(actor).context("a shelf actor without Hash")?,
                pos,
                rotate: vec3(actor, ROTATE),
                goods_index: goods_index(actor),
                presence: presence_of(actor),
                sign,
                sign_behind: sign.and_then(spot).map(|sign| flat(sign, pos)),
                boarded: None,
            });
        }
    }
    for goods in &mut found {
        goods.boarded = vanilla.iter().find(|b| b.backs(goods)).map(|b| b.hash);
    }
    let mut out = Vec::new();
    for mut group in by_shop(merge(found)) {
        let goods: Vec<_> = group.iter().map(|s| &s.goods).collect();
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
            (ka.1.iter().zip(&kb.1))
                .map(|(a, b)| a.total_cmp(b))
                .fold(ka.0.cmp(&kb.0), Ordering::then)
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
    let mut offsets = Offsets::default();
    for (i, slot) in out.iter_mut().enumerate() {
        slot.index = i;
        slot.brings = *bundles.pool_item(&slot.goods)?.0;
        slot.gate = gate_of(slot, &sellers);
        slot.vanilla = buying_price(romfs, &slot.goods)? + offsets.of(romfs, slot)?;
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
        let boarded = f.boarded.map(|board| (f.hash, board));
        match slots.iter_mut().find(same) {
            Some(slot) => {
                slot.placements.push(f.hash);
                slot.presence.extend(presence);
                slot.signs.extend(signs);
                slot.sign_behind = slot.sign_behind.or(f.sign_behind);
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
                sign_behind: f.sign_behind,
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
    hash: u64,
    adult: bool,
    area: AreaName,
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
    str_field(link, NAME) == Some(name)
}

/// The signs a goods placement names: its count's, its "Sold Out" board.
pub fn signs_of(actor: &Byml) -> impl Iterator<Item = u64> {
    referred(actor)
}
