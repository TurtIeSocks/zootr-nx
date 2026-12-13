import { RefreshCw } from "lucide-react";
import { useMemo } from "react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { LiveRows } from "@/dev/actors-tab/live-rows";
import { ListNote } from "@/dev/shared/actors";
import { GroupHead } from "@/dev/shared/cards";
import { Ago } from "@/dev/shared/time";
import { sortRows } from "@/dev/sort";
import { useStars } from "@/dev/stars";
import { LIST } from "@/dev/styles";
import {
  type LiveRow,
  readLive,
  useActorMapLabel,
  useLiveRows,
} from "@/dev/use-live-actors";
import { cn } from "@/lib/utils";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** The starred live actors, then every one matching the search, in the
 * picked order at the last read. Or why there are none to show. */
export function LiveList() {
  const live = useLiveRows();
  const label = useActorMapLabel("Live actors");
  const sort = useUi((s) => s.dev.sort.nearby);
  const rows = useMemo(
    () =>
      live.status === "ok"
        ? sortRows(live.rows, sort, (r) => ({
            name: r.near.actor,
            tag: r.tag,
            distance: r.near.distance ?? undefined,
          }))
        : [],
    [live, sort],
  );

  return (
    <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
      <div className="sticky top-0 z-1 flex items-center bg-surface pr-1">
        <div className="min-w-0 flex-1">
          <GroupHead
            title={sort === "near" ? "Nearest First" : "A–Z"}
            count={
              live.status === "ok" ? (
                <span className="normal-case tracking-normal">
                  read <ReadAgo />
                </span>
              ) : undefined
            }
          />
        </div>
        <LiveButton />
      </div>
      {live.status === "ok" && <StarredRows map={live.map} rows={rows} />}
      <ul aria-label={label}>
        {live.status === "ok" ? (
          <LiveRows rows={rows} map={live.map} />
        ) : (
          <ListNote>
            {live.status === "error" ? live.error : "Reading the actors…"}
          </ListNote>
        )}
      </ul>
    </div>
  );
}

function StarredRows({ map, rows }: { map: string; rows: LiveRow[] }) {
  const { list } = useStars("actors");

  const starred = useMemo(
    () => rows.filter((r) => list.includes(r.near.hash)),
    [rows, list],
  );

  if (starred.length === 0) return null;

  return (
    <>
      <GroupHead title="Starred" count={starred.length} />
      <ul aria-label="Starred live actors">
        <LiveRows rows={starred} map={map} />
      </ul>
    </>
  );
}

function LiveButton() {
  const disabled = useDev((s) => !s.ready);

  return (
    <GhostIconButton
      aria-label="Refresh"
      disabled={disabled}
      onClick={() => void readLive()}
    >
      <RefreshCw />
    </GhostIconButton>
  );
}

/** How long ago the last read came. */
function ReadAgo() {
  const at = useDev((s) => s.live.at);
  return <Ago at={at} />;
}
