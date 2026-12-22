//! The "Sold Out" board a check slot's goods leave behind. Goods tell the
//! placements their `Reference` links name whether they're sold out: a
//! [`BOARD`] shows itself then and hides until, and a count sign
//! ([`super::signs`]) does the reverse. The vanilla game stands a board
//! behind the few goods that can run out, and the rest just vanish. So
//! each check slot without one gets a board of its own.
//!
//! That board stands only once the slot's sale set its Bool
//! ([`super::sold`]). Goods speak up again only once Link is done
//! browsing, which left the shelf bare until then, and a board is up until
//! it hears otherwise: one that loaded after its goods spoke stood behind
//! an item still for sale (live, 2026-12-16).

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use ounce_formats::{Byml, BymlMap};

use super::{Found, ROW, Slot};
use crate::checks::{DYNAMIC, GYAML, dist, flat, hash_of, vec3};
use crate::checks::{copy_hash, rehash};
use crate::heights;
use crate::known::{Name, actor, field};
use crate::shape::rotation;

/// The board's actor.
pub(super) const BOARD: &Name = actor::SHOP_BOARD_SOLD_OUT;
/// How far behind its goods a board stands, in metres: what the vanilla
/// game leaves behind its bottles, the least it leaves anywhere.
const BEHIND: f32 = 0.17;
/// A vanilla board this close to goods is theirs.
const NEAR: f32 = 0.4;
/// The "step" a board's hash is made by, past any slot's real steps.
const STEP: usize = 64;

/// A vanilla board, in one map file.
pub(super) struct Vanilla {
    pub adult: bool,
    pub area: String,
    pub pos: [f32; 3],
    pub presence: Option<crate::world::Presence>,
}

impl Vanilla {
    /// Whether this board stands behind `goods`, at the same times.
    pub fn backs(&self, goods: &Found) -> bool {
        self.adult == goods.adult
            && self.area == goods.area
            && self.presence == goods.presence
            && dist(self.pos, goods.pos) < NEAR
    }
}

/// A board to stand behind a goods placement.
#[derive(Clone, Copy)]
pub(super) struct Board {
    /// Its turn about the up axis, facing out of the shelf.
    yaw: f32,
    /// Its height over the goods' placement: their plank.
    rise: f32,
}

/// The board behind each of `slot`'s placements that has no vanilla one,
/// by the goods' hash, in the placements' order. `slots` holds the rest of
/// its shop.
pub(super) fn behind(slot: &Slot, slots: &[Slot]) -> Vec<(u64, Board)> {
    let board = Board {
        yaw: facing(slot, slots),
        rise: heights::plank(slot.hash()).unwrap_or_default(),
    };
    (slot.placements.iter())
        .filter(|p| !slot.boarded.contains(p))
        .map(|&p| (p, board))
        .collect()
}

/// The way `slot`'s shelf faces, as a turn about the up axis: square to
/// the line from it to the nearest slot on its row, on the side its goods
/// face. The goods' own turn is off by up to a radian, as it suits their
/// model.
fn facing(slot: &Slot, slots: &[Slot]) -> f32 {
    let turn = rotation(slot.rotate.unwrap_or_default());
    let front = [turn[0][2], turn[2][2]];
    let beside = (slots.iter())
        .filter(|s| s.shop == slot.shop && s.hash() != slot.hash())
        .filter(|s| (s.pos[1] - slot.pos[1]).abs() < ROW)
        .min_by(|a, b| flat(a.pos, slot.pos).total_cmp(&flat(b.pos, slot.pos)));
    let Some(beside) = beside else {
        return front[0].atan2(front[1]);
    };
    let (x, z) = (beside.pos[0] - slot.pos[0], beside.pos[2] - slot.pos[2]);
    let out = match z * front[0] - x * front[1] >= 0.0 {
        true => [z, -x],
        false => [-z, x],
    };
    out[0].atan2(out[1])
}

/// Stands each of `boards` behind its goods in `root`, a map's doc, and
/// links the goods to it. Its gate is the caller's to give. Whether
/// `root` changed.
pub(super) fn place(root: &mut Byml, boards: &HashMap<u64, Board>) -> Result<bool> {
    let Some(Byml::Array(list)) = root.as_mut_map()?.get_mut("Actors") else {
        return Ok(false);
    };
    let mut new = Vec::new();
    for goods in list.iter_mut() {
        let Some(of) = hash_of(goods) else { continue };
        let (Some(board), Some(pos)) = (boards.get(&of), vec3(goods, "Translate")) else {
            continue;
        };
        new.push(board.stand(goods, of, pos)?);
        link(goods, of, hash(of))?;
    }
    let placed = !new.is_empty();
    list.extend(new);
    Ok(placed)
}

/// The hash of the board behind goods placement `of`.
pub(super) fn hash(of: u64) -> u64 {
    copy_hash(of, STEP)
}

impl Board {
    /// This board behind `goods`, whose placement is `of` at `pos`.
    fn stand(&self, goods: &Byml, of: u64, [x, y, z]: [f32; 3]) -> Result<Byml> {
        let mut board = goods.clone();
        rehash(&mut board, hash(of))?;
        let map = board.as_mut_map()?;
        map.remove("Links");
        map.remove(DYNAMIC);
        map.insert(GYAML.into(), Byml::String(BOARD.get().into()));
        let floats = |v: [f32; 3]| Byml::Array(v.map(Byml::Float).into());
        let (sin, cos) = self.yaw.sin_cos();
        let at = [x - BEHIND * sin, y + self.rise, z - BEHIND * cos];
        map.insert("Translate".into(), floats(at));
        map.insert("Rotate".into(), floats([0.0, self.yaw, 0.0]));
        Ok(board)
    }
}

/// Adds a `Reference` link to `goods`, placement `of`, naming `to`.
fn link(goods: &mut Byml, of: u64, to: u64) -> Result<()> {
    let name = || Byml::String(field::REFERENCE.get().into());
    let mut link = BymlMap::default();
    link.insert("Dst".into(), Byml::U64(to));
    link.insert("Gyaml".into(), name());
    link.insert("Name".into(), name());
    link.insert("Src".into(), Byml::U64(of));
    let map = goods.as_mut_map()?;
    let links = (map.entry("Links".into())).or_insert_with(|| Byml::Array(Vec::new()));
    links.as_mut_array()?.push(Byml::Map(link));
    Ok(())
}

/// The vanilla boards in a map's placements, by hash.
pub(super) fn hashes(actors: &[Byml]) -> HashSet<u64> {
    (actors.iter())
        .filter(|a| crate::checks::str_field(a, GYAML) == Some(BOARD.get()))
        .filter_map(hash_of)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{Drop, actors, bancs, str_field};
    use crate::game::dev_dump;
    use crate::gamedata::{self, GameData};
    use crate::known::item;
    use crate::settings::{NewGame, ShopSlots};
    use crate::shops::signs::{COUNTED, signs_of};
    use crate::shops::{Shelves, slots};
    use crate::standins::Tables;
    use crate::world::presence_of;
    use ounce_formats::{BymlDoc, murmur3};

    /// How far turn `a` is from turn `b`.
    fn apart(a: f32, b: f32) -> f32 {
        let off = (a - b).rem_euclid(std::f32::consts::TAU);
        off.min(std::f32::consts::TAU - off)
    }

    /// A placement's turn about the up axis.
    fn yaw(actor: &Byml) -> f32 {
        let turn = rotation(vec3(actor, "Rotate").unwrap_or_default());
        turn[0][2].atan2(turn[2][2])
    }

    #[test]
    fn a_board_stands_where_the_vanilla_signs_do() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut seen = (0, 0);
        for (_, doc) in bancs(&romfs).unwrap() {
            let doc = doc.unwrap();
            let list = actors(&doc.root).unwrap();
            let by: HashMap<u64, &Byml> =
                list.iter().filter_map(|a| Some((hash_of(a)?, a))).collect();
            for slot in &slots {
                for of in &slot.placements {
                    let Some(goods) = by.get(of) else { continue };
                    let at = vec3(goods, "Translate").unwrap();
                    let board = Board {
                        yaw: facing(slot, &slots),
                        rise: heights::plank(slot.hash()).unwrap_or_default(),
                    };
                    let mine = board.stand(goods, *of, at).unwrap();
                    let pos = vec3(&mine, "Translate").unwrap();
                    for sign in signs_of(goods).map(|s| by[&s]) {
                        let off = apart(yaw(sign), yaw(&mine));
                        assert!(off < 0.35, "{} {}: {off}", slot.shop, slot.number);
                        seen.0 += 1;
                        if str_field(sign, GYAML) == Some(BOARD.get()) {
                            let far = dist(vec3(sign, "Translate").unwrap(), pos);
                            assert!(far < 0.15, "{} {}: {far}", slot.shop, slot.number);
                            seen.1 += 1;
                        }
                    }
                }
            }
        }
        // 47 count signs, and the six boards goods name.
        assert_eq!(seen, (53, 6));
    }

    /// A seed's entries are written in this order, so one that changed from
    /// run to run made the same seed's files differ.
    #[test]
    fn a_slots_boards_come_in_its_placements_order() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut several = 0;
        for slot in &slots {
            let got: Vec<u64> = (behind(slot, &slots).into_iter()).map(|(p, _)| p).collect();
            let want: Vec<u64> = (slot.placements.iter().copied())
                .filter(|p| !slot.boarded.contains(p))
                .collect();
            several += usize::from(want.len() > 1);
            assert_eq!(got, want, "{} {}", slot.shop, slot.number);
        }
        assert!(several > 8, "{several} slots with boards to order");
    }

    #[test]
    fn every_check_slots_goods_name_one_board_that_stands_once_they_sell() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = slots(&romfs).unwrap();
        // Hookshots, so every slot has two steps and no count sign.
        let drops = (slots.iter())
            .map(|s| (s.hash(), Drop::from(item::HOOKSHOT.to_string())))
            .collect();
        let new_game = NewGame {
            shop_slots: Some(ShopSlots::Eight),
            progressive: true,
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables).unwrap();
        let mut data = BymlDoc::parse(&romfs.read(gamedata::PATH).unwrap()).unwrap();
        gamedata::add_exps(&mut data.root, &shelves.exps).unwrap();
        let mut ours = GameData::parse(&data.to_binary()).unwrap();
        let boarded: usize = slots.iter().map(|s| s.boarded.len()).sum();
        // Those six, and five more behind the Kokiri Shop's goods before
        // the Deku Tree, which none names: always up, as those goods aren't
        // sold yet.
        assert_eq!(boarded, 11);
        let (mut own, mut unnamed) = (0, 0);
        for (_, doc) in bancs(&romfs).unwrap() {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            let vanilla: HashMap<u64, Byml> = (actors(&root).unwrap().iter())
                .filter_map(|a| Some((hash_of(a)?, a.clone())))
                .collect();
            if !shelves.place(&mut root).unwrap() {
                continue;
            }
            let list = actors(&root).unwrap();
            let all = hashes(list);
            for slot in &slots {
                for &of in slot.placements.iter().filter(|p| vanilla.contains_key(p)) {
                    for goods in [of, copy_hash(of, 1)] {
                        let goods = list.iter().find(|a| hash_of(a) == Some(goods)).unwrap();
                        let named: Vec<u64> = signs_of(goods).collect();
                        assert!(named.iter().all(|n| all.contains(n)), "{of}: {named:?}");
                        match named[..] {
                            [board] if board == hash(of) => {
                                assert!(!slot.boarded.contains(&of), "{of}");
                                let at = list.iter().find(|a| hash_of(a) == Some(board)).unwrap();
                                let gate = presence_of(at).unwrap();
                                assert!(!gate.negated);
                                // Its Bool is added later, so it reads as a hash.
                                let sold = crate::shops::sold::flag(slot);
                                let sold = ours.name(murmur3(sold.as_bytes()));
                                // The slot's own gate still holds.
                                let want = match presence_of(&vanilla[&of]) {
                                    Some(own) => {
                                        ours.learn(&own.flag);
                                        let bang = if own.negated { "!" } else { "" };
                                        format!("{bang}{} && {sold}", own.flag)
                                    }
                                    None => sold,
                                };
                                let exp = ours.expr(&gate.flag).unwrap().unwrap();
                                assert_eq!(exp, want, "{of}");
                                own += 1;
                            }
                            [_] => assert!(slot.boarded.contains(&of), "{of}"),
                            [] => {
                                assert!(slot.boarded.contains(&of), "{of}");
                                unnamed += 1;
                            }
                            _ => panic!("{of} names {named:?}"),
                        }
                    }
                }
            }
        }
        let placed: usize = slots.iter().map(|s| s.placements.len()).sum();
        assert_eq!((own, unnamed), (2 * (placed - 11), 2 * 5));
    }

    #[test]
    fn a_counted_sale_keeps_its_count_sign_beside_its_board() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let slots = slots(&romfs).unwrap();
        let counted = |s: &&Slot| s.signs.contains_key(&s.hash()) && s.boarded.is_empty();
        let slot = slots.iter().find(counted).unwrap();
        let (of, sign) = (slot.hash(), slot.signs[&slot.hash()]);
        let drops = HashMap::from([(of, Drop::from(actor::T_BOX_RUPEE_RED.to_string()))]);
        let new_game = NewGame {
            shop_slots: Some(ShopSlots::Eight),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables).unwrap();
        let mut root = (bancs(&romfs).unwrap())
            .map(|(_, d)| std::sync::Arc::unwrap_or_clone(d.unwrap()).root)
            .find(|r| actors(r).unwrap().iter().any(|a| hash_of(a) == Some(of)))
            .unwrap();
        shelves.place(&mut root).unwrap();
        let list = actors(&root).unwrap();
        let goods = list.iter().find(|a| hash_of(a) == Some(of)).unwrap();
        assert_eq!(signs_of(goods).collect::<Vec<_>>(), [sign, hash(of)]);
        let sign = list.iter().find(|a| hash_of(a) == Some(sign)).unwrap();
        assert!(str_field(sign, GYAML).unwrap().starts_with(COUNTED));
    }
}
