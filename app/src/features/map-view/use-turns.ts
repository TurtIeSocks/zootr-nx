import { usePanel } from "@/features/map-view/panel-store";
import { useMode } from "@/features/map-view/use-follow";
import { useThree } from "@/features/map-view/use-three";
import { useUi } from "@/stores/ui";

/** What the 3D map takes from the game's camera now (map in 3D spec, 6):
 * nothing unless it follows Link. */
export function useTurns() {
  const picked = useUi((s) => s.mapTurns);

  const start = usePanel((s) => s.mode);
  const mode = useMode(start);
  const three = useThree();

  return three && mode === "following" ? picked : "off";
}
