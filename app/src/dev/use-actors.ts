import { useEffect, useMemo, useState } from "react";
import { commands, type DevActor } from "@/bindings";
import { type ActorView, distance, useLinkPos, viewOf } from "@/dev/sort";
import { matches, tag } from "@/dev/tag";
import { call, message } from "@/lib/api";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

interface Base {
  /** The map they were read for. */
  of: string | null;
}

/** A map's actors once read, why they couldn't be, or still reading. */
type Actors = (
  | { status: "ok"; list: DevActor[] }
  | { status: "error"; error: string }
  | { status: "loading" }
) &
  Base;

/** A placement and what tells it from its actor's other placements. */
interface ActorRow {
  placed: DevActor;
  tag: string | null;
}

/** The map's rows matching the search, why they couldn't be read, or
 * still reading. */
type Rows =
  { status: "ok"; rows: ActorRow[] } | Exclude<Actors, { status: "ok" }>;

/** Before any map's actors are read. */
const DEFAULT_ACTORS: Extract<Actors, { status: "loading" }> = {
  status: "loading",
  of: null,
};

/** The current map's actors matching Teleport's search, read again when the
 * map changes, or why they couldn't be. Tags count over every placement,
 * so a search keeps each one's `#n` and label. */
function useActors(): Rows {
  const map = useDev((s) => s.game.state?.map);
  const query = useUi((s) => s.dev.teleport.actors);
  const [actors, setActors] = useState<Actors>(DEFAULT_ACTORS);

  useEffect(() => {
    if (!map) return;

    let live = true;
    setActors({ of: map, status: "loading" });
    call(commands.devActors(map))
      .then(
        (found) => live && setActors({ of: map, list: found, status: "ok" }),
      )
      .catch(
        (e) =>
          live && setActors({ of: map, error: message(e), status: "error" }),
      );
    return () => {
      live = false;
    };
  }, [map]);

  return useMemo(() => {
    if (actors.of !== map) return DEFAULT_ACTORS;
    if (actors.status !== "ok") return actors;
    const rows = actors.list
      .map((placed) => ({ placed, tag: tag(actors.list, placed) }))
      .filter(({ placed }) => matches(placed, query));
    return { status: "ok", rows };
  }, [query, actors, map]);
}

/** A row as a list shows it: the placement, its tag, and how far it's
 * placed from Link when that's known and the list sorts by it. */
export interface ShownActor extends ActorRow {
  distance?: number;
}

/** The map's placements as `list` shows them: those matching the search,
 * in that list's order, and the starred ones of those. Link's position is
 * read only while the list sorts by it. */
export function useActorRows(list: "warp" | "all"): ActorView<ShownActor> {
  const actors = useActors();
  const sort = useUi((s) => s.dev.sort[list]);
  const stars = useUi((s) => s.dev.stars.actors);
  const link = useLinkPos(sort === "near");

  return useMemo(() => {
    if (actors.status !== "ok") return actors;
    const rows = actors.rows.map(
      (r): ShownActor => ({
        ...r,
        distance: sort === "near" ? distance(link, r.placed.pos) : undefined,
      }),
    );
    return viewOf(rows, sort, stars, (r) => ({
      name: r.placed.actor,
      tag: r.tag,
      distance: r.distance,
      hash: r.placed.hash,
    }));
  }, [actors, sort, stars, link]);
}
