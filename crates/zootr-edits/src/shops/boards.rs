//! The "Sold Out" board a check slot's goods leave behind. Goods tell the
//! placements their `Reference` links name whether they're sold out: a
//! [`BOARD`] shows itself then and hides until, and a count sign
//! ([`super::signs`]) does the reverse. The vanilla game stands a board
//! behind the few goods that can run out, and the rest just vanish. So
//! each check slot without one gets a board of its own.
//!
//! Either board stands only once the slot's sale set its Bool
//! ([`super::sold`]). Goods speak up again only once Link is done
//! browsing, which left the shelf bare until then, and a board is up until
//! it hears otherwise: one that loaded after its goods spoke stood behind
//! an item still for sale (live, 2026-12-16).

use std::collections::HashMap;

use anyhow::Result;
use ounce_formats::vec3::flat;
use ounce_formats::{Byml, BymlMap};

use super::Slot;
use super::gaps::ROW;
use super::signs::ANY_SIGN;
use crate::checks::{DYNAMIC, GYAML, ROTATE, TRANSLATE, actor_list, hash_of, triple, vec3};
use crate::checks::{copy_hash, rehash};
use crate::heights;
use crate::holders::shops::{BOARD, SHOPS};
use crate::known::{ActorName, field};
use crate::shape::rotation;

/// How far behind its goods a board stands, in metres: what the vanilla
/// game leaves behind its bottles, the least it leaves anywhere.
const BEHIND: f32 = 0.17;
/// How far behind its shelf's drawn front a count sign stands, in metres:
/// 2 cm further out than most vanilla ones, so none of the tag is in the
/// shelf.
const SIGN_BEHIND: f32 = 0.46;
/// The signs a counter or a keeper would hide, by shop and slot, and how far
/// up each goes. The Market's Potion Shop hides its whole bottom shelf's
/// front, so those stand on the shelf, and the Zora holds a hand out over
/// the third slot's.
const HIDDEN: [(&str, usize, f32); 6] = [
    (SHOPS[0], 6, 0.05),
    (SHOPS[2], 1, 0.11),
    (SHOPS[2], 2, 0.11),
    (SHOPS[2], 5, 0.11),
    (SHOPS[2], 7, 0.11),
    (SHOPS[7], 3, 0.13),
];
/// The "step" a board's hash is made by, past any slot's real steps.
const STEP: usize = 64;

/// A "Sold Out" board or a count sign to stand behind a goods placement.
/// Both are one model, whose board stands on the plank and whose sign
/// hangs off the plank's front.
#[derive(Clone, Copy)]
pub(super) struct Board {
    /// The actor that stands there.
    kind: &'static ActorName,
    /// How far behind the goods, in metres.
    behind: f32,
    /// Its turn about the up axis, facing out of the shelf.
    yaw: f32,
    /// Its height over the goods' placement: their plank.
    rise: f32,
}

/// The board behind each of `slot`'s placements that has no vanilla one,
/// by the goods' hash, in the placements' order. `slots` holds the rest of
/// its shop.
pub(super) fn behind(slot: &Slot, slots: &[Slot]) -> Vec<(u64, Board)> {
    let board = Board::at(slot, slots, BOARD, BEHIND);
    (slot.placements.iter())
        .filter(|p| !slot.boarded.contains_key(p))
        .map(|&p| (p, board))
        .collect()
}

/// The count sign behind a placement of `slot` that has no vanilla one:
/// as far back as another of its placements has it, else [`SIGN_BEHIND`] its
/// shelf's front, so the shelf doesn't hide it.
pub(super) fn sign(slot: &Slot, slots: &[Slot]) -> Board {
    let front = heights::shelf_front(slot.hash()).map(|f| SIGN_BEHIND - f);
    let behind = slot.sign_behind.or(front).unwrap_or(BEHIND);
    let mut sign = Board::at(slot, slots, ANY_SIGN, behind);
    let hidden = (HIDDEN.iter()).find(|(shop, n, _)| (*shop, *n) == (slot.shop, slot.number));
    sign.rise += hidden.map_or(0.0, |(.., up)| *up);
    sign
}

/// The way `slot`'s shelf faces, as a turn about the up axis: square to
/// the line from it to the nearest slot on its row, on the side its goods
/// face. The goods' own turn is off by up to a radian, as it suits their
/// model.
pub fn facing(slot: &Slot, slots: &[Slot]) -> f32 {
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

/// Stands each of `boards` behind its goods in `root`, a map's doc, under
/// the hash `named` gives it, and links the goods to it. Its gate is the
/// caller's to give. Whether `root` changed.
pub(super) fn place(
    root: &mut Byml,
    boards: &HashMap<u64, Board>,
    named: fn(u64) -> u64,
) -> Result<bool> {
    let Some(list) = actor_list(root)? else {
        return Ok(false);
    };
    let mut new = Vec::new();
    for goods in list.iter_mut() {
        let Some(of) = hash_of(goods) else { continue };
        let (Some(board), Some(pos)) = (boards.get(&of), vec3(goods, TRANSLATE)) else {
            continue;
        };
        new.push(board.stand(goods, named(of), pos)?);
        link(goods, of, named(of))?;
    }
    let placed = !new.is_empty();
    list.extend(new);
    Ok(placed)
}

/// The hash of the board behind goods placement `of`.
pub(super) fn hash(of: u64) -> u64 {
    copy_hash(of, STEP)
}

/// The hash of the count sign behind goods placement `of`, where the game
/// has none.
pub(super) fn sign_hash(of: u64) -> u64 {
    copy_hash(of, STEP + 1)
}

impl Board {
    fn at(slot: &Slot, slots: &[Slot], kind: &'static ActorName, behind: f32) -> Self {
        Self {
            kind,
            behind,
            yaw: facing(slot, slots),
            rise: heights::plank(slot.hash()).unwrap_or_default(),
        }
    }

    /// This board behind `goods`, which stand at `pos`, as placement `hash`.
    fn stand(&self, goods: &Byml, hash: u64, [x, y, z]: [f32; 3]) -> Result<Byml> {
        let mut board = goods.clone();
        rehash(&mut board, hash)?;
        let map = board.as_mut_map()?;
        map.remove("Links");
        map.remove(DYNAMIC);
        map.insert(GYAML.into(), Byml::String(self.kind.get().into()));
        let (sin, cos) = self.yaw.sin_cos();
        let at = [x - self.behind * sin, y + self.rise, z - self.behind * cos];
        map.insert(TRANSLATE.into(), triple(at));
        map.insert(ROTATE.into(), triple([0.0, self.yaw, 0.0]));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::Tables;
    use crate::checks::{Dropped, actors, area_of, banc_files, bancs, load_bancs, str_field};
    use crate::game::dev_dump;
    use crate::gamedata::{self, GameData};
    use crate::known::{area, item};
    use crate::settings::{NewGame, Setting, ShopSlots, Words};
    use crate::shops::signs::COUNTED;
    use crate::shops::{Shelves, signs_of, slots, sold_out};
    use crate::world::presence_of;
    use ounce_formats::murmur3;
    use ounce_formats::vec3::dist;

    /// How far turn `a` is from turn `b`.
    fn apart(a: f32, b: f32) -> f32 {
        let off = (a - b).rem_euclid(std::f32::consts::TAU);
        off.min(std::f32::consts::TAU - off)
    }

    /// A placement's turn about the up axis.
    fn yaw(actor: &Byml) -> f32 {
        let turn = rotation(vec3(actor, ROTATE).unwrap_or_default());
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
                    let at = vec3(goods, TRANSLATE).unwrap();
                    let board = Board::at(slot, &slots, BOARD, BEHIND);
                    let mine = board.stand(goods, hash(*of), at).unwrap();
                    let pos = vec3(&mine, TRANSLATE).unwrap();
                    for sign in signs_of(goods).map(|s| by[&s]) {
                        let off = apart(yaw(sign), yaw(&mine));
                        assert!(off < 0.35, "{} {}: {off}", slot.shop, slot.number);
                        seen.0 += 1;
                        if str_field(sign, GYAML) == Some(BOARD.get()) {
                            let far = dist(vec3(sign, TRANSLATE).unwrap(), pos);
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

    /// A sign hangs off its shelf's front, so one of ours too far back is in
    /// the wood. Each vanilla sign, had the game left it out, comes back
    /// within 4 cm of where it hangs.
    #[test]
    fn a_sign_hangs_where_the_game_would_hang_it() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        let mut seen = 0;
        for slot in &slots {
            let Some(behind) = slot.sign_behind else {
                continue;
            };
            let mut without = slots.clone();
            let bare = |s: &&mut Slot| s.hash() == slot.hash();
            let own = without.iter_mut().find(bare).unwrap();
            own.sign_behind = None;
            let own = own.clone();
            let deeper = sign(&own, &without).behind - behind;
            assert!(
                deeper.abs() < 0.04,
                "{} {}: {deeper}",
                slot.shop,
                slot.number
            );
            assert_eq!(sign(slot, &slots).behind, behind);
            seen += 1;
        }
        assert!(seen > 25, "{seen} slots with a vanilla sign");
    }

    /// The Market's Potion Shop has its whole bottom shelf's signs up on it.
    #[test]
    fn the_signs_a_counter_hides_go_up() {
        let Some(romfs) = dev_dump() else { return };
        let slots = slots(&romfs).unwrap();
        for slot in slots.iter().filter(|s| s.shop == SHOPS[2]) {
            let bottom =
                (slots.iter()).any(|s| s.shop == slot.shop && s.pos[1] - slot.pos[1] > ROW);
            let up = sign(slot, &slots).rise > heights::plank(slot.hash()).unwrap() + 0.1;
            assert_eq!(up, bottom, "{} {}", slot.shop, slot.number);
        }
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
                .filter(|p| !slot.boarded.contains_key(p))
                .collect();
            several += usize::from(want.len() > 1);
            assert_eq!(got, want, "{} {}", slot.shop, slot.number);
        }
        assert!(several > 8, "{several} slots with boards to order");
    }

    /// The Kokiri Shop has each kind of slot: its own gate, a vanilla board
    /// its goods name, and one they don't.
    #[test]
    fn a_check_slots_goods_name_one_board_that_stands_once_they_sell() {
        let Some(romfs) = dev_dump() else { return };
        let gd = GameData::load(&romfs).unwrap();
        let tables = Tables::load(&romfs).unwrap();
        let forest = |s: &Slot| s.area == *area::KOKIRI_FOREST;
        let slots: Vec<_> = (slots(&romfs).unwrap().into_iter())
            .filter(forest)
            .collect();
        // Hookshots, so every slot has two steps and no count sign.
        let drops = (slots.iter())
            .map(|s| (s.hash(), Dropped::from(item::HOOKSHOT)))
            .collect();
        let new_game = NewGame {
            shop_slots: Some(ShopSlots::Eight),
            on: Words::of([Setting::ProgressiveItems]),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
        let mut ours =
            GameData::edited(&romfs, |root| gamedata::add_exps(root, &shelves.exps)).unwrap();
        let boarded: usize = slots.iter().map(|s| s.boarded.len()).sum();
        // Two that goods name, and five behind the goods before the Deku
        // Tree, which none names.
        assert_eq!(boarded, 7);
        let (mut own, mut unnamed, mut gated) = (0, 0, 0);
        let mut files = banc_files(&romfs).unwrap();
        files.retain(|f| area_of(f) == area::KOKIRI_FOREST.get());
        for (_, doc) in load_bancs(&romfs, files) {
            let mut root = std::sync::Arc::unwrap_or_clone(doc.unwrap()).root;
            let vanilla: HashMap<u64, Byml> = (actors(&root).unwrap().iter())
                .filter_map(|a| Some((hash_of(a)?, a.clone())))
                .collect();
            if !shelves.place(&mut root).unwrap() {
                continue;
            }
            let list = actors(&root).unwrap();
            let all = sold_out(list);
            for (slot, of) in slots
                .iter()
                .flat_map(|s| s.placements.iter().map(move |p| (s, p)))
            {
                let board = slot.boarded.get(of).copied().unwrap_or_else(|| hash(*of));
                let Some(at) = list.iter().find(|a| hash_of(a) == Some(board)) else {
                    continue;
                };
                let gate = presence_of(at).unwrap();
                assert!(!gate.negated);
                // Its Bool is added later, so it reads as a hash.
                let sold = ours.name(murmur3(crate::shops::sold::flag(slot)));
                // The slot's own gate still holds.
                let want = match slot.presence.get(of) {
                    Some(own) => {
                        ours.learn(&own.flag);
                        let bang = if own.negated { "!" } else { "" };
                        format!("{bang}{} && {sold}", own.flag)
                    }
                    None => sold,
                };
                assert_eq!(ours.expr(&gate.flag).unwrap().unwrap(), want, "{of}");
                gated += 1;
            }
            for slot in &slots {
                for &of in slot.placements.iter().filter(|p| vanilla.contains_key(p)) {
                    for goods in [of, copy_hash(of, 1)] {
                        let goods = list.iter().find(|a| hash_of(a) == Some(goods)).unwrap();
                        let named: Vec<u64> = signs_of(goods).collect();
                        assert!(named.iter().all(|n| all.contains(n)), "{of}: {named:?}");
                        match named[..] {
                            [board] if board == hash(of) => {
                                assert!(!slot.boarded.contains_key(&of), "{of}");
                                own += 1;
                            }
                            [_] => assert!(slot.boarded.contains_key(&of), "{of}"),
                            [] => {
                                assert!(slot.boarded.contains_key(&of), "{of}");
                                unnamed += 1;
                            }
                            _ => panic!("{of} names {named:?}"),
                        }
                    }
                }
            }
        }
        let placed: usize = slots.iter().map(|s| s.placements.len()).sum();
        assert_eq!((own, unnamed), (2 * (placed - 7), 2 * 5));
        assert_eq!(gated, placed);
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
        let drops = HashMap::from([(of, Dropped::from(item::T_BOX_RUPEE_RED))]);
        let new_game = NewGame {
            shop_slots: Some(ShopSlots::Eight),
            ..NewGame::default()
        };
        let shelves = Shelves::new(&slots, &drops, &new_game, &gd, &tables, &[]).unwrap();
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
