import { ChangedDot } from "@/components/ui/badge";
import { useTargetsEdited } from "@/features/targets";
import { usePendingCount } from "@/lib/save/tabs";
import { pageKey, useHasDraft } from "@/stores/shell";

/** Whether the page under `page` holds an unsaved draft: the Save Editor's
 * and the targets' outlive the page, and the other pages' bars show it
 * while they're open. */
function useDraftOn(page: string) {
  const bar = useHasDraft(page);
  const targets = useTargetsEdited();
  const save = usePendingCount() > 0;

  return (
    bar ||
    (page === pageKey("Settings", "targets") && targets) ||
    (page === pageKey("Save", "") && save)
  );
}

/** A gold dot while the page under `page` holds an unsaved draft. */
export function DraftDot({ page }: { page: string }) {
  const held = useDraftOn(page);

  return (
    held && (
      <span role="img" aria-label="unsaved changes">
        <ChangedDot />
      </span>
    )
  );
}
