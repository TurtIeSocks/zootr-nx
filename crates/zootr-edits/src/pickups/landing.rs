//! Where a marked enemy's item lands. The game drops an enemy's at its body,
//! wherever that was: over a pit, or up on a ledge. A marked one's goes to
//! the nearest floor Link walks, set in every graph an enemy dies in: only
//! some of the game's own say where a drop falls, and only of a limp body.
//! The nav mesh covers lava too, so that ground is skipped.
//! Every other enemy's stays as the game has it.
//!
//! ```text
//! place = the body
//! if there is nav mesh AROUND it, place = the nearest
//! if some AROUND what is under it isn't lava, place = the nearest to that
//! place = INWARD further from the body, on the mesh nearest there
//! if the enemy's name starts with PREFIX, drop at place, else at the body
//! ```
//!
//! A Beamos's body is its head, which the blast throws off, into a pit if it
//! stood by one. Its item goes by where it stood, to a floor CLOSE by, or
//! stays there. One placed out of reach goes as the rest.
//!
//! An Armos and a Floormaster have no such graph, and drop where they stood.
//! A Parasitic Tentacle's body answers with the world's origin, so its item
//! goes by where the Tentacle hangs.

use anyhow::{Context, Result, ensure};
use ounce_formats::Ground;
use ounce_formats::ainb::{File, Value};
use ounce_romfs::{Romfs, pack_file};
use roead::sarc::Sarc;

use super::shared;
use crate::known::{Name, actor, field};
use crate::marks::foes::{PREFIX, marked};

/// Too short for a name of the dump's.
const POS: &str = "Pos";
/// How far from the body a floor is looked for, in metres.
#[derive(Clone, Copy)]
struct Reach {
    down: f32,
    around: f32,
}

/// Past the tallest room, and past the widest pit.
const FAR: Reach = Reach {
    down: 100.0,
    around: 30.0,
};
/// Past the spot a Beamos stood on, where a chest can come up, and short of
/// the next pillar.
const CLOSE: Reach = Reach {
    down: 3.0,
    around: 3.0,
};

/// How far over it the look down starts, in metres: a Bubble lies up to a
/// metre under its lava, and a look from there misses the lava's own floor.
const OVER: f32 = 1.5;
/// How far in from the mesh's edge, in metres: the mesh reaches past the
/// floor's own edge, and the nearest spot to a body off it is on that edge.
/// Further is past the far side of the narrowest ledges.
const INWARD: f32 = 0.5;
/// How far under a Parasitic Tentacle's root its item is dropped from, in
/// metres: the root is inside the ceiling, 24 m over the floor.
const HANGS: f32 = 20.0;
/// The ground it skips.
const LAVA: Ground = Ground::Damage;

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

fn beamos() -> String {
    path(field::ENEMY_BEAMOS_ROOT)
}

/// How the names of the marked Parasitic Tentacles begin, whatever their
/// color.
fn tentacles() -> Result<String> {
    let [red, blue] = [actor::ENEMY_TENTACLE_RED, actor::ENEMY_TENTACLE_BLUE]
        .map(|a| marked(a).context("no marked Tentacle"));
    let (red, blue) = (red?, blue?);
    let same = red.bytes().zip(blue.bytes()).take_while(|(a, b)| a == b);
    Ok(red[..same.count()].to_owned())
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

    /// `old`, the graph at `path`, with a marked enemy's item landing on the
    /// floor, however it dies.
    pub fn landed(&self, path: &str, old: &[u8]) -> Result<Vec<u8>> {
        let vanilla = File::parse(old)?;
        let mut f = vanilla.clone();
        let (by_name, _) = shared::starts_with(self.pack, &mut f, PREFIX)?;
        let drop = vanilla.find(field::ONE_SHOT_DROP_SET_FORCE_DROP_POS.get());
        if let Some(drop) = drop {
            let body = {
                let graph = f.graph()?;
                let from = &graph.nodes[drop].input(POS).context("a drop nowhere")?;
                ensure!(from.sources.len() == 1, "a drop with no one place");
                (from.sources[0].node, from.sources[0].output.clone())
            };
            let body = (body.0, body.1.as_str());
            let vector = field::VECTOR.get();
            let mut floor = self.floor(&mut f, body, FAR)?;
            if path == beamos() {
                let high = marked(actor::ENEMY_BEAMOS_FOR_HIGH_PLACE).context("no high Beamos")?;
                let (high, _) = shared::starts_with(self.pack, &mut f, &high)?;
                let stood = shared::copy(self.pack, &mut f, field::QUERY_ACTOR_GET_POSITION.get())?;
                let close = self.floor(&mut f, (stood, field::POSITION.get()), CLOSE)?;
                floor = self.pick(&mut f, (high, "Result"), (floor, vector), (close, vector))?;
            }
            let place = self.pick(&mut f, (by_name, "Result"), (floor, vector), body)?;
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
        let body = self.body(&mut f)?;
        let floor = self.floor(&mut f, (body, field::VECTOR.get()), FAR)?;
        for end in ends {
            self.beside(&mut f, &vanilla, end, (by_name, floor))?;
        }
        f.to_bytes()
    }

    /// Where the dying enemy is, as `Vector`. One with no body to go limp
    /// answers with where it stands, but for a Tentacle.
    fn body(&self, f: &mut File) -> Result<usize> {
        let limp = shared::copy(self.pack, f, field::QUERY_RRC_GET_MAIN_BODY_POS.get())?;
        let stands = shared::copy(self.pack, f, field::QUERY_ACTOR_GET_POSITION.get())?;
        let hangs = shared::copy(self.pack, f, field::QUERY_MATH_ADD_VECTOR3F.get())?;
        f.link(hangs, field::INPUT_A.get(), stands, field::POSITION.get())?;
        f.set_value(hangs, field::INPUT_B.get(), Value::Vec3([0.0, -HANGS, 0.0]))?;
        let (tentacle, _) = shared::starts_with(self.pack, f, &tentacles()?)?;
        let limp = (limp, field::VECTOR.get());
        self.pick(f, (tentacle, "Result"), (hangs, "Result"), limp)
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

    /// The floor nearest `body`, or `body` with none near, as `Vector`.
    fn floor(&self, f: &mut File, body: (usize, &str), reach: Reach) -> Result<usize> {
        let (found, vector) = (field::IS_FOUND.get(), field::VECTOR.get());
        let class = field::QUERY_GET_CLOSEST_NAV_MESH_POINT;
        let near = shared::copy(self.pack, f, class.get())?;
        f.link(near, POS, body.0, body.1)?;
        f.set_value(near, field::RADIUS_2.get(), reach.around)?;
        let on = (near, field::OUT_POS.get());
        let place = self.pick(f, (near, field::IS_FOUND_2.get()), on, body)?;
        let under = self.under(f, body, reach)?;
        let place = self.pick(f, (under, found), (under, POS), (place, vector))?;

        let class = field::QUERY_MATH_CALC_DIR_AND_DIST_TO_TARGET;
        let away = shared::copy(self.pack, f, class.get())?;
        f.link(away, field::START_POSITION.get(), body.0, body.1)?;
        f.link(away, field::TARGET_POSITION.get(), place, vector)?;
        f.set_value(away, field::CALC_ON_XZ_PLANE.get(), true)?;
        f.set_value(away, field::OUTPUT_ONLY_ON_ENTER.get(), false)?;
        let class = field::QUERY_MATH_MUL_F32_AND_VECTOR3F;
        let step = shared::copy(self.pack, f, class.get())?;
        f.link(step, vector, away, field::TARGET_DIRECTION.get())?;
        f.set_value(step, "F32", INWARD)?;
        let inside = shared::copy(self.pack, f, field::QUERY_MATH_ADD_VECTOR3F.get())?;
        f.link(inside, field::INPUT_A.get(), place, vector)?;
        f.link(inside, field::INPUT_B.get(), step, vector)?;
        let inside = self.under(f, (inside, "Result"), reach)?;
        self.pick(f, (inside, found), (inside, POS), (place, vector))
    }

    /// A lookup of the floor nearest what is under `at`, but for lava.
    fn under(&self, f: &mut File, at: (usize, &str), reach: Reach) -> Result<usize> {
        let over = shared::copy(self.pack, f, field::QUERY_MATH_ADD_VECTOR3F.get())?;
        f.link(over, field::INPUT_A.get(), at.0, at.1)?;
        f.set_value(over, field::INPUT_B.get(), Value::Vec3([0.0, OVER, 0.0]))?;
        let class = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS_EXCEPT_MATERIAL;
        let under = shared::copy(self.dodongo, f, class.get())?;
        f.link(under, field::TARGET_POS.get(), over, "Result")?;
        f.set_value(under, field::RAY_DISTANCE.get(), reach.down)?;
        f.set_value(under, field::SEARCH_RADIUS.get(), reach.around)?;
        f.set_value(under, field::NAV_MESH_MATERIALS.get(), LAVA as i32)?;
        Ok(under)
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
    use std::collections::HashSet;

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
        let over = |floor: usize| {
            let (start, _) = from(floor, field::TARGET_POS.get());
            assert_eq!(class(start), field::QUERY_MATH_ADD_VECTOR3F.get());
            let up = g.nodes[start].value(field::INPUT_B.get());
            assert_eq!(up, Some(&Value::Vec3([0.0, OVER, 0.0])));
            from(start, field::INPUT_A.get())
        };
        let look = |pick: usize, looks: &Name| {
            let floor = from(pick, "A").0;
            assert_eq!(from(pick, field::BOOL.get()).0, floor);
            assert_eq!(class(floor), looks.get());
            floor
        };
        let value = |n: usize, name: &Name| g.nodes[n].value(name.get()).cloned();
        let under = |pick: usize, reach: Reach| {
            let under = field::QUERY_GET_NAV_MESH_POS_BY_TARGET_POS_EXCEPT_MATERIAL;
            let under = look(pick, under);
            assert_eq!(
                value(under, field::SEARCH_RADIUS),
                Some(reach.around.into())
            );
            assert_eq!(value(under, field::RAY_DISTANCE), Some(reach.down.into()));
            let skips = value(under, field::NAV_MESH_MATERIALS);
            assert_eq!(skips, Some((LAVA as i32).into()));
            over(under)
        };
        // A step in from the floor under the body, else from the closest to
        // it, else from the body.
        let floor = |inside: usize, reach: Reach| {
            let place = from(inside, "B");
            let (step, _) = under(inside, reach);
            assert_eq!(from(step, field::INPUT_A.get()), place);
            let (step, _) = from(step, field::INPUT_B.get());
            assert_eq!(g.nodes[step].value("F32"), Some(&INWARD.into()));
            let (away, _) = from(step, field::VECTOR.get());
            assert_eq!(value(away, field::CALC_ON_XZ_PLANE), Some(true.into()));
            assert_eq!(from(away, field::TARGET_POSITION.get()), place);
            let by_near = from(place.0, "B").0;
            let near = look(by_near, field::QUERY_GET_CLOSEST_NAV_MESH_POINT);
            assert_eq!(value(near, field::RADIUS_2), Some(reach.around.into()));
            let body = from(by_near, "B");
            assert_eq!(from(near, POS), body);
            assert_eq!(under(place.0, reach), body);
            assert_eq!(from(away, field::START_POSITION.get()), body);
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
            let mut far = from(pick, "A").0;
            if name == beamos() {
                let (high, _) = from(far, field::BOOL.get());
                let named = marked(actor::ENEMY_BEAMOS_FOR_HIGH_PLACE);
                assert_eq!(g.nodes[high].str("Token"), named.as_deref());
                let (stood, _) = floor(from(far, "B").0, CLOSE);
                assert_eq!(class(stood), field::QUERY_ACTOR_GET_POSITION.get());
                far = from(far, "A").0;
            }
            assert_eq!(floor(far, FAR), body);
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
            let body = floor(from(set.1 as usize, POS).0, FAR).0;
            let limp = from(body, "B").0;
            assert_eq!(class(limp), field::QUERY_RRC_GET_MAIN_BODY_POS.get());
            let (tentacle, _) = from(body, field::BOOL.get());
            assert_eq!(g.nodes[tentacle].str("Token"), Some(&*tentacles().unwrap()));
            let (hangs, _) = from(body, "A");
            let down = value(hangs, field::INPUT_B);
            assert_eq!(down, Some(Value::Vec3([0.0, -HANGS, 0.0])));
            let (stands, _) = from(hangs, field::INPUT_A.get());
            assert_eq!(class(stands), field::QUERY_ACTOR_GET_POSITION.get());
        }
    }

    #[test]
    fn the_tentacles_go_by_one_name_no_other_enemys_begins_with() {
        if dev_dump().is_none() {
            return;
        }
        let tentacles = tentacles().unwrap();
        let named = crate::pickups::foes::all().flat_map(|k| k.actors);
        let named = named.filter(|a| marked(a).is_some_and(|m| m.starts_with(&tentacles)));
        let all = [
            actor::ENEMY_TENTACLE_BLUE,
            actor::ENEMY_TENTACLE_GREEN,
            actor::ENEMY_TENTACLE_RED,
        ];
        assert_eq!(named.copied().collect::<HashSet<_>>(), HashSet::from(all));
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
            lands(was, &donors.landed(&graph, was).unwrap(), &graph);
        }
    }
}
