import { useDebugLayer } from "@/features/map-view/debug-layers";
import { useLevelMap } from "@/features/map-view/rooms-data";
import { useSigns } from "@/features/map-view/signs-data";

/** The Not mapped layer's label, with how many signs are left on the map
 * shown while it's on. */
export function SignsLabel() {
  const on = useDebugLayer("mapSigns");
  const map = useLevelMap();
  const signs = useSigns(on ? map : null);

  const left = on && map && signs.status === "ok" ? signs.data.length : null;

  return left === null ? "Not mapped" : `Not mapped (${left})`;
}
