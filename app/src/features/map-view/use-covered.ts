import { commands, type MapShape } from "@/bindings";
import { call } from "@/lib/api";
import { onceEach } from "@/lib/once-each";
import { useLoad } from "@/lib/use-load";

/** Of a zone with nothing over it. */
const NOWHERE: MapShape["rings"] = [];

const loadCovered = onceEach(async (key) => {
  const [map, shape]: [string, MapShape?] = JSON.parse(key);
  if (!shape) return NOWHERE;
  return call(commands.mapCovered(map, shape));
});

/** Where another floor lies over zone `shape` of map `map`: nowhere until
 * that's known, or for none. */
export function useCovered(
  map: string,
  shape: MapShape | undefined,
): MapShape["rings"] {
  const key = JSON.stringify(shape ? [map, shape] : [map]);

  const covered = useLoad(loadCovered, key);

  return covered.status === "ok" ? covered.data : NOWHERE;
}
