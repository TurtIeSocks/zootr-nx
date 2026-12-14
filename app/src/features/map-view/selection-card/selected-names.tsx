import { usePanel } from "@/features/map-view/panel-store";
import { nameOf } from "@/lib/checks/rows";

/** The selected checks by name. */
export function SelectedNames() {
  const all = usePanel((s) => s.all);
  const selected = usePanel((s) => s.selected);

  const rows = all.filter((r) => selected.has(r.spot.hash));

  return (
    <ul className="mt-1 max-h-32 overflow-auto text-ink-muted text-xs">
      {rows.map((r) => (
        <li key={r.spot.hash}>{nameOf(r)}</li>
      ))}
    </ul>
  );
}
