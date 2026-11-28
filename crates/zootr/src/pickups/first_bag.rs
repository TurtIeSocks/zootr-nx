//! A chest opening on the Small Bomb Bag, while Link has never had it, puts
//! the bag and 20 bombs from the chest's own AI, before its get event runs:
//! the module the chest graph hands its `ContentName`. A chest's level copy
//! (`chest_levels.rs`) then asks the pouch, finds the Small, and gives the
//! Medium: Small and Medium at once, and a get window without the model.
//! The copy already gives the level Link needs, so the seed points that
//! branch at its do-nothing leaf. The module's other branches (the Bullet
//! Bag with the Slingshot, the Quiver with the Bow, the Stick and Nut Bags)
//! stay.
//!
//! ```text
//! on a chest's open, by its ContentName
//!   the Small Bomb Bag: if Link has never had it
//!     put the Small Bomb Bag, then 20 bombs      <- now does nothing
//! ```

use anyhow::{Context, Result, ensure};
use ounce_formats::ainb::{File, Graph, NodeKind};
use roead::sarc::Sarc;

use crate::known::{field, flow, item};

/// The property naming a module's input.
const NAME: &str = "Name";

/// The path in the shared AI pack of the module that puts a chest's first
/// bags, found as the one graph taking a `ContentName` that puts the Small
/// Bomb Bag.
pub fn graph(pack: &Sarc) -> Result<String> {
    let found: Vec<String> = (pack.files())
        .filter_map(|f| Some((f.name()?.to_owned(), f.data())))
        .filter(|(name, _)| name.ends_with(".ainb"))
        .filter(|(_, data)| Graph::parse(data).is_ok_and(|g| takes_content(&g) && put(&g).is_ok()))
        .map(|(name, _)| name)
        .collect();
    ensure!(
        found.len() == 1,
        "{} chest bag modules, not one",
        found.len()
    );
    Ok(found[0].clone())
}

/// `module` with its Small Bomb Bag branch doing nothing.
pub fn unbagged(module: &[u8]) -> Result<Vec<u8>> {
    let g = Graph::parse(module)?;
    let mut f = File::parse(module)?;
    let parent_of = |f: &File, child: usize| -> Result<usize> {
        let runs =
            |n: &usize| (f.children(*n)).is_ok_and(|c| c.iter().any(|(_, k)| *k as usize == child));
        let parents: Vec<usize> = (0..f.node_count()).filter(runs).collect();
        ensure!(
            parents.len() == 1,
            "#{child} has {} parents, not one",
            parents.len()
        );
        Ok(parents[0])
    };
    // The put and the bombs after it run in one sequence, which the
    // selector on the bag's `IsGet` runs when it's false.
    let sequence = parent_of(&f, put(&g)?)?;
    let selector = parent_of(&f, sequence)?;
    let nothing = field::ONESHOT_DO_NOTHING.get();
    let leaf = (f.children(selector)?.iter())
        .map(|(_, k)| *k as usize)
        .find(|&k| g.nodes[k].name == nothing)
        .context("the bag's selector has no do-nothing leaf")?;
    f.repoint_child(selector, sequence, leaf)?;
    f.to_bytes()
}

/// Whether `g` is a module taking a `ContentName`.
fn takes_content(g: &Graph) -> bool {
    let content = flow::CONTENT_NAME.get();
    (g.nodes.iter()).any(|n| n.kind == NodeKind::ModuleInput && n.str(NAME) == Some(content))
}

/// The node that puts the Small Bomb Bag.
fn put(g: &Graph) -> Result<usize> {
    let class = field::ONE_SHOT_ADD_OR_REMOVE_POUCH_CONTENT.get();
    let bag = format!("/{}.", item::BOMB_BAG_SMALL.get());
    let puts: Vec<usize> = (g.nodes.iter().enumerate())
        .filter(|(_, n)| n.name == class)
        .filter(|(_, n)| n.str(field::ACTOR.get()).is_some_and(|a| a.contains(&bag)))
        .map(|(i, _)| i)
        .collect();
    ensure!(
        puts.len() == 1,
        "{} Small Bomb Bag puts, not one",
        puts.len()
    );
    Ok(puts[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::pickups::GLOBAL_AI;
    use ounce_formats::ainb::check;

    #[test]
    fn nothing_runs_the_bomb_bag_put_but_the_other_bags_still_go_in() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let data = romfs.read(GLOBAL_AI).unwrap();
        let pack = Sarc::new(&data).unwrap();
        let vanilla = pack.get_data(&graph(&pack).unwrap()).unwrap();
        let bytes = unbagged(vanilla).unwrap();
        check(&bytes).unwrap();
        let f = File::parse(&bytes).unwrap();
        let g = Graph::parse(&bytes).unwrap();
        // Walk from the nodes nothing runs in the vanilla module.
        let old = File::parse(vanilla).unwrap();
        let reached = {
            let mut seen = vec![false; f.node_count()];
            let runs = |p: usize, n: usize| {
                old.children(p)
                    .unwrap()
                    .iter()
                    .any(|(_, k)| *k as usize == n)
            };
            let roots =
                (0..old.node_count()).filter(|&n| !(0..old.node_count()).any(|p| runs(p, n)));
            let mut todo: Vec<usize> = roots.collect();
            while let Some(n) = todo.pop() {
                if !std::mem::replace(&mut seen[n], true) {
                    todo.extend(f.children(n).unwrap().iter().map(|(_, k)| *k as usize));
                }
            }
            seen
        };
        let class = field::ONE_SHOT_ADD_OR_REMOVE_POUCH_CONTENT.get();
        let bag = format!("/{}.", item::BOMB_BAG_SMALL.get());
        let bomb = format!("/{}.", item::BOMB.get());
        let puts: Vec<(String, bool)> = (g.nodes.iter().enumerate())
            .filter(|(_, n)| n.name == class)
            .map(|(i, n)| (n.str(field::ACTOR.get()).unwrap().to_owned(), reached[i]))
            .collect();
        assert!(puts.len() > 2, "{puts:?}");
        for (actor, runs) in &puts {
            let ours = actor.contains(&bag) || actor.contains(&bomb);
            assert_eq!(*runs, !ours, "{actor}");
        }
    }
}
