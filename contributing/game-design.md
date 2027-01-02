# What a feature must hold to

## Every item everywhere

EIE for short, in specs, code and pull requests.

- Every item can land at every check: any holder (chest, gift, cow, scrub, shop,
  pot, freestanding, minigame prize) in any place, its own dungeon included.
- Never narrow that to get past a problem with no solution yet. Narrowing is a
  shuffle refusal, a check left out of the shuffle, and logic coarse enough to
  rule out whole areas, like "every check in a dungeon needs all its keys".
- When a holder can't give an item right without the hook, give it through the
  hook. That's an acceptable fallback, and narrowing isn't. A hook comes off
  only once the path without it meets every rule here.
- The exceptions are a setting the player picks, and logic refusing a check Link
  truly can't reach. Anything else is agreed in an issue first.
- Narrowings already in the code are debt, not precedent. Three are settled:
  the Treasure Chest Game shuffles only its final prize, Dampe's race only its
  Hookshot and heart piece chests, and an ice trap passes for another item.

## The game shows what Link gets

- At every moment: a chest's model, a shop's shelf, a scrub's offer, the get
  text. That includes a holder already loaded when Link's inventory changes.
- Giving the right item doesn't excuse showing the wrong one.
- An ice trap is the one exception, until its get says "FOOL!".
- A new item, or a new soul anywhere in the list of them, gets its height
  measured: run `zootr probe heights` over
  `crates/zootr-content/src/heights/table.rs`. The tests that check the table
  need a dump, so nothing says so on a pull request.

## Count every pickup

- Any item Link collects a number of shows the counter over him as he gets it:
  its icon, what he holds after the get, and the limit where there is one
  (`22/50`).
- That covers ammo, consumables and everything of our own: Triforce pieces,
  keys, silver rupees, souls. A new kind of item is no exception. If the hook has no
  way to count it, give it one.
- It holds from every holder, a shop's shelf too.
- It isn't done until someone has seen the counter in the game with the right
  numbers.

## A setting off plays vanilla

- A setting, preset or skip that's off leaves its part of the game as vanilla
  plays it, vanilla's own bugs included. Every cut, fix and rewrite for it runs
  only while it's on.
- A change that has to happen whatever the settings say (a shuffled item in a
  check, the hook giving it) changes only what it must. The scene around it
  plays as vanilla.
- Code already breaking this is debt: fix it when you touch it, never copy it.

## One hook patch for every seed

- Some targets bake the hook patch in when they build the game. If the patch
  never changes from seed to seed, a new seed never needs a rebuild there.
- Every hook goes in every patch. One a seed doesn't use is turned off by the
  seed's data, never left out.
- Never add a reason for the patch to differ by seed, setting or switch.
