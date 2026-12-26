import { useMemo } from "react";
import type { Row } from "@/bindings";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** The Skulltulas and heart pieces the seed leaves unshuffled, those of a
 * switched on layer. Kept, because the map's derives take it as a dep. */
export function useUnshuffled(): Row[] {
  const rows = useChecks((s) => s.unshuffled);
  const skulltulas = useUi((s) => s.mapSkulltulas);
  const hearts = useUi((s) => s.mapHeartPieces);

  return useMemo(
    () =>
      rows.filter((r) => (r.spot.kind === "skulltula" ? skulltulas : hearts)),
    [rows, skulltulas, hearts],
  );
}
