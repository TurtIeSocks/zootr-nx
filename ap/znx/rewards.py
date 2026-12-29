"""The nine dungeon rewards placed ahead of the main fill, as the app's
`boss_rewards` deals them: one in Link's Pocket at its picks of a reward,
then under Bosses one at each boss and Rauru."""

from BaseClasses import Location, LocationProgressType
from Fill import FillError, fill_restrictive

from .exported import WORLD

REWARDS = WORLD["rewards"]
SETTING = "dungeon-rewards"
POCKET = "links-pocket"


def seats(world) -> tuple[list[Location], list[Location]]:
    """The checks a reward goes in first: Link's Pocket, then the bosses'
    and Rauru's, each empty where its setting asks for none. One the player
    filled or excluded, or that logic can't reach, is no seat."""
    values = world.setting_values
    pocket = [REWARDS["pocket"]] if values[POCKET] in REWARDS["picks"] else []
    givers = REWARDS["givers"] if values[SETTING] == "bosses" else []
    if not pocket and not givers:
        return [], []
    state = world.whole_pool()
    free = {
        location.name: location
        for location in world.multiworld.get_unfilled_locations(world.player)
        if location.progress_type != LocationProgressType.EXCLUDED and location.can_reach(state)
    }
    return [free[n] for n in pocket if n in free], [free[n] for n in givers if n in free]


def fit(world) -> bool:
    """Whether the rewards go in as the doors and starts lead now: a bridge
    that waits on all nine leaves none for a boss past it. Placed as `place`
    does, then taken back. `place` lays the same deal: with fewer seats than
    rewards, another draw may hold two stones where only one boss takes one."""
    pool = world.multiworld.itempool
    was = pool.copy()
    world.dealt_rewards = []
    try:
        deal(world)
        world.dealt_rewards = [(item.location, item) for item in was if item.location]
    except FillError:
        return False
    finally:
        pool[:] = was
        for item in was:
            if item.location:
                item.location.item, item.location.locked = None, False
                item.location = None
    return True


def place(world) -> None:
    """The rewards as `fit` last dealt them, or a new deal where nothing asked
    it or a seat or a reward has gone since."""
    pool = world.multiworld.itempool
    held = world.dealt_rewards
    if not held or not all(location.item is None and item in pool for location, item in held):
        deal(world)
        return
    for location, item in held:
        pool.remove(item)
        location.place_locked_item(item)


def deal(world) -> None:
    """Each reward a seat takes, out of the item pool and locked there. A
    reward past the last seat stays in the pool, and so does one the player
    keeps out of this world. A seat past the last reward takes any item."""
    pool = world.multiworld.itempool
    rewards = [i for i in pool if i.player == world.player and i.name in REWARDS["items"]]
    world.random.shuffle(rewards)
    pocket, givers = seats(world)
    for location in pocket:
        picked = REWARDS["picks"][world.setting_values[POCKET]]
        item = next((i for i in rewards if i.name in picked and location.item_rule(i)), None)
        if item:
            rewards.remove(item)
            pool.remove(item)
            location.place_locked_item(item)
            # Rauru's is the ninth, and eight are left.
            givers = [g for g in givers if g.name != REWARDS["ninth"]]
    dealt = [i for i in rewards if any(g.item_rule(i) for g in givers)][: len(givers)]
    if not dealt:
        return
    for item in dealt:
        pool.remove(item)
    world.random.shuffle(givers)
    # Every world's items: an item link holds some of Link's.
    # Other worlds' doors may still be open when `fit` tries this.
    state = world.multiworld.get_all_state(allow_partial_entrances=True)
    fill_restrictive(world.multiworld, state, givers, dealt, single_player_placement=True, lock=True)
