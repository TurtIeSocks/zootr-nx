import {
  commands,
  type GroundShown,
  type MapGround,
  type MapShown,
  type MapState,
} from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { schemeUrl } from "@/lib/platform";
import { type Loaded, useLoad } from "@/lib/use-load";
import { type Body, split } from "./mesh";

/** The ground area `area` has while `shown`, as one key: the child's, the
 * adult's, or the adult's other one once the Water Temple is done. */
export function groundKey(state: MapState, area: string, shown: MapShown) {
  const other = shown.after && state.thaws[area] ? 2 : 1;
  return `${shown.child ? 0 : other}${area}`;
}

/** All of a ground but its triangles. */
export const loadHead = onceEach((key) =>
  call(
    commands.mapGround(key.slice(1), key.startsWith("0"), key.startsWith("2")),
  ),
);

/** What the 3D map draws. */
export interface GroundData {
  key: string;
  head: MapGround;
  body: Body;
}

/** A ground with its triangles. They're read each time: the picture holds
 * the only copy, tens of MB for the largest. */
export async function loadGround(key: string): Promise<GroundData> {
  const head = await loadHead(key);
  const got = await fetch(schemeUrl("zootr-map", head.path));
  if (!got.ok) throw new Error("Couldn't read the ground");
  return { key, head, body: split(head, await got.arrayBuffer()) };
}

/** All of a ground but its triangles. */
export const useHead = (key: string): Loaded<MapGround> =>
  useLoad(loadHead, key, true);

/** What of a ground is there in one state. */
export interface There extends GroundShown {
  /** The ground's key. */
  ground: string;
}

/** The state `shown` of ground `ground`, as one key. */
export const thereKey = (ground: string, shown: MapShown) =>
  JSON.stringify([ground, shown]);

/** What of a ground is there in a state. */
export const loadThere = onceEach(async (key): Promise<There> => {
  const [ground, shown]: [string, MapShown] = JSON.parse(key);
  return { ground, ...(await call(commands.mapShown(ground.slice(1), shown))) };
});
