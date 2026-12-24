import { useEffect, useId } from "react";
import { dropMapPick } from "@/features/map-view/map-pick";

/** The id a field asks for a click on the map by. Its ask goes with it. */
export function useAskId() {
  const id = useId();

  useEffect(() => () => dropMapPick(id), [id]);

  return id;
}
