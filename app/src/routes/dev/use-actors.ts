import { useEffect } from "react";
import { commands, type DevActor } from "@/bindings";
import { call, message } from "@/lib/api";
import { type ActorView, distance, sortRows } from "@/routes/dev/sort";
import { matches, tag } from "@/routes/dev/tag";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** How often Link's position is read while a list sorts by it. */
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

/** Reads where Link stands into the store while `list` sorts by it: at
 * once, on each map change, then every {@link LINK_EVERY_MS}. Unknown until
 * the first read answers, or while a read fails. Call once, beside
 * {@link useMapReads}. */
export function useLinkReads(list: "warp" | "all") {
  const on = useUi((s) => s.dev.sort[list] === "near");
  const map = useDev((s) => s.game.state?.map);

  useEffect(() => {
    useDev.setPath("link", undefined);
    if (!on || !map) return;
    let live = true;
    const read = () =>
      call(commands.devLink())
        .then((p) => live && useDev.setPath("link", p))
        .catch(() => live && useDev.setPath("link", undefined));
    void read();
    const every = setInterval(read, LINK_EVERY_MS);
    return () => {
      live = false;
      clearInterval(every);
    };
  }, [on, map]);
}

/** A placement as a list shows it: what tells it from its actor's other
 * placements, and how far it's placed from Link when that's known and the
 * list sorts by it. */
export interface ShownActor {
  placed: DevActor;
  tag: string | null;
  distance?: number;
}

/** The map's placements as `list` shows them: those matching the search,
 * in that list's order. With `starred`, only the starred ones of those,
 * and stars are read only then. Tags count over every placement, so a
 * search keeps each one's `#n` and label. */
export function useActorRows(
  list: "warp" | "all",
  starred: boolean,
): ActorView<ShownActor> {
  const map = useDev((s) => s.game.state?.map);
  const read = useDev((s) => s.placed);
  const query = useUi((s) => s.dev.teleport.actors);
  const sort = useUi((s) => s.dev.sort[list]);
  const link = useDev((s) => s.link);
  const stars = useUi((s) => (starred ? s.dev.stars.actors : undefined));

  // A read for the map Link just left isn't this map's.
  if (read.of !== map) return { status: "loading" };

  if (read.status !== "ok") return read;

  const rows = read.list
    .filter((p) => (stars?.includes(p.hash) ?? true) && matches(p, query))
    .map(
      (placed): ShownActor => ({
        placed,
        tag: tag(read.list, placed),
        distance: sort === "near" ? distance(link, placed.pos) : undefined,
      }),
    );

  return {
    status: "ok",
    rows: sortRows(rows, sort, (r) => ({
      name: r.placed.actor,
      tag: r.tag,
      distance: r.distance,
    })),
  };
}
