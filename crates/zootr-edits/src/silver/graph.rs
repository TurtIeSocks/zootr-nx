//! The silver rupee's root graph, with the markers' branch. Every pack
//! carrying the graph's path shares whichever copy loaded first, so the
//! rupee and every marker run this one graph, and it tells them apart by
//! the actor's own file name.
//!
//! ```text
//! update:
//!   name = file name of the actor
//!   if name starts with MARK
//!     if name starts with MARK01_
//!       if Int(COUNT01) < Int(NEED + name)   hide the model
//!       else                                 delete the actor
//!     else if name starts with MARK02_
//!       ...
//!   else
//!     the rupee's own update
//! ```
//!
//! A deleted marker is a rupee got to the counter that links it.

use anyhow::{Context, Result};
use ounce_formats::ainb::{File, Value};
use roead::sarc::Sarc;

use super::{MARK, NEED, count, prefix};
use crate::known::field;
use crate::pickups::shared;

/// `QueryCompareGameDataInt`'s operator for A < B.
const LESS: i32 = 4;

/// The rupee's root graph `vanilla` with the markers' branch for puzzles
/// `1..=puzzles`, its nodes copied from the shared AI pack `global`, and
/// its compares from `compares`, the one pack that has them.
pub(super) fn edited(
    global: &Sarc,
    compares: &Sarc,
    vanilla: &[u8],
    puzzles: usize,
) -> Result<Vec<u8>> {
    let vanilla = File::parse(vanilla)?;
    let (state, update) = update_of(&vanilla)?;
    let select = (0..vanilla.node_count())
        .find(|&n| reads_query(&vanilla, n))
        .context("no bool selector reading a query")?;
    let hide = field::ONE_SHOT_GAME_MODEL_CONTROLLER_SET_VISIBLE.get();
    let hide = vanilla.find(hide).context("no model hide")?;
    let dummy = field::EXECUTE_GENERIC_DUMMY_ACTION.get();
    let dummy = vanilla.find(dummy).context("no dummy action")?;

    let mut f = vanilla.clone();
    let text = |s: &str| Value::String(s.into());
    let (marked, name) = shared::starts_with(global, &mut f, MARK)?;
    let need = shared::copy(global, &mut f, field::QUERY_GENERIC_CONCAT_STRING.get())?;
    f.set_input(need, "Input0", &text(NEED))?;
    f.link(need, "Input1", name, field::ACTOR_FILE_NAME.get())?;
    f.set_input(need, "Input2", &text(""))?;

    // Built from the last puzzle back, each one's False the next puzzle.
    let mut next = f.copy_node(&vanilla, dummy)?;
    for nn in (1..=puzzles).rev() {
        let compare = shared::copy(compares, &mut f, field::QUERY_COMPARE_GAME_DATA_INT.get())?;
        f.set_input(compare, field::OPERATOR.get(), &Value::Int(LESS))?;
        f.set_input(compare, field::GAME_DATA_A.get(), &text(&count(nn)))?;
        f.set_input(compare, field::GAME_DATA_B.get(), &text(""))?;
        f.link(compare, field::GAME_DATA_B.get(), need, "Output")?;
        let waits = f.copy_node(&vanilla, select)?;
        f.link(waits, "Input", compare, "Bool")?;
        let hidden = f.copy_node(&vanilla, hide)?;
        let delete = field::ONE_SHOT_GENERIC_DELETE_THIS_ACTOR.get();
        let gone = shared::copy(global, &mut f, delete)?;
        f.set_child(waits, "True", hidden)?;
        f.set_child(waits, "False", gone)?;

        let starts = shared::copy(
            global,
            &mut f,
            field::QUERY_GENERIC_STRING_STARTS_WITH.get(),
        )?;
        f.link(starts, "Input", name, field::ACTOR_FILE_NAME.get())?;
        f.set_input(starts, "Token", &text(&prefix(nn)))?;
        let mine = f.copy_node(&vanilla, select)?;
        f.link(mine, "Input", starts, "Result")?;
        f.set_child(mine, "True", waits)?;
        f.set_child(mine, "False", next)?;
        next = mine;
    }

    let branch = f.copy_node(&vanilla, select)?;
    f.link(branch, "Input", marked, "Result")?;
    f.set_child(branch, "True", next)?;
    f.set_child(branch, "False", update)?;
    f.repoint_child(state, update, branch)?;
    f.to_bytes()
}

/// The rupee's root graph `vanilla`, taking it as a touch does once a hook or
/// the Boomerang lets it go. They do so short of Link, 1 m to 3 m off, and it
/// hung there (played 2026-12-29).
///
/// ```text
/// if held           wait
/// else if let go    take it, without its count
/// else if touched   take it
/// ```
///
/// The count is how many the counter has, for the take's sound. The game
/// reads it off every actor linked to the rupee, and a hook that has held it
/// is linked and has none: the game crashed on it, held or just let go
/// (played 2026-12-29).
pub(super) fn fetched(global: &Sarc, vanilla: &[u8]) -> Result<Vec<u8>> {
    let vanilla = File::parse(vanilla)?;
    let touched = (0..vanilla.node_count())
        .find(|&n| reads_query(&vanilla, n))
        .context("no bool selector reading a query")?;
    let asks = vanilla.parent(touched)?;
    let child = |plug: &str| {
        let children = vanilla.children(touched)?;
        let (_, to) = (children.iter().find(|(p, _)| p == plug)).context("half a selector")?;
        anyhow::Ok(usize::try_from(*to)?)
    };
    let (take, wait) = (child("True")?, child("False")?);
    let mut f = vanilla.clone();
    let counts = field::EXECUTE_BLACKBOARD_SET_S32.get();
    let counts = vanilla.find(counts).context("the take has no count")?;
    let uncounted = f.copy_bare(&vanilla, take)?;
    for (plug, step) in vanilla.children(take)? {
        let step = usize::try_from(step)?;
        if step != counts {
            f.add_child(uncounted, &plug, step)?;
        }
    }
    let mut when = |query: &str, output: &str, yes: usize, no: usize| {
        let query = shared::copy(global, &mut f, query)?;
        let select = f.copy_node(&vanilla, touched)?;
        f.link(select, "Input", query, output)?;
        f.set_child(select, "True", yes)?;
        f.set_child(select, "False", no)?;
        anyhow::Ok(select)
    };
    let dropped = when(
        field::QUERY_LIFTABLE_IS_FALL.get(),
        "Bool",
        uncounted,
        touched,
    )?;
    let bound = field::QUERY_LIFTABLE_IS_BIND_STATE.get();
    let held = when(bound, field::IS_BIND_STATE.get(), wait, dropped)?;
    f.repoint_child(asks, touched, held)?;
    f.to_bytes()
}

/// The state node running the rupee's update, and that update.
fn update_of(f: &File) -> Result<(usize, usize)> {
    (0..f.node_count())
        .find_map(|n| {
            let children = f.children(n).ok()?;
            let (_, update) = children.iter().find(|(plug, _)| plug == "Update")?;
            Some((n, usize::try_from(*update).ok()?))
        })
        .context("no node runs an update")
}

/// Whether node `n` is a bool selector whose input reads a query.
fn reads_query(f: &File, n: usize) -> bool {
    let picks = f
        .children(n)
        .is_ok_and(|c| c.iter().any(|(p, _)| p == "True"));
    picks && f.queries(n).is_ok_and(|q| !q.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dev_dump;
    use crate::known::GLOBAL_AI;
    use crate::known::actor;
    use ounce_formats::ainb::{Graph, check};
    use ounce_romfs::{ActorPack, pack_file};

    #[test]
    fn a_marker_waits_below_its_count_and_the_rupee_runs_its_own_update() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let global = romfs.read(GLOBAL_AI).unwrap();
        let global = Sarc::new(&global).unwrap();
        let token = ActorPack::load(&romfs, actor::OBJ_RUPEE_TOKEN_SILVER.get()).unwrap();
        let path = super::super::graph_path(&token).unwrap();
        let vanilla = token.raw(&path).unwrap();
        let compares = romfs
            .read(&pack_file(actor::GAME_DATA_ACTOR.get()))
            .unwrap();
        let compares = Sarc::new(&compares).unwrap();
        let bytes = edited(&global, &compares, vanilla, 2).unwrap();
        check(&bytes).unwrap();
        let (f, g) = (File::parse(&bytes).unwrap(), Graph::parse(&bytes).unwrap());
        let class = |n: usize| g.nodes[n].name.as_str();
        let source = |n: usize, input: &str| {
            let s = &g.nodes[n].input(input).unwrap().sources;
            assert_eq!(s.len(), 1, "{input}");
            s[0].clone()
        };
        let child = |n: usize, plug: &str| {
            let c = f.children(n).unwrap();
            c.iter().find(|(p, _)| p == plug).unwrap().1 as usize
        };
        let token_of = |sel: usize| {
            let starts = source(sel, "Input").node;
            g.nodes[starts].str("Token").unwrap().to_owned()
        };

        let (state, _) = update_of(&f).unwrap();
        let (_, vanilla_update) = update_of(&File::parse(vanilla).unwrap()).unwrap();
        let branch = child(state, "Update");
        assert_eq!(token_of(branch), MARK);
        assert_eq!(child(branch, "False"), vanilla_update);

        let first = child(branch, "True");
        assert_eq!(token_of(first), prefix(1));
        let second = child(first, "False");
        assert_eq!(token_of(second), prefix(2));
        let none = field::EXECUTE_GENERIC_DUMMY_ACTION.get();
        assert_eq!(class(child(second, "False")), none);

        let waits = child(first, "True");
        let compare = source(waits, "Input");
        assert_eq!(compare.output, "Bool");
        let compare = compare.node;
        assert_eq!(class(compare), field::QUERY_COMPARE_GAME_DATA_INT.get());
        let n = &g.nodes[compare];
        assert_eq!(n.value(field::OPERATOR.get()), Some(&Value::Int(LESS)));
        assert_eq!(n.str(field::GAME_DATA_A.get()), Some(count(1).as_str()));
        let need = source(compare, field::GAME_DATA_B.get()).node;
        assert_eq!(g.nodes[need].str("Input0"), Some(NEED));
        assert_eq!(source(need, "Input1").output, field::ACTOR_FILE_NAME.get());
        let hide = field::ONE_SHOT_GAME_MODEL_CONTROLLER_SET_VISIBLE.get();
        assert_eq!(class(child(waits, "True")), hide);
        let delete = field::ONE_SHOT_GENERIC_DELETE_THIS_ACTOR.get();
        assert_eq!(class(child(waits, "False")), delete);
    }

    #[test]
    fn a_rupee_let_go_is_taken_without_its_count() {
        let Some(romfs) = dev_dump() else {
            return;
        };
        let global = romfs.read(GLOBAL_AI).unwrap();
        let global = Sarc::new(&global).unwrap();
        let token = ActorPack::load(&romfs, actor::OBJ_RUPEE_TOKEN_SILVER.get()).unwrap();
        let path = super::super::graph_path(&token).unwrap();
        let vanilla = token.raw(&path).unwrap();
        let bytes = fetched(&global, vanilla).unwrap();
        check(&bytes).unwrap();
        let (f, g) = (File::parse(&bytes).unwrap(), Graph::parse(&bytes).unwrap());
        let child = |n: usize, plug: &str| {
            let c = f.children(n).unwrap();
            c.iter().find(|(p, _)| p == plug).unwrap().1 as usize
        };
        let class = |n: usize| g.nodes[n].name.as_str();
        let asks = |n: usize| class(g.nodes[n].input("Input").unwrap().sources[0].node);

        let contact = field::QUERY_RIGID_BODY_ENTITY_IS_CONTACT_HIT.get();
        let touched = (0..f.node_count())
            .find(|&n| reads_query(&f, n) && asks(n) == contact)
            .unwrap();
        let dropped = f.parent(touched).unwrap();
        assert_eq!(asks(dropped), field::QUERY_LIFTABLE_IS_FALL.get());
        assert_eq!(child(dropped, "False"), touched);
        let held = f.parent(dropped).unwrap();
        assert_eq!(asks(held), field::QUERY_LIFTABLE_IS_BIND_STATE.get());
        assert_eq!(child(held, "False"), dropped);
        let before = File::parse(vanilla).unwrap();
        assert_eq!(f.parent(held).unwrap(), before.parent(touched).unwrap());
        let wait = field::EXECUTE_GENERIC_DUMMY_ACTION.get();
        assert_eq!(class(child(held, "True")), wait);
        // Let go, it does all a touch does but count.
        let steps = |n: usize| -> Vec<i32> {
            let steps = f.children(n).unwrap().into_iter();
            steps.map(|(_, step)| step).collect()
        };
        let mut whole = steps(child(touched, "True"));
        let count = field::EXECUTE_BLACKBOARD_SET_S32.get();
        whole.retain(|&n| class(n as usize) != count);
        assert_eq!(steps(child(dropped, "True")), whole);
        assert_eq!(steps(child(touched, "True")).len(), whole.len() + 1);
    }
}
