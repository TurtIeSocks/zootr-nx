import type { PropsWithChildren } from "react";
import type { DevJoins, DevRoom } from "@/bindings";
import { Button } from "@/components/ui/button";
import { OptionSelect } from "@/components/ui/option-select";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import {
  dropJoins,
  dropsSaid,
  joining,
  joinZones,
  loadJoin,
  pickedOf,
} from "@/features/map-view/join-picks";
import { usePanelStore } from "@/features/map-view/panel-store";
import {
  partLabel,
  roomKey,
  useLevelMap,
  useRooms,
  useVersion,
} from "@/features/map-view/rooms-data";
import { usePutAway } from "@/features/map-view/use-put-away";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import type { JoinPicks } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The card of the zones picked to join (auto paint spec, 3), beside the
 * tools while they're on the map shown. */
export function JoinCard() {
  const joins = useShell((s) => s.pages?.joins);

  const map = useLevelMap();

  if (!joins || joins.map !== map) return null;

  return <Picked joins={joins} />;
}

/** The card once two are picked, those an undo took away left out. Escape
 * drops them. */
function Picked({ joins }: { joins: JoinPicks }) {
  const rooms = useRooms(joins.map);

  usePutAway(dropJoins);

  if (rooms.status !== "ok") return null;

  const zones = joining(rooms.data.rooms, joins.map, joins.zones);

  if (zones.length < 2) return null;

  return (
    <section
      aria-label="Join zones"
      className={cn(POPOVER_SURFACE, "flex flex-col gap-2 text-[13px]")}
    >
      <h2 className="font-medium">{zones.length} zones picked</h2>
      <RequestProvider>
        <Join joins={joins} zones={zones} rooms={rooms.data.rooms} />
      </RequestProvider>
    </section>
  );
}

/** Props for {@link Join}. */
interface JoinProps {
  joins: JoinPicks;
  zones: DevRoom[];
  /** The map's. */
  rooms: DevRoom[];
}

/** What the join would do, once that's read, or why there's none. */
function Join({ joins, zones, rooms }: JoinProps) {
  const version = useVersion();
  const would = useLoad(
    loadJoin,
    `${JSON.stringify(pickedOf(joins.map, zones))}@${version}`,
  );

  if (would.status === "loading") return <Foot />;

  const refused = would.status === "error" ? would.error : would.data.refused;

  if (would.status === "error" || refused)
    return (
      <>
        <p className="text-ink-muted">{refused}</p>
        <Foot />
      </>
    );

  return <Does joins={joins} zones={zones} rooms={rooms} does={would.data} />;
}

/** Which one is kept, what goes, and the join. */
function Does({ joins, zones, rooms, does }: JoinProps & { does: DevJoins }) {
  const { map } = joins;
  const keep =
    zones.find((z) => z.part === does.kept) ??
    zones.find((z) => roomKey({ map, ...z }) === joins.keep) ??
    zones[0];
  const drops = dropsSaid(does);

  if (!keep) return null;

  return (
    <>
      <dl className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1">
        <dt className="text-ink-faint">Keeps</dt>
        <dd>
          <Kept
            options={zones.map((z) => ({
              id: roomKey({ map, ...z }),
              label: partLabel(rooms, z.room, z.part),
            }))}
            value={roomKey({ map, ...keep })}
            named={does.kept !== null}
          />
        </dd>
        {drops && (
          <>
            <dt className="text-ink-faint">Drops</dt>
            <dd>{drops}</dd>
          </>
        )}
      </dl>
      <Foot>
        <JoinButton map={map} zones={zones} keep={keep} />
      </Foot>
    </>
  );
}

/** Props for {@link Kept}. */
interface KeptProps {
  options: { id: string; label: string }[];
  value: string;
  /** Logic uses its name, so it's the one. */
  named: boolean;
}

/** Changes which zone is kept. */
function Kept({ options, value, named }: KeptProps) {
  const busy = useBusy();

  return (
    <OptionSelect
      full
      aria-label="Zone kept"
      options={options}
      value={value}
      disabled={busy || named}
      onValueChange={(key) => useShell.setPath("pages.joins.keep", key)}
    />
  );
}

/** The button that joins them. */
function JoinButton({
  map,
  zones,
  keep,
}: Pick<JoinProps, "zones"> & { map: string; keep: DevRoom }) {
  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  return (
    <Button
      size="sm"
      disabled={busy}
      onClick={() => run(() => joinZones(panel, map, zones, keep))}
    >
      {busy ? "Joining…" : "Join"}
    </Button>
  );
}

/** The card's buttons: what's handed in, and Clear. */
function Foot({ children }: PropsWithChildren) {
  return (
    <footer className="flex justify-end gap-2">
      {children}
      <Button size="sm" variant="secondary" onClick={dropJoins}>
        Clear
      </Button>
    </footer>
  );
}
