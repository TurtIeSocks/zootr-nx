import { Button } from "@/components/ui/button";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { nameOf } from "@/lib/checks/rows";
import { useChecks } from "@/stores/checks";

/** A part's checks by name, each opening its check's card, and a button
 * that selects them all for the Selection card. */
export function RoomChecks({ hashes }: { hashes: string[] }) {
  const all = usePanel((s) => s.all);

  const store = usePanelStore();

  const rows = all.filter((r) => hashes.includes(r.spot.hash));

  if (hashes.length === 0)
    return <li className="mt-1 text-ink-faint text-xs">No checks.</li>;

  return (
    <>
      {rows.map((r) => (
        <li key={r.spot.hash} className="mt-0.5 text-xs">
          <button
            type="button"
            className="text-left hover:underline"
            onClick={() => useChecks.setPath("picked", r.spot.hash)}
          >
            {nameOf(r)}
          </button>
        </li>
      ))}
      {rows.length < hashes.length && (
        <li className="mt-0.5 text-ink-faint text-xs">
          {hashes.length - rows.length} not on this map's list
        </li>
      )}
      <li>
        <Button
          size="sm"
          variant="secondary"
          className="mt-1 h-6 px-2 text-xs"
          onClick={() => store.getState().select(hashes, false)}
        >
          Select all here
        </Button>
      </li>
    </>
  );
}
