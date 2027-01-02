//! An enemy that's a check drops its item as it's beaten. When the room
//! then takes it away for good, an item left behind would be lost: from the
//! next load on it lies where the enemy was placed, until it's picked up.
//!
//! Beating the enemy sets an unsaved Bool ([`fought`]), so the item doesn't
//! lie there while the enemy's own drop may still be about. A map load
//! clears it. It marks the check known too, so the tracker says what the
//! fight paid for before Link walks over to pick it up.

mod grotto;
mod lake;
pub mod links;
mod own;
pub mod scenes;
mod ship;
mod spots;

use std::collections::HashSet;

use anyhow::{Context, Result};
use oot_api::Check;
use ounce_formats::ainb::File;
use ounce_formats::{Byml, BymlDoc};
use ounce_romfs::{ModBuilder, Romfs};

use crate::actors::Tables;
use crate::checks::{self, Cleared, ItemCheck, TRANSLATE, hash_of};
use crate::drops::lent;
use crate::enemies::shuffle::EnemyMap;
use crate::gamedata::{self, Op};
use crate::known::{ActorName, FlagName, ModuleName, Name, actor, field, flag, module};
use crate::marks;
use crate::picked::{After, Holder, got, known_flag};
use crate::pickups::{foes, nodes, placed};
use crate::rsdb::Tags;
use crate::shows::{and, by_name, not};

/// The enemies whose room's graph doesn't say which flag their defeat sets,
/// as a scene sets it: the flag, and the graph, node and output that tell
/// when each is beaten.
const TOLD: [(Check, &FlagName, &ModuleName, usize, &Name); 3] = [
    // His room never asks whether he's dead, only for his last scene.
    (
        Check::JabuB1BigOcto,
        flag::GET_STONE_OF_WATER_BIG_OCTO_DEFEAT,
        module::ENEMY_MIDDLE_BOSS_BIG_OCTO_PREFAB_076E,
        0,
        field::IS_DEATH_EVENT_PLAY,
    ),
    (
        Check::FireTemple3FFlareDancer,
        flag::GIMMICK_DEFEAT_ENEMY_OPEN_FIRE_TEMPLE_01,
        module::FIRE_TEMPLE_LEVEL_ROOM_24_PREFAB_44C0,
        4,
        field::DEAD,
    ),
    // The scene it dies in sets it, maybe before its node says it's dead.
    (
        Check::Jabu1FRedTentacle,
        flag::INSIDEJABUJABU_ROOM10_CLEARED,
        module::INSIDE_JABU_JABU_BELLY_LEVEL_ROOM_10_PREFAB_5540,
        4,
        field::IS_DEAD_NOT_DELAY,
    ),
];

/// How `check`'s room takes it away for good once it's beaten, if it's an
/// enemy whose room does.
pub fn cleared(check: &ItemCheck) -> Option<Cleared> {
    let told = TOLD.iter().find(|(of, ..)| of.hash() == check.hash);
    let told = told.map(|(_, flag, graph, node, output)| Cleared {
        flag: flag.to_string(),
        graph: format!("{graph}.logic.module"),
        node: *node,
        output: output.to_string(),
    });
    told.or_else(|| check.cleared.clone())
}

/// The BoolExp the item of the enemy placed as `hash` lies by.
fn lies(hash: u64) -> String {
    format!("Rando_Lies_{hash}")
}

/// Where the item of the enemy placed as `hash` lies, as a placement.
pub fn lain(hash: u64) -> u64 {
    crate::known::hash(&lies(hash))
}

/// The unsaved Bool set as the enemy placed as `hash` is beaten.
fn fought(hash: u64) -> String {
    format!("Rando_Fought_{hash}")
}

/// Each of `holders` its room takes away for good.
fn gone(holders: &[Holder]) -> impl Iterator<Item = (&Holder, &Cleared)> {
    (holders.iter()).filter_map(|h| Some((h, h.cleared.as_ref()?)))
}

/// The placement of each item that lies in the place of one of `holders`.
pub fn all_lain(holders: &[Holder]) -> HashSet<u64> {
    gone(holders).map(|(h, _)| lain(h.hash)).collect()
}

/// What lies in `of`'s place once its room is cleared.
pub fn lying(of: &Holder) -> Holder {
    Holder {
        hash: lain(of.hash),
        check: of.check,
        shared: of.shared,
        after: After::Lain,
        far: 0,
        keyed: true,
        stays: false,
        gate: None,
        soul: None,
        cleared: None,
    }
}

/// `chained`, the steps past the first that each enemy's or tree's drop
/// swaps to, and the same for each item lying in an enemy's place.
pub fn chained(holders: &[Holder], chained: &[(u64, String)]) -> Vec<(u64, String)> {
    let gone: Vec<u64> = gone(holders).map(|(h, _)| h.hash).collect();
    let lying = chained.iter().filter(|(of, _)| gone.contains(of));
    let lying = lying.map(|(of, actor)| (lain(*of), actor.clone()));
    chained.iter().cloned().chain(lying).collect()
}

/// The unsaved Bools the seed adds for `holders`.
pub fn bools(holders: &[Holder]) -> Vec<String> {
    gone(holders).map(|(h, _)| fought(h.hash)).collect()
}

/// The BoolExp each item lies by: the room is cleared, the item isn't
/// taken, and its enemy wasn't beaten since the map loaded.
pub fn exps(holders: &[Holder]) -> Vec<(String, Vec<Op>)> {
    let program = |(h, room): (&Holder, &Cleared)| {
        let left = not(by_name(&got(h.check), Op::Exp));
        let since = not(by_name(&fought(h.hash), Op::Bool));
        let won = by_name(&room.flag, Op::Bool);
        (lies(h.hash), and(and(won, left), since))
    };
    gone(holders).map(program).collect()
}

/// Lay each item where its enemy stands in `root`, a Banc file's doc, or by
/// it. Run once the fields are written, which name the item. Whether it
/// changed.
pub fn lay(root: &mut Byml, holders: &[Holder]) -> Result<bool> {
    let gone: HashSet<u64> = gone(holders).map(|(h, _)| h.hash).collect();
    let mut laid = Vec::new();
    for actor in checks::actors(root)? {
        let Some(hash) = hash_of(actor).filter(|h| gone.contains(h)) else {
            continue;
        };
        let drop = marks::dropped(actor).with_context(|| format!("{hash} drops nothing"))?;
        let at =
            checks::vec3(actor, TRANSLATE).with_context(|| format!("{hash} stands nowhere"))?;
        let at = checks::triple(spots::moved(hash, at).unwrap_or(at));
        let turn = checks::triple([0.0; 3]);
        let mut item = checks::placement(drop, lain(hash), at, turn, vec![]);
        checks::gate(&mut item, &lies(hash), false)?;
        laid.push(item);
    }
    if laid.is_empty() {
        return Ok(false);
    }
    checks::actor_list(root)?.context("no actors")?.extend(laid);
    Ok(true)
}

/// The Struct of how many of each enemy Link has beaten, by its actor's
/// name. The Hall of Fallen Foes shows an enemy whose count isn't 0.
const BEATEN: u32 = 0xfb4b_52f6;

/// Each kind of enemy that stands where one of `pieces` is an enemy's: the
/// one `drawn` puts there, or its own.
pub fn kinds(pieces: &[ItemCheck], drawn: &EnemyMap) -> Vec<&'static ActorName> {
    let stands = |c| foes::holds(c).then(|| drawn.get(&c.hash).map_or(placed(c), String::as_str));
    let stand: HashSet<&str> = pieces.iter().filter_map(stands).collect();
    let kinds = foes::all().flat_map(|k| k.actors).copied();
    kinds.filter(|a| stand.contains(a.get())).collect()
}

/// Count the defeat of the marked copy of each of `kinds` as its enemy's.
pub fn count(root: &mut Byml, kinds: &[&ActorName]) -> Result<()> {
    for foe in kinds {
        gamedata::share_member(root, BEATEN, foe, &marked(foe)?)?;
    }
    Ok(())
}

/// `foe`'s marked copy.
fn marked(foe: &ActorName) -> Result<String> {
    marks::marked_actor(foe).with_context(|| format!("{foe} has no copy"))
}

/// Write the marked copy of each of `kinds`, and lend a drop param to each
/// copy with none. The enemy itself holds no item, and other packs carry its
/// param too: the blue and green Tentacles the red one's.
pub fn copies(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    tables: &mut Tables,
    tags: &mut Tags,
    kinds: &[&ActorName],
) -> Result<()> {
    marks::foes::write(romfs, builder, tables, tags, kinds)?;
    let copies = kinds.iter().filter_map(|a| marks::marked_actor(a));
    lent::write(romfs, builder, copies, false)?;
    own::write(romfs, builder, kinds)?;
    if kinds.contains(&actor::ENEMY_MIDDLE_BOSS_BIG_OCTO) {
        octo_drops(builder)?;
    }
    Ok(())
}

/// Big Octo's own table of what each way of dying does.
fn octo_deaths() -> String {
    let octo = actor::ENEMY_MIDDLE_BOSS_BIG_OCTO;
    let kind = "pp__CombinationDataTableData";
    format!(
        "System/CombinationDataTableData/{octo}_game__death__DeathReasonProcedures.{kind}.bgyml"
    )
}

/// Have Big Octo drop something. Out of life he waits for his last scene,
/// which ends him by request, and in the game that drops nothing.
fn octo_drops(builder: &mut ModBuilder) -> Result<()> {
    let path = octo_deaths();
    let mut doc = BymlDoc::parse(&builder.read(&path)?)?;
    let cells = doc.root.as_mut_map()?.get_mut(field::CELL_LIST.get());
    let cells = cells.context("no ways to die")?.as_mut_map()?;
    let asked = cells.get_mut(field::AI_DATA.get());
    let asked = asked.context("no scene ends him")?.as_mut_map()?;
    asked.insert(field::IS_DROP_ITEM.get().into(), Byml::Bool(true));
    builder.write(&path, &doc.to_binary())
}

/// Bring the marked copies [`copies`] wrote up to their enemies, once every
/// other edit of an enemy's or Link's files is in.
pub fn keep_up(builder: &mut ModBuilder, kinds: &[&'static ActorName]) -> Result<()> {
    marks::foes::keep_up(builder, kinds.iter().copied())
}

/// Run `edit` on the node that brings each marked one of `of` in, in its
/// room's graph. After the twins took their nodes, which copy the room's own.
fn edit_marked(
    romfs: &Romfs,
    builder: &mut ModBuilder,
    holders: &[Holder],
    of: &[Check],
    edit: fn(&mut File, usize) -> Result<()>,
) -> Result<()> {
    let wanted = |h: &&Holder| of.iter().any(|c| c.hash() == h.hash);
    let marked: HashSet<u64> = holders.iter().filter(wanted).map(|h| h.hash).collect();
    if marked.is_empty() {
        return Ok(());
    }
    for (graph, node) in nodes::creators(romfs, &marked)?.into_values().flatten() {
        let rel = crate::gates::path(&graph);
        let mut f = File::parse(&builder.read(&rel)?)?;
        edit(&mut f, node).with_context(|| format!("{rel} node {node}"))?;
        builder.write(&rel, &f.to_bytes()?)?;
    }
    Ok(())
}

/// Each room hears its enemy die, which sets [`fought`] and marks its check
/// known ([`known_flag`]). The room says the beat, rather than the hook
/// reading a death record: not every enemy leaves one the hook could read.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder, holders: &[Holder]) -> Result<()> {
    ship::write(romfs, builder, holders)?;
    grotto::write(romfs, builder, holders)?;
    lake::write(romfs, builder, holders)?;
    let mut gone = gone(holders).peekable();
    if gone.peek().is_none() {
        return Ok(());
    }
    let (donor, set) = nodes::donor(romfs, field::TRIGGER_GAME_DATA_SET_BOOL_TRUE)?;
    for (h, room) in gone {
        let rel = crate::gates::path(&room.graph);
        let mut f = File::parse(&builder.read(&rel)?).with_context(|| rel.clone())?;
        for name in [fought(h.hash), known_flag(h.check)] {
            let to = f.copy_node(&donor, set)?;
            f.set_value(to, field::GAME_DATA_NAME_BOOL, name.as_str())?;
            f.link(to, field::IS_DRIVE, room.node, &room.output)
                .with_context(|| rel.clone())?;
        }
        builder.write(&rel, &f.to_bytes()?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ounce_formats::murmur3;

    use super::*;
    use crate::checks::{DYNAMIC, Dropped};
    use crate::game::dev_dump;
    use crate::gamedata::GameData;
    use crate::holders::links::Links;
    use crate::known::{ItemName, MapName, item};
    use crate::picked::{self, flag as picked_flag};
    use crate::pickups::steps::Steps;
    use crate::pickups::{Kind, MINI_BOSSES, SMALL, TOUGH, moved};
    use crate::progressive::Lines;
    use crate::world::presence_of;

    /// Every enemy that's a check, watched as a seed has them.
    pub(super) fn foes_of(romfs: &Romfs) -> Vec<ItemCheck> {
        let mut checks = crate::pickups::watched(romfs).unwrap();
        checks.retain(foes::holds);
        checks
    }

    /// Every one of them marked.
    pub(super) fn holders(romfs: &Romfs) -> Vec<Holder> {
        picked::holders(&foes_of(romfs), &HashMap::new(), Links::apart())
    }

    #[test]
    fn every_mini_boss_and_some_others_go_for_good_once_beaten() {
        let Some(romfs) = dev_dump() else { return };
        let checks = foes_of(&romfs);
        let goes = |kind: &Kind| {
            let kind = checks.iter().filter(|c| kind.holds(c));
            kind.filter(|c| cleared(c).is_some()).count()
        };
        assert_eq!([&MINI_BOSSES, &TOUGH, &SMALL].map(goes), [10, 69, 61]);
    }

    /// Each enemy's node says when it dies, in the graph of its own room,
    /// and marks its check known there.
    #[test]
    fn each_enemys_room_hears_it_die() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-foe-drops");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let holders = holders(&romfs);
        write(&romfs, &mut builder, &holders).unwrap();
        for (h, room) in gone(&holders) {
            let rel = crate::gates::path(&room.graph);
            let g = File::parse(&builder.read(&rel).unwrap()).unwrap();
            let g = g.graph().unwrap();
            // A room can hold two enemies of one check, so the Bool it sets
            // is named for the check and driven by the enemy's own node.
            let sets = |name: &str| {
                (g.nodes.iter()).any(|n| {
                    n.str(field::GAME_DATA_NAME_BOOL) == Some(name)
                        && n.input(field::IS_DRIVE).is_some_and(|i| {
                            i.sources
                                .iter()
                                .any(|s| (s.node, &s.output) == (room.node, &room.output))
                        })
                })
            };
            assert!(sets(&fought(h.hash)), "{rel} never hears {}", h.hash);
            assert!(
                sets(&known_flag(h.check)),
                "{rel} never marks {} known",
                h.check
            );
        }
    }

    /// The room sets a check's known Bool, so the seed has to declare it:
    /// every enemy its room takes away is a check the tracker can know.
    #[test]
    fn every_room_cleared_enemy_is_known_able() {
        let Some(romfs) = dev_dump() else { return };
        let declared = picked::known_flags(&foes_of(&romfs), Links::apart());
        let gone = (holders(&romfs).into_iter()).filter(|h| h.cleared.is_some());
        for h in gone {
            assert!(
                declared.contains(&known_flag(h.check)),
                "{} goes for good, but no known Bool is declared for {}",
                h.hash,
                h.check
            );
        }
    }

    /// Big Octo's last scene ends him by request, which now drops his item
    /// as running out of life does.
    #[test]
    fn big_octo_drops_as_his_scene_ends_him() {
        let Some(romfs) = dev_dump() else { return };
        let dir = scratch::dir("zootr-octo-drops");
        let mut builder = ModBuilder::new(&romfs, &dir).unwrap();
        let drops = |builder: &ModBuilder| {
            let doc = BymlDoc::parse(&builder.read(&octo_deaths()).unwrap()).unwrap();
            let cells = &doc.root.as_map().unwrap()[field::CELL_LIST.get()];
            let asked = &cells.as_map().unwrap()[field::AI_DATA.get()];
            asked
                .as_map()
                .unwrap()
                .get(field::IS_DROP_ITEM.get())
                .cloned()
        };
        assert_eq!(drops(&builder), None);
        octo_drops(&mut builder).unwrap();
        assert_eq!(drops(&builder), Some(Byml::Bool(true)));
    }

    /// `check` dealt `item`: its map, the hook's spots in it, and its
    /// BoolExps.
    fn dealt(check: Check, item: &ItemName) -> (Byml, Vec<zootr_hook::Spot>, Vec<String>) {
        let romfs = dev_dump().unwrap();
        let gd = GameData::load(&romfs).unwrap();
        let mut checks = foes_of(&romfs);
        checks.retain(|c| c.hash == check.hash());
        let drops = HashMap::from([(check.hash(), Dropped::from(item))]);
        let (lines, links) = (Lines::climbing(), Links::apart());
        let holders = picked::holders(&checks, &drops, links);
        let none = HashMap::new();
        let steps = Steps::new(&checks, &drops, lines, &holders, &gd, &none, links).unwrap();
        let mut root = (checks::load_banc(&romfs, &checks[0].file).unwrap()).root;
        picked::place(&mut root, &holders).unwrap();
        steps.place(&mut root).unwrap();
        let fields: Vec<String> = (moved(&checks, &drops, lines, links).iter())
            .filter(|m| !steps.chained.iter().any(|(_, a)| *a == m.actor))
            .map(|m| format!("{}.{DYNAMIC}.{}={}", m.hash, checks::DROP_ACTOR, m.actor))
            .collect();
        checks::set_fields(&mut root, &fields).unwrap();
        assert!(lay(&mut root, &holders).unwrap());
        let map = MapName::of("FakeHill_Child");
        let mut spots = picked::spots(&map, &root, &holders, &[]).unwrap();
        picked::chain(&mut spots, &chained(&holders, &steps.chained));
        let exps = exps(&holders).into_iter().map(|(name, _)| name);
        (
            root,
            spots,
            exps.chain(steps.exps.into_iter().map(|e| e.0)).collect(),
        )
    }

    /// The Hall of Fallen Foes counts a marked copy beaten as its enemy.
    #[test]
    fn a_marked_copy_counts_as_its_enemy() {
        let Some(romfs) = dev_dump() else { return };
        let pieces = MINI_BOSSES.checks(&romfs).unwrap();
        let kinds = kinds(&pieces, &EnemyMap::new());
        let gd = GameData::edited(&romfs, |root| count(root, &kinds)).unwrap();
        let members: HashMap<u32, u32> = gd.members(BEATEN).unwrap().into_iter().collect();
        let mut seen = 0;
        for foe in kinds {
            let own = members[&murmur3(foe)];
            assert_eq!(members[&murmur3(marked(foe).unwrap())], own, "{foe}");
            let beaten = gd.exp_inputs(murmur3(format!("HaveDefeatedEnemy_{foe}")));
            assert_eq!(beaten, [own], "{foe}");
            seen += 1;
        }
        assert_eq!(seen, 8);
    }

    fn at(root: &Byml, hash: u64) -> Byml {
        let actors = checks::actors(root).unwrap();
        let mut found = actors.iter().filter(|a| hash_of(a) == Some(hash));
        let a = found.next().unwrap().clone();
        assert!(found.next().is_none(), "{hash} placed twice");
        a
    }

    #[test]
    fn a_beaten_enemys_item_lies_in_its_place() {
        if dev_dump().is_none() {
            return;
        }
        let check = Check::WaterTemple3FDarkLink;
        let (root, spots, exps) = dealt(check, item::OBJ_RUPEE_PURPLE);
        let (foe, lying) = (at(&root, check.hash()), at(&root, lain(check.hash())));
        let kind = |a: &Byml| checks::str_field(a, checks::GYAML).unwrap().to_owned();
        assert_eq!(
            kind(&foe),
            marks::foes::marked(crate::known::actor::ENEMY_MIDDLE_BOSS_DARK_LINK).unwrap()
        );
        assert_eq!(kind(&lying), item::OBJ_RUPEE_PURPLE.get());
        assert_eq!(
            checks::vec3(&foe, TRANSLATE),
            checks::vec3(&lying, TRANSLATE)
        );
        let gate = presence_of(&lying).unwrap();
        assert_eq!((gate.flag, gate.negated), (lies(check.hash()), false));
        assert_eq!(exps, [lies(check.hash())], "the enemy itself takes no gate");
        let flag = murmur3(picked_flag(check.hash()));
        assert_eq!(spots.len(), 2);
        assert!(spots.iter().all(|s| s.flag == flag));
        // His room marks the check known at the kill. Link coming near the
        // spot his item will lie in doesn't, as it isn't there yet.
        let known = |of: u64| spots.iter().find(|s| s.placed == of).map(|s| s.known != 0);
        assert_eq!(known(check.hash()), Some(true));
        assert_eq!(known(lain(check.hash())), Some(false));
    }

    /// The Longshot, when Link has the Hookshot already: the first step's
    /// drop goes stale and leaves the next, from the enemy and from the
    /// item lying in its place alike.
    #[test]
    fn a_stepped_item_swaps_where_it_lies_too() {
        if dev_dump().is_none() {
            return;
        }
        let check = Check::BotWB2DeadHand;
        let (_, spots, _) = dealt(check, item::HOOKSHOT);
        let of = |placed: u64| (spots.iter().filter(move |s| s.placed == placed)).map(|s| s.name);
        let dropped: Vec<u16> = of(check.hash()).collect();
        assert_eq!(dropped.len(), 2);
        assert_eq!(of(lain(check.hash())).collect::<Vec<_>>(), dropped);
    }
}
