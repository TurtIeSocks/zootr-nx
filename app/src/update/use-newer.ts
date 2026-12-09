import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";
import type { Release } from "@/update/release";

/** The newer release the foot's line and the app menu speak of: none while
 * there's none or it was skipped. */
export function useNewer(): Release | null {
  const [latest] = useUpdate.usePath("latest");
  const [skipped] = useUi.usePath("update.skipped");
  return latest && latest.version !== skipped ? latest : null;
}
