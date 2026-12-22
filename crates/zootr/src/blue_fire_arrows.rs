//! Blue Fire Arrows: an ice arrow melts the red ice it hits, as blue fire
//! does. King Zora's ice is red ice too.
//!
//! An attack can carry a name, and a graph can ask whether the actor was hit
//! by an attack of that name: the game's lift rocks know each other so. The
//! arrow's attacks, one per element, are all nameless. The seed names the
//! ice one, and the red ice's graph asks for it wherever no blue fire came:
//!
//! ```text
//! if blue fire came and meant this ice: mark the spot, melt
//! else (now: if an ice arrow hit: melt)
//! ```
//!
//! What a melt does (its flags, its effect, the ice gone for good) is the
//! game's own branch either way. Only the spot is left out: it's where the
//! flame stood, which an arrow doesn't send.

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, Value};
use ounce_formats::{Byml, BymlDoc, BymlMap, ModBuilder, Romfs, murmur3, pack_file};
use roead::sarc::Sarc;

use crate::known::{Name, actor, field};

/// The name the ice arrow's attack takes. Nothing in the game asks for it.
const ATTACK: &str = "Rando_IceArrow";
/// The element an ice arrow's attack carries.
const ELEMENT: &str = "Frozen";

/// Every red ice with a graph, one graph between them. `A_03`, the frozen
/// Zora shop's, has none and never melts: it leaves with its map.
const ICE: [&Name; 7] = [
    actor::OBJ_RED_ICE_A_01,
    actor::OBJ_RED_ICE_A_02,
    actor::OBJ_RED_ICE_A_04,
    actor::OBJ_RED_ICE_A_06,
    actor::OBJ_RED_ICE_A_07,
    actor::OBJ_RED_ICE_A_08,
    actor::OBJ_RED_ICE_A_09,
];

/// The arrow's attacks in its pack.
fn attacks() -> String {
    format!(
        "GameBalance/AttackParam/{}.game__gamebalance__AttackParam.bgyml",
        actor::NORMAL_ARROW
    )
}

fn graph(name: &Name) -> String {
    format!("AI/{name}.root.ainb")
}

/// Writes the arrow's pack with its ice attack named, and each red ice's
/// with the branch that answers to it.
pub fn write(romfs: &Romfs, builder: &mut ModBuilder) -> Result<()> {
    builder.edit_param(&[actor::NORMAL_ARROW], &attacks(), named)?;
    let rock = Sarc::new(romfs.read(&pack_file(actor::OBJ_LIFT_ROCK_A_01))?)?;
    let asks = rock.get_data(&graph(field::OBJ_LIFT_ROCK));
    let asks = File::parse(asks.context("no lift rock graph")?)?;
    builder.edit_param(&ICE.map(|i| &**i), &graph(actor::OBJ_RED_ICE_A_01), |ice| {
        melted(ice, &asks)
    })
}

/// The arrow's attacks with the ice one named [`ATTACK`].
fn named(param: &[u8]) -> Result<Vec<u8>> {
    let mut doc = BymlDoc::parse(param)?;
    let all = doc.root.as_mut_map()?.get_mut(field::ATTACK_PARAMS.get());
    let mut ice = (all.context("no attacks")?.as_mut_array()?.iter_mut())
        .filter_map(|a| a.as_mut_map().ok())
        .filter(|a| freezes(a));
    let (Some(attack), None) = (ice.next(), ice.next()) else {
        anyhow::bail!("not one ice attack on the arrow");
    };
    let (name, hash) = (field::ATTACK_IDENTIFIER, field::ATTACK_IDENTIFIER_HASH);
    attack.insert(name.get().into(), Byml::String(ATTACK.into()));
    attack.insert(hash.get().into(), Byml::U32(murmur3(ATTACK.as_bytes())));
    Ok(doc.to_binary())
}

fn freezes(attack: &BymlMap) -> bool {
    let elements = attack.get(field::DAMAGE_ELEMENTS.get());
    let elements = elements.and_then(|e| e.as_array().ok()).unwrap_or(&[]);
    (elements.iter()).any(|e| e.as_int::<u32>().ok() == Some(murmur3(ELEMENT.as_bytes())))
}

/// The red ice's graph with an ice arrow's melt where it did nothing for
/// want of blue fire. `asks` holds the question a graph asks of an attack.
fn melted(ice: &[u8], asks: &File) -> Result<Vec<u8>> {
    let vanilla = File::parse(ice)?;
    let mut f = vanilla.clone();
    let spot = (vanilla.find(field::ONE_SHOT_SET_REPRESENTATIVE_BONE_WORLD_POS))
        .context("no melt in the red ice graph")?;
    // Up from the spot: the melt, whether the fire meant this ice, whether
    // any came.
    let count = Graph::parse(ice)?.nodes.len();
    let parent = |node| parent(&vanilla, count, node);
    let melt = parent(spot)?;
    let came = parent(parent(melt)?)?;
    let nothing = child(&vanilla, came, "False")?;

    let question = field::QUERY_SENSOR_HIT_IS_HIT_ATTACK_IDENTIFIER;
    let node = asks.find(question).context("no attack question")?;
    let hit = f.copy_node(asks, node)?;
    let name = Value::String(ATTACK.into());
    f.set_input(hit, field::ATTACK_IDENTIFIER, &name)?;
    let spotless = f.copy_bare(&vanilla, melt)?;
    for (plug, part) in vanilla.children(melt)? {
        let part = usize::try_from(part)?;
        if part != spot {
            f.add_child(spotless, &plug, part)?;
        }
    }
    let arrow = f.copy_node(&vanilla, came)?;
    f.link(arrow, "Input", hit, "Bool")?;
    f.set_child(arrow, "True", spotless)?;
    f.set_child(arrow, "False", nothing)?;
    f.set_child(came, "False", arrow)?;
    f.to_bytes()
}

/// The one node of `f`'s `count` that `node` hangs under.
fn parent(f: &File, count: usize, node: usize) -> Result<usize> {
    let mut above = Vec::new();
    for p in 0..count {
        if f.children(p)?.iter().any(|(_, c)| *c == node as i32) {
            above.push(p);
        }
    }
    ensure!(above.len() == 1, "#{node} hangs under {above:?}");
    Ok(above[0])
}

/// `node`'s child on `plug`.
fn child(f: &File, node: usize, plug: &str) -> Result<usize> {
    let children = f.children(node)?;
    let on = children.iter().find(|(p, _)| p == plug);
    let (_, c) = on.with_context(|| format!("#{node} has no {plug} child"))?;
    Ok(usize::try_from(*c)?)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use oot_api::Ability;

    use super::*;
    use crate::game::dev_dump;
    use crate::known::item;
    use crate::rules::{Book, Ctx, Have};
    use crate::settings::{NewGame, Setting};
    use crate::world::Era;
    use ounce_formats::ainb::{Node, check};

    /// The ice graph before and after, and the rock's it borrows from.
    fn graphs(romfs: &Romfs) -> (Vec<u8>, Vec<u8>) {
        let pack = |name: &Name| Sarc::new(romfs.read(&pack_file(name)).unwrap()).unwrap();
        let rock = pack(actor::OBJ_LIFT_ROCK_A_01);
        let asks = rock.get_data(&graph(field::OBJ_LIFT_ROCK)).unwrap();
        let ice = pack(actor::OBJ_RED_ICE_A_01);
        let ice = ice.get_data(&graph(actor::OBJ_RED_ICE_A_01)).unwrap();
        let now = melted(ice, &File::parse(asks).unwrap()).unwrap();
        (ice.to_vec(), now)
    }

    #[test]
    fn an_ice_arrow_runs_the_melt_blue_fire_runs_but_for_its_spot() {
        let Some(romfs) = dev_dump() else { return };
        let (was, now) = graphs(&romfs);
        check(&now).unwrap();
        let (old, f) = (File::parse(&was).unwrap(), File::parse(&now).unwrap());
        let (g, count) = (
            Graph::parse(&now).unwrap(),
            Graph::parse(&was).unwrap().nodes.len(),
        );
        let spot = f
            .find(field::ONE_SHOT_SET_REPRESENTATIVE_BONE_WORLD_POS)
            .unwrap();
        let melt = parent(&old, count, spot).unwrap();
        let came = parent(&old, count, parent(&old, count, melt).unwrap()).unwrap();
        // Blue fire's own side is as it was.
        assert_eq!(
            child(&f, came, "True").unwrap(),
            child(&old, came, "True").unwrap()
        );
        assert_eq!(f.children(melt).unwrap(), old.children(melt).unwrap());
        // No blue fire: the arrow's question, which names its attack.
        let arrow = child(&f, came, "False").unwrap();
        let [link] = &g.nodes[arrow].input("Input").unwrap().sources[..] else {
            panic!("the arrow's branch reads one answer");
        };
        let question: &Node = &g.nodes[link.node];
        assert_eq!(question.str(field::ATTACK_IDENTIFIER), Some(ATTACK));
        assert_eq!(
            child(&f, arrow, "False").unwrap(),
            child(&old, came, "False").unwrap(),
            "no arrow: nothing, as in vanilla"
        );
        let parts = |f: &File, n| -> Vec<i32> {
            f.children(n).unwrap().into_iter().map(|(_, c)| c).collect()
        };
        let mut melts = parts(&old, melt);
        melts.retain(|&c| c != spot as i32);
        assert_eq!(parts(&f, child(&f, arrow, "True").unwrap()), melts);
    }

    #[test]
    fn only_the_ice_attack_takes_the_name() {
        let Some(romfs) = dev_dump() else { return };
        let pack = Sarc::new(romfs.read(&pack_file(actor::NORMAL_ARROW)).unwrap()).unwrap();
        let bytes = named(pack.get_data(&attacks()).unwrap()).unwrap();
        let doc = BymlDoc::parse(&bytes).unwrap();
        let root = doc.root.as_map().unwrap();
        let all = root[field::ATTACK_PARAMS.get()].as_array().unwrap();
        let names: Vec<_> = (all.iter())
            .map(|a| a.as_map().unwrap())
            .map(|a| {
                let name = a[field::ATTACK_IDENTIFIER.get()].as_string().unwrap();
                (freezes(a), name.to_string())
            })
            .collect();
        assert_eq!(names.len(), 4, "plain, fire, ice and light");
        for (ice, name) in names {
            assert_eq!(name, if ice { ATTACK } else { "" });
        }
    }

    /// Every red ice with a graph is edited: one left out would stand in an
    /// ice arrow's way while logic counts on it.
    #[test]
    fn every_red_ice_with_a_graph_takes_the_branch() {
        let Some(romfs) = dev_dump() else { return };
        let dir = romfs.root().join("Pack/Actor");
        let stem = actor::OBJ_RED_ICE_A_01.strip_suffix("01").unwrap();
        let mut melts: Vec<String> = (1..100)
            .map(|n| format!("{stem}{n:02}"))
            .filter(|name| dir.join(format!("{name}.pack.zs")).exists())
            .filter(|name| {
                let pack = Sarc::new(romfs.read(&pack_file(name)).unwrap()).unwrap();
                pack.get_data(&graph(actor::OBJ_RED_ICE_A_01)).is_some()
            })
            .collect();
        melts.sort();
        assert_eq!(melts, ICE.map(|i| i.to_string()));
    }

    /// The logic word: with the setting on, an ice arrow shot from a bow
    /// with magic stands for blue fire beside a bottle. Off, only the bottle
    /// does. The bow's age is the arrow's, so no rule names one here.
    #[test]
    fn an_ice_arrow_is_a_blue_fire_source_only_with_the_setting_on() {
        needs_names!();
        let book = Book::load().unwrap();
        let at = |on: &[Setting]| {
            // With the meter shuffled, the arrows alone bring no magic.
            let mut on: BTreeSet<String> = on.iter().map(|s| s.to_string()).collect();
            on.insert("shuffle-magic-meter=on".into());
            let ctx = Ctx::new(&NewGame {
                on,
                ..Default::default()
            });
            book.resolve(Ability::BlueFire, &ctx).unwrap()
        };
        let have = |items: &[&Name]| {
            let mut have = Have::default();
            items.iter().for_each(|i| have.add(i));
            have
        };
        let (with, vanilla) = (at(&[Setting::BlueFireArrows]), at(&[]));
        let (ice, bow, magic) = (item::ARROW_ICE, item::RANGE_BOW, crate::magic::meter::METER);
        let (arrows, bottle) = (
            have(&[ice, bow, magic]),
            have(&[actor::ITEM_BOTTLE_BLUE_FIRE]),
        );
        assert!(with.met(&arrows, Era::Adult));
        assert!(!vanilla.met(&arrows, Era::Adult), "off is vanilla");
        for era in [Era::Child, Era::Adult] {
            assert!(with.met(&bottle, era) && vanilla.met(&bottle, era));
        }
        // An arrow needs the bow that shoots it and the magic that enchants it.
        for short in [&[ice][..], &[ice, bow], &[ice, magic]] {
            assert!(!with.met(&have(short), Era::Adult), "{short:?}");
        }
        // The bow is adult's until Both Ages opens it, and then so is the arrow.
        assert!(!with.met(&arrows, Era::Child));
        assert!(at(&[Setting::BlueFireArrows, Setting::BothAgesBow]).met(&arrows, Era::Child));
    }
}
