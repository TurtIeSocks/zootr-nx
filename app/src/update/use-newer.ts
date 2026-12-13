import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";
import type { Release } from "@/update/release";

/** The newer release the foot's line and the app menu speak of: none while
 * there's none or it was skipped. */
export function useNewer(): Release | null {
  const latest = useUpdate((s) => s.latest);
  const skipped = useUi((s) => s.update.skipped);
  return latest && latest.version !== skipped ? latest : null;
}
