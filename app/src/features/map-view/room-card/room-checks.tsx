import { usePanel } from "@/features/map-view/panel-store";
import { LitRow } from "@/features/map-view/room-card/lit-row";
import { SelectAll } from "@/features/map-view/room-card/select-all";
import { nameOf } from "@/lib/checks/rows";
import { useChecks } from "@/stores/checks";

/** A part's checks by name, each opening its check's card, and a button
 * that selects them all for the Selection card. */
export function RoomChecks({ hashes }: { hashes: string[] }) {
  const all = usePanel((s) => s.all);

  const rows = all.filter((r) => hashes.includes(r.spot.hash));

  return (
    <>
      {rows.map((r) => (
        <LitRow
          key={r.spot.hash}
          lit={`check:${r.spot.hash}`}
          className="mt-0.5 text-xs"
        >
          <button
            type="button"
            className="text-left hover:underline"
            onClick={() => useChecks.setPath("picked", r.spot.hash)}
          >
            {nameOf(r)}
          </button>
        </LitRow>
      ))}
      {rows.length < hashes.length && (
        <li className="mt-0.5 text-ink-faint text-xs">
          {hashes.length - rows.length} not on this map's list
        </li>
      )}
      <SelectAll hashes={hashes} />
    </>
  );
}
