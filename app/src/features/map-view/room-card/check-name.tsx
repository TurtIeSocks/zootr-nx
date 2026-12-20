import { usePanel } from "@/features/map-view/panel-store";
import { nameOf } from "@/lib/checks/rows";
import { useChecks } from "@/stores/checks";

/** A check by name, which opens its card. */
export function CheckName({ hash }: { hash: string }) {
  const all = usePanel((s) => s.all);

  const row = all.find((r) => r.spot.hash === hash);

  return (
    <button
      type="button"
      className="text-left hover:underline"
      onClick={() => useChecks.setPath("picked", hash)}
    >
      {row ? nameOf(row) : `Check ${hash}`}
    </button>
  );
}
