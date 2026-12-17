import { type Arrival, commands } from "@/bindings";
import { call } from "@/lib/api";
import { mapOf, title } from "@/routes/dev/areas";
import { send, useDev } from "@/stores/dev";
import { remember, useUi } from "@/stores/ui";

/** How many places Warp's Recent shows. */
export const RECENT_PLACES = 5;
/** How many places Warp's Recent keeps: more than it shows, so it still
 * shows five once starred ones leave it. */
export const RECENT_PLACES_KEPT = 20;
/** How many names Values' Recent keeps. */
export const RECENT_VALUES = 5;

/** Teleports Link to `spot`. One that works heads Warp's Recent and names
 * the header's place until Link leaves the map. */
export const warpTo = (spot: Arrival) =>
  send("warp", `warp to ${title(spot)}`, async () => {
    const said = await call(commands.devTeleport(spot.place));
    useDev.setPath("lastWarp", {
      map: mapOf(spot.place),
      spot: title(spot),
    });
    useUi.setPath("dev.recent.places", (r) =>
      remember(r, spot.place, RECENT_PLACES_KEPT),
    );
    return said;
  });

/** Warps Link by a placement, to the spot picked in Warp. */
export const warpBeside = (actor: string, hash: string) =>
  send("warp", `warp beside ${actor}`, () =>
    call(commands.devWarp(hash, useUi.getPath("warpSpot"))),
  );

/** Gives Link `count` of `item`: Find anything's quick give. */
export const give = (item: string, count: number) =>
  send("give", `give ${item}`, () => call(commands.devGive(item, count)));

/** Applies a saved test setup now, keeping which of its goals held
 * before. Its entry has a line per thing it did. */
export const apply = (name: string) =>
  send("apply", `apply ${name}`, async () => {
    const applied = await call(commands.devApply(name));
    useDev.setPath("tests.holds", (holds) => ({
      ...holds,
      [name]: applied.held,
    }));
    const early = applied.held.map((g) => `${g} held before Apply`);
    return [`Applied ${name}`, ...applied.done, ...early].join("\n");
  });

/** Starts `target`, unless its build lacks the installed hook patch: the
 * main window's Play asks about a rebuild then, so it's played there. */
export const play = (target: string) =>
  send("play", `play ${target}`, async () => {
    const status = await call(commands.status());
    const kind = status.targets.find((t) => t.name === target)?.build?.status
      .kind;
    if (kind === "stale" || kind === "refused")
      throw new Error(
        "its build lacks the installed hook patch. Play it from the main window, which can rebuild it",
      );
    await call(commands.play(target));
    return `Started ${target}`;
  });
