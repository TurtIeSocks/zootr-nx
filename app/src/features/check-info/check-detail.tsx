import { CheckInfo } from "@/features/check-info/check-info";
import { useChecks } from "@/stores/checks";

/** The picked check at the tab's foot, as {@link CheckInfo} tells it. */
export function CheckDetail() {
  const row = useChecks((s) => s.rows.find((r) => r.spot.hash === s.picked));

  if (!row) return null;

  return (
    <section
      aria-label="Check detail"
      className="max-h-56 shrink-0 overflow-auto border-line border-t bg-surface px-5 py-3 text-[13px]"
    >
      <CheckInfo
        showWhere
        row={row}
        onClose={() => useChecks.setPath("picked", null)}
      />
    </section>
  );
}
