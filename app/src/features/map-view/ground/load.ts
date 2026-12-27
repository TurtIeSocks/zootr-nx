import { commands, type MapGround } from "@/bindings";
import { call } from "@/lib/api";
import type { Level } from "@/lib/map/levels";
import { onceEach } from "@/lib/once-each";
import { schemeUrl } from "@/lib/platform";
import { type Loaded, useLoad } from "@/lib/use-load";
import { type Body, split } from "./mesh";

/** Area `area`'s ground at `age`, as one key. */
export const groundKey = (area: string, age: Level["age"]) => `${age}${area}`;

/** All of a ground but its triangles. */
export const loadHead = onceEach((key) =>
  call(commands.mapGround(key.slice(1), key.startsWith("0"))),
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

/** All of `area`'s ground at `age` but its triangles. */
export const useHead = (area: string, age: Level["age"]): Loaded<MapGround> =>
  useLoad(loadHead, groundKey(area, age), true);
