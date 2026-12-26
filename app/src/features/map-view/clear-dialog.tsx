import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { RequestError } from "@/components/request-error";
import { CheckboxField } from "@/components/toggle-field";
import { Button } from "@/components/ui/button";
import {
  clearMap,
  keepZones,
  labelOf,
  mapsOf,
  staying,
  taken,
} from "@/features/map-view/clear-map";
import { usePanelStore } from "@/features/map-view/panel-store";
import { count } from "@/lib/format";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import type { ClearedMap, Clearing } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Asks before clearing a map of its zones, and says what goes and what
 * stays. */
export function ClearDialog() {
  const clearing = useShell((s) => s.pages?.clearing);

  if (!clearing) return null;

  const { area, shown, other } = clearing;

  return (
    <BasicDialog
      open
      onClose={keepZones}
      title={`Clear ${labelOf(area, [shown])}`}
    >
      <RequestProvider inline>
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-[13px]">
          <dt className="text-ink-faint">Goes</dt>
          <Goes clearing={clearing} />
          <Stays clearing={clearing} />
        </dl>
        <GoesBack shown={shown} />
        {other && <OtherAge other={other} />}
        <RequestError />
        <CancelFooter>
          <ConfirmButton clearing={clearing} />
        </CancelFooter>
      </RequestProvider>
    </BasicDialog>
  );
}

/** Props for what the dialog says of a clear. */
interface OfClearing {
  clearing: Clearing;
}

/** What goes, of both ages when that's ticked, which it subscribes to. */
function Goes({ clearing }: OfClearing) {
  const both = useUi((s) => s.mapClearBoth);

  return <dd>{taken(mapsOf(clearing, both))}</dd>;
}

/** What stays and why, of both ages when that's ticked, which it
 * subscribes to. */
function Stays({ clearing }: OfClearing) {
  const both = useUi((s) => s.mapClearBoth);

  const stays = staying(mapsOf(clearing, both));

  if (stays.length === 0) return null;

  return (
    <>
      <dt className="text-ink-faint">Stays</dt>
      <dd>
        <ul>
          {stays.map((s) => (
            <li key={s.what} className="flex justify-between gap-3">
              {s.what}
              <span className="text-ink-faint">{s.why}</span>
            </li>
          ))}
        </ul>
      </dd>
    </>
  );
}

/** Where what stood in a zone goes. Only a dungeon has locked doors, one
 * map for both ages. */
function GoesBack({ shown }: { shown: ClearedMap }) {
  const { locks } = shown.takes;

  return (
    <p className="text-[13px] text-ink-muted">
      Checks, switches and exits go back to their rooms, and links between two
      rooms stay.
      {locks > 0 &&
        ` ${count(locks, "locked door")} inside a single room can't stay without its zones, so logic opens what's behind.`}
    </p>
  );
}

/** Clears the other age's map too, kept for every map. Subscribes to it. */
function OtherAge({ other }: { other: ClearedMap }) {
  const both = useUi((s) => s.mapClearBoth);

  return (
    <CheckboxField
      className="gap-1.5 text-[13px]"
      checked={both}
      onChange={(on) => useUi.setPath("mapClearBoth", on)}
      label={`Also clear the ${other.age} map (${count(other.takes.zones, "zone")})`}
    />
  );
}

/** The button that clears the map. */
function ConfirmButton({ clearing }: OfClearing) {
  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  return (
    <Button
      variant="destructive"
      disabled={busy}
      onClick={() => run(() => clearMap(panel, clearing))}
    >
      {busy ? "Clearing…" : "Clear"}
    </Button>
  );
}
