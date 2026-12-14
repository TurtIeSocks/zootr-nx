import { useEffect } from "react";
import { commands, type DevActor, type DevNear } from "@/bindings";
import { call, message } from "@/lib/api";
import { type ActorView, distance, sortRows } from "@/routes/dev/sort";
import { matches, tag } from "@/routes/dev/tag";
import { type LiveRead, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** How often Link's position is read while Follow is on. */
export const LINK_EVERY_MS = 2000;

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

/** Reads where Link stands into the store while the list shows: at once,
 * on each map change, then every {@link LINK_EVERY_MS} while Follow is on.
 * Unknown until the first read answers, or while a read fails. Call once,
 * beside {@link useMapReads}. */
export function useLinkReads() {
  const follow = useUi((s) => s.dev.actors.follow);
  const map = useDev((s) => s.game.state?.map);

  useEffect(() => {
    useDev.setPath("link", undefined);
    if (!map) return;
    let live = true;
    const read = () =>
      call(commands.devLink())
        .then((p) => live && useDev.setPath("link", p))
        .catch(() => live && useDev.setPath("link", undefined));
    void read();
    const every = follow ? setInterval(read, LINK_EVERY_MS) : undefined;
    return () => {
      live = false;
      clearInterval(every);
    };
  }, [follow, map]);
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

/** The map's placements as the list shows them: those matching the
 * search, in the picked order. With `starred`, only the starred ones of
 * those, and stars are read only then. Tags count over every placement,
 * so a search keeps each one's `#n` and label. */
export function useActorRows(starred: boolean): ActorView<ShownActor> {
  const map = useDev((s) => s.game.state?.map);
  const read = useDev((s) => s.placed);
  const live = useDev((s) => s.live.read);
  const query = useUi((s) => s.dev.actors.query);
  const sort = useUi((s) => s.dev.actors.sort);
  const link = useDev((s) => s.link);
  const stars = useUi((s) => (starred ? s.dev.stars.actors : undefined));

  // A read for the map Link just left isn't this map's.
  if (read.of !== map) return { status: "loading" };

  if (read.status !== "ok") return read;

  const loaded = loadedOn(live, map);
  const rows = read.list
    .filter((p) => (stars?.includes(p.hash) ?? true) && matches(p, query))
    .map(
      (placed): ShownActor => ({
        placed,
        tag: tag(read.list, placed),
        distance: distance(link, placed.pos),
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
