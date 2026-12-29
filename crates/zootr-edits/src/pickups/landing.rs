//! Where a marked enemy's item lands. The game drops an enemy's at its body,
//! wherever that was: over a pit, or up on a ledge. A marked one's goes to
//! the nearest floor Link walks, set in every graph an enemy dies in: only
//! some of the game's own say where a drop falls, and only of a limp body.
//! The nav mesh covers lava too, marked for a Dodongo to keep off, so floor
//! without that mark comes first.
//! Every other enemy's stays as the game has it.
//!
//! ```text
//! place = the body
//! if there is nav mesh AROUND it, place = the nearest
//! if some of it within ASIDE has no KEPT_OFF mark, place = the nearest such
//! if the enemy's name starts with PREFIX, drop at place, else at the body
//! ```
//!
//! An Armos and a Floormaster have no such graph, and drop where they stood.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{Romfs, pack_file};
use roead::sarc::Sarc;

use super::shared;
use crate::known::{Name, actor, field};
use crate::marks::foes::PREFIX;

/// Too short for a name of the dump's.
const POS: &str = "Pos";
/// How far under the body a floor is looked for, in metres: past the tallest
/// room.
const DOWN: f32 = 100.0;
/// How far to the side, in metres: past the widest pit.
const AROUND: f32 = 30.0;

/// How far to the side floor a Dodongo may walk is looked for, in metres:
/// past the widest lava an enemy is over (12 m). The Fortress marks all its
/// own floor, and the nearest without is 15 m from its Skulltula.
const ASIDE: f32 = 14.0;
/// The mark on a nav mesh's lava, by its place in the game's list: ground a
/// Dodongo keeps off. Lava has no mark of its own.
const KEPT_OFF: i32 = 11;

/// The graphs of the shared pack a marked enemy's death runs.
pub fn graphs() -> [String; 8] {
    [
        field::BOKOBLIN_ACTION_INTERRUPTDIE_MODULE,
        field::ENEMY_BEAMOS_ROOT,
        field::ENEMY_COMMON_COMMON_RAGDOLLDIE_MODULE,
        field::GUAY_ACTION_INTERRUPTDIE_MODULE,
        field::KEESE_ACTION_INTERRUPTDIE_MODULE,
        field::LEEVER_ACTION_INTERRUPT_DIE_MODULE,
        field::LIZALFOS_ACTION_INTERRUPT_DIE_MODULE,
        field::REDEAD_ACTION_INTERRUPTDIE_MODULE,
    ]
    .map(path)
}

pub(crate) fn path(graph: &Name) -> String {
    format!("AI/{graph}.ainb")
}

/// The nodes an enemy dies in, whichever way it goes: at once, in a scene of
/// its own, or limp. The drop falls while one of them runs.
fn dies(f: &File, node: usize) -> Result<bool> {
    let ends = [
        field::EXECUTE_DEATH_SIGNAL_DEATH_PROCEDURE,
        field::ONE_SHOT_DEATH_CHANGE_DEATH_START_ANIM_PARAM,
        field::COMMON_ACTION_EXECUTE_RAGDOLL_REACTION_MODULE,
    ];
    let class = f.class(node)?;
    Ok(ends.iter().any(|end| end.get() == class))
}

/// The Dodongo's pack, whose own graph holds the lookup that skips ground.
pub fn dodongo(romfs: &Romfs) -> Result<Vec<u8>> {
    romfs.read(&pack_file(actor::ENEMY_DODONGO.get()))
}

/// The game's files the edit copies nodes from.
pub struct Donors<'a> {
    pack: &'a Sarc<'a>,
    dodongo: &'a Sarc<'a>,
    /// The limp death, which sets the drop's place each frame beside what
    /// the body does.
    limp: File,
}

impl<'a> Donors<'a> {
    pub fn new(pack: &'a Sarc<'a>, dodongo: &'a Sarc<'a>) -> Result<Self> {
        let limp = path(field::ENEMY_COMMON_COMMON_RAGDOLLDIE_MODULE);
        let limp = File::parse(pack.get_data(&limp).context("no limp death")?)?;
        Ok(Self {
            pack,
            dodongo,
            limp,
        })
    }

    /// `graph` with a marked enemy's item landing on the floor, however it
    /// dies.
    pub fn landed(&self, graph: &[u8]) -> Result<Vec<u8>> {
        let vanilla = File::parse(graph)?;
        let mut f = vanilla.clone();
        let (marked, _) = shared::starts_with(self.pack, &mut f, PREFIX)?;
        let drop = vanilla.find(field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get());
        if let Some(drop) = drop {
            let body = {
                let graph = f.graph()?;
                let from = &graph.nodes[drop].input(POS).context("a drop nowhere")?;
                ensure!(from.sources.len() == 1, "a drop with no one place");
                (from.sources[0].node, from.sources[0].output.clone())
            };
            let body = (body.0, body.1.as_str());
            let floor = self.floor(&mut f, body)?;
            let vector = field::VECTOR.get();
            let place = self.pick(&mut f, (marked, "Result"), (floor, vector), body)?;
            f.unlink(drop, POS, &Value::Vec3([0.0; 3]))?;
            f.link(drop, POS, place, vector)?;
        }
        let ends = (0..vanilla.node_count()).filter_map(|n| match dies(&vanilla, n) {
            Ok(false) => None,
            Ok(true) => Some(Ok(n)),
            Err(e) => Some(Err(e)),
        });
        let ends = ends.collect::<Result<Vec<_>>>()?;
        ensure!(drop.is_some() || !ends.is_empty(), "nothing dies here");
        if ends.is_empty() {
            return f.to_bytes();
        }
        // An enemy with no body to go limp answers with where it stands.
        let body = shared::copy(self.pack, &mut f, field::QUERY_RRC_GET_MAIN_BODY_POS.get())?;
        let floor = self.floor(&mut f, (body, field::VECTOR.get()))?;
        for end in ends {
            self.beside(&mut f, &vanilla, end, (marked, floor))?;
        }
        f.to_bytes()
    }

    /// Have a marked enemy's drop set at `floor` each frame `end` runs.
    fn beside(
        &self,
        f: &mut File,
        vanilla: &File,
        end: usize,
        (marked, floor): (usize, usize),
    ) -> Result<()> {
        let limp = &self.limp;
        let set = limp.find(field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get());
        let set = set.context("the limp death sets no place")?;
        let select = limp.parent(set)?;
        let both = limp.parent(select)?;
        let skip = limp.children(select)?;
        let skip = skip.iter().find(|(plug, _)| plug == "False");
        let skip = skip.context("a place set at all times")?.1 as usize;

        let set = f.copy_node(limp, set)?;
        f.link(set, POS, floor, field::VECTOR.get())?;
        let skip = f.copy_node(limp, skip)?;
        let select = f.copy_node(limp, select)?;
        f.link(select, "Input", marked, "Result")?;
        f.set_child(select, "True", set)?;
        f.set_child(select, "False", skip)?;
        let both = f.copy_bare(limp, both)?;
        let mut hung = false;
        for above in 0..vanilla.node_count() {
            for (_, child) in vanilla.children(above)? {
                if child as usize == end {
                    f.repoint_child(above, end, both)?;
                    hung = true;
                }
            }
        }
        ensure!(hung, "#{end} hangs under nothing");
        // First, so the place is set by the time the enemy is gone.
        f.add_child(both, "", select)?;
        f.add_child(both, "", end)
    }

    /// The nearest floor to `body`, or `body` with none near, as `Vector`.
    fn floor(&self, f: &mut File, body: (usize, &str)) -> Result<usize> {
        let mut look = |from: &Sarc, class: &Name, around: f32| -> Result<usize> {
            let floor = shared::copy(from, f, class.get())?;
            f.link(floor, field::TARGET_POS.get(), body.0, body.1)?;
            f.set_input(floor, field::RAY_DISTANCE.get(), &Value::Float(DOWN))?;
            f.set_input(floor, field::SEARCH_RADIUS.get(), &Value::Float(around))?;
            Ok(floor)
        };
        let any = look(
            self.pack,
            field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS,
            AROUND,
        )?;
        let class = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS_EXCEPT_MATERIAL;
        let safe = look(self.dodongo, class, ASIDE)?;
        f.set_input(safe, field::NAV_MESH_MATERIALS.get(), &Value::Int(KEPT_OFF))?;
        let found = field::IS_FOUND.get();
        let place = self.pick(f, (any, found), (any, POS), body)?;
        self.pick(f, (safe, found), (safe, POS), (place, field::VECTOR.get()))
    }

    /// `on` while `by` holds, else `off`, as `Vector`.
    fn pick(
        &self,
        f: &mut File,
        by: (usize, &str),
        on: (usize, &str),
        off: (usize, &str),
    ) -> Result<usize> {
        let class = field::QUERY_SELECT_VECTOR3F_BY_BOOL;
        let pick = shared::copy(self.pack, f, class.get())?;
        f.link(pick, field::BOOL.get(), by.0, by.1)?;
        f.link(pick, "A", on.0, on.1)?;
        f.link(pick, "B", off.0, off.1)?;
        Ok(pick)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use ounce_formats::ainb::{Graph, check};

    use super::*;
    use crate::game::dev_dump;
    use crate::known::GLOBAL_AI;

    /// Only a marked enemy's item lands on the floor once `was` is `landed`,
    /// from every node it dies in.
    pub(crate) fn lands(was: &[u8], landed: &[u8], name: &str) {
        check(landed).unwrap();
        let (vanilla, f) = (File::parse(was).unwrap(), File::parse(landed).unwrap());
        let g = Graph::parse(landed).unwrap();
        let from = |n: usize, input: &str| {
            let s = &g.nodes[n].input(input).unwrap().sources;
            assert_eq!(s.len(), 1, "{name}: {input}");
            (s[0].node, s[0].output.clone())
        };
        let class = |n: usize| g.nodes[n].name.as_str();
        let by_name = |n: usize, input: &str| {
            let (starts, _) = from(n, input);
            assert_eq!(class(starts), field::QUERY_GENERIC_STRING_STARTS_WITH.get());
            assert_eq!(g.nodes[starts].str("Token"), Some(PREFIX));
        };
        // The nearest safe floor, else the nearest of any, else the body.
        let floor = |by_safe: usize| {
            let (by_any, _) = from(by_safe, "B");
            let body = from(by_any, "B");
            let any = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS;
            let safe = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS_EXCEPT_MATERIAL;
            for (pick, looks, around) in [(by_safe, safe, ASIDE), (by_any, any, AROUND)] {
                let floor = from(pick, "A").0;
                assert_eq!(from(pick, field::BOOL.get()).0, floor);
                assert_eq!(class(floor), looks.get());
                assert_eq!(from(floor, field::TARGET_POS.get()), body);
                let value = |name: &Name| g.nodes[floor].value(name.get());
                assert_eq!(value(field::SEARCH_RADIUS), Some(&Value::Float(around)));
                let skips = (pick == by_safe).then_some(&Value::Int(KEPT_OFF));
                assert_eq!(value(field::NAV_MESH_MATERIALS), skips);
            }
            body
        };
        let sets = |f: &File, n: usize| {
            f.class(n).unwrap() == field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get()
        };

        let old = Graph::parse(was).unwrap();
        for drop in (0..vanilla.node_count()).filter(|n| sets(&vanilla, *n)) {
            let was = &old.nodes[drop].input(POS).unwrap().sources[0];
            let (pick, _) = from(drop, POS);
            by_name(pick, field::BOOL.get());
            let body = (was.node, was.output.clone());
            assert_eq!(from(pick, "B"), body);
            assert_eq!(floor(from(pick, "A").0), body);
        }
        for end in (0..vanilla.node_count()).filter(|n| dies(&vanilla, *n).unwrap()) {
            let both = f.parent(end).unwrap();
            let under = f.children(both).unwrap();
            let [(_, select), (_, last)] = under[..] else {
                panic!("{name}: {under:?}");
            };
            assert_eq!(last as usize, end);
            by_name(select as usize, "Input");
            let set = f.children(select as usize).unwrap()[0].clone();
            assert_eq!(set.0, "True");
            assert!(sets(&f, set.1 as usize));
            let body = floor(from(set.1 as usize, POS).0).0;
            assert_eq!(class(body), field::QUERY_RRC_GET_MAIN_BODY_POS.get());
        }
    }

    #[test]
    fn only_a_marked_enemys_item_lands_on_the_floor() {
        let Some(romfs) = dev_dump() else { return };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let pack = Sarc::new(&data).unwrap();
        let dodongo = dodongo(&romfs).unwrap();
        let dodongo = Sarc::new(&dodongo).unwrap();
        let donors = Donors::new(&pack, &dodongo).unwrap();
        for graph in graphs() {
            let was = pack.get_data(&graph).unwrap();
            lands(was, &donors.landed(was).unwrap(), &graph);
        }
    }
}
