import { useEffect } from "react";
import { commands, type DevActor, type DevNear } from "@/bindings";
import { call, message } from "@/lib/api";
import { type ActorView, distance, sortRows } from "@/routes/dev/sort";
import { matches, tag } from "@/routes/dev/tag";
import { type LiveRead, useDev } from "@/stores/dev";
import { type ActorShow, useUi } from "@/stores/ui";

/** Reads the map's placements into the store, again when the map changes.
 * Call once, from the list that shows them. */
export function useMapReads() {
  const map = useDev((s) => s.game.state?.map);

  useEffect(() => {
    if (!map) return;

    let live = true;
    useDev.setPath("placed", { of: map, status: "loading" });
    call(commands.devActors(map))
      .then(
        (found) =>
          live &&
          useDev.setPath("placed", { of: map, list: found, status: "ok" }),
      )
      .catch(
        (e) =>
          live &&
          useDev.setPath("placed", {
            of: map,
            error: message(e),
            status: "error",
          }),
      );
    return () => {
      live = false;
    };
  }, [map]);
}

/** Takes where Link stands now as the distances' place. */
export const takeLink = () => useDev.setPath("link", useDev.getState().here);

/** While Follow is on, takes each new read of where Link stands as the
 * distances' place. Otherwise only Refresh takes one: the list draws at
 * once in A–Z and gets its distances on demand. Call once, beside
 * {@link useMapReads}. */
export function useFollowLink() {
  const follow = useUi((s) => s.dev.actors.follow);

  useEffect(() => {
    if (!follow) return;
    takeLink();
    return useDev.subscribePath("here", takeLink);
  }, [follow]);
}

/** A placement as the list shows it: what tells it from its actor's other
 * placements, how far it's placed from Link when that's known, and the
 * live actor it made, when it's loaded now. */
export interface ShownActor {
  placed: DevActor;
  tag: string | null;
  distance?: number;
  near?: DevNear;
}

/** Where Visibility puts each state: hidden by us first, then shown, then
 * those the eye can't toggle. */
const SHOWN: Record<DevNear["hidden"] | "unloaded", number> = {
  ours: 0,
  shown: 1,
  game: 2,
  unloaded: 3,
};

/** The live actors `read` found on `map`, by placement hash. */
const loadedOn = (read: LiveRead, map?: string) =>
  new Map(
    read.status === "ok" && read.map === map
      ? read.list.map((n) => [n.hash, n])
      : [],
  );

/** Whether a placement shows under `show`: every one, those loaded now,
 * or those the panel hid (listed in `ours`, or marked so by the last
 * read). */
const shows = (
  show: ActorShow,
  hash: string,
  near: DevNear | undefined,
  ours: Set<string>,
) =>
  show === "all" ||
  (show === "loaded"
    ? near !== undefined
    : near?.hidden === "ours" || ours.has(hash));

/** The map's placements as the list shows them: those matching the
 * search and the Show menu, in the picked order. Under Loaded it waits
 * for the live read of this map. With `starred`, only the starred ones of
 * those, and stars are read only then. Tags count over every placement,
 * so a search keeps each one's `#n` and label. */
export function useActorRows(starred: boolean): ActorView<ShownActor> {
  const map = useDev((s) => s.game.state?.map);
  const read = useDev((s) => s.placed);
  const live = useDev((s) => s.live.read);
  const query = useUi((s) => s.dev.actors.query);
  const sort = useUi((s) => s.dev.actors.sort);
  const show = useUi((s) => s.dev.actors.show);
  const hidden = useDev((s) => s.live.hidden);
  const linkMap = useDev((s) => s.link?.map);
  const linkAt = useDev((s) => s.link?.at);
  const stars = useUi((s) => (starred ? s.dev.stars.actors : undefined));

  // A read for the map Link just left isn't this map's.
  if (read.of !== map) return { status: "loading" };

  if (read.status !== "ok") return read;

  if (show === "loaded" && live.status === "error") return live;

  if (show === "loaded" && (live.status !== "ok" || live.map !== map))
    return { status: "loading" };

  const loaded = loadedOn(live, map);
  const at = linkMap === map ? linkAt : undefined;
  const ours = new Set(hidden.filter((h) => h.map === map).map((h) => h.hash));
  const rows = read.list
    .filter((p) => (stars?.includes(p.hash) ?? true) && matches(p, query))
    .filter((p) => shows(show, p.hash, loaded.get(p.hash), ours))
    .map(
      (placed): ShownActor => ({
        placed,
        tag: tag(read.list, placed),
        distance: distance(at, placed.pos),
        near: loaded.get(placed.hash),
      }),
    );

  return {
    status: "ok",
    rows: sortRows(rows, sort, (r) => ({
      name: r.placed.actor,
      tag: r.tag,
      distance: r.distance,
      shown: SHOWN[r.near?.hidden ?? "unloaded"],
    })),
  };
}
