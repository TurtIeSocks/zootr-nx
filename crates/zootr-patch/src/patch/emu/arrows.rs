//! The out of ammo handler's hook over faked game memory: the Bow node,
//! the steps from it to Link, and his components.

use zootr_hook::layout::At;
use zootr_hook::layout::actor::{
    Actor, AiActor, AiRun, Components, EquipmentUser, Node, PlayerComponent,
};

use super::points;
use super::swap::{FAKE, games};

/// Where the test's own pages are mapped: past the swap's fake memory, so
/// nothing of the swap's shares them.
const PAGES: u64 = FAKE + 0x1_0000;
const PAGES_LEN: u64 = 0x2000;
/// Link's own component, first so its flags land on the page.
const PLAYER: At<PlayerComponent> = page(0);
/// The Bow node and each pointer the hook follows from it to Link's
/// components.
const NODE: At<Node> = page(0x1100);
const RUN: At<AiRun> = page(0x1200);
const ACTOR: At<AiActor> = page(0x1300);
const LINK: At<Actor> = page(0x1500);
const PARTS: At<Components> = page(0x1800);
const USER: At<EquipmentUser> = page(0x1c00);
const STEPS: [(u64, u64); 6] = [
    points(NODE, Node::RUN, RUN),
    points(RUN, AiRun::ACTOR, ACTOR),
    points(ACTOR, AiActor::ACTOR, LINK),
    points(LINK, Actor::COMPONENTS, PARTS),
    points(PARTS, Components::EQUIPMENT_USER, USER),
    points(PARTS, Components::PLAYER, PLAYER),
];
/// The empty messages among the player component's flags.
const NO_ARROWS: u32 = 1 << 27;
const NO_SEEDS: u32 = 1 << 29;

const fn page<T>(from: u64) -> At<T> {
    At::new((PAGES + from) as usize)
}

/// A Deku Seed bow drawn with the age's arrows message raised: with every
/// pointer intact the hook swaps it for the seeds message, so with a null
/// on the way the arrows message staying put shows the guard stopped it.
#[test]
fn an_empty_bow_with_a_null_on_the_way_to_link_leaves_the_game_alone() {
    for mut g in games() {
        g.map(PAGES, PAGES_LEN);
        g.projectile = Some(zootr_hook::DEKU_SEED);
        let emptied = g.build().entries.emptied;
        let mut run = |broken: Option<usize>| {
            for (i, &(at, to)) in STEPS.iter().enumerate() {
                let to = if Some(i) == broken { 0 } else { to };
                g.write(at, &to.to_le_bytes());
            }
            g.set(PLAYER, PlayerComponent::FLAGS, NO_ARROWS);
            g.call(emptied, NODE.addr());
            g.get(PLAYER, PlayerComponent::FLAGS)
        };
        assert_eq!(run(None), NO_SEEDS, "every pointer intact");
        for broken in 0..STEPS.len() {
            assert_eq!(run(Some(broken)), NO_ARROWS, "step {broken} null");
        }
    }
}
