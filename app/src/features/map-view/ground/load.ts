import {
  commands,
  type GroundShown,
  type MapGround,
  type MapShown,
  type MapSkins,
  type MapState,
} from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { schemeUrl } from "@/lib/platform";
import { type Loaded, useLoad } from "@/lib/use-load";
import { type Body, type Skins, split, splitSkins } from "./mesh";

/** The ground area `area` has while `shown`, as one key: the child's, the
 * adult's, or the adult's other one once the Water Temple is done. */
export function groundKey(state: MapState, area: string, shown: MapShown) {
  const other = shown.after && state.thaws[area] ? 2 : 1;
  return `${shown.child ? 0 : other}${area}`;
}

/** The area of ground `key`, and whether it's the child's or the adult's
 * other one. */
const parts = (key: string) =>
  [key.slice(1), key.startsWith("0"), key.startsWith("2")] as const;

/** What `path` on the map's scheme serves. */
async function fetched(path: string) {
  const got = await fetch(schemeUrl("zootr-map", path));
  if (!got.ok) throw new Error("Couldn't read the ground");
  return got.arrayBuffer();
}

/** All of a ground but its triangles. */
export const loadHead = onceEach((key) =>
  call(commands.mapGround(...parts(key))),
);

/** What the 3D map draws. */
export interface GroundData {
  key: string;
  head: MapGround;
  body: Body;
}

/** A ground with its triangles. They're read each time: the picture holds
 * the only copy, tens of MB for the largest. The map says so meanwhile: a
 * first read takes seconds. */
export const loadGround = (key: string): Promise<GroundData> =>
  atWork("Reading the ground", async () => {
    const head = await loadHead(key);
    return { key, head, body: split(head, await fetched(head.path)) };
  });

/** What a dungeon's walls look like. */
export interface SkinData {
  /** The ground's key. */
  ground: string;
  head: MapSkins;
  body: Skins;
}

/** What the walls of ground `ground` look like, read each time as
 * {@link loadGround} is. */
export async function loadSkins(ground: string): Promise<SkinData> {
  const head = await call(commands.mapSkins(...parts(ground)));
  return { ground, head, body: splitSkins(head, await fetched(head.path)) };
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
