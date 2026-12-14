import { RefreshCw } from "lucide-react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { cn } from "@/lib/utils";
import { LiveActor } from "@/routes/dev/actors-tab/live-actor";
import { ShownRows, StarredRows } from "@/routes/dev/shared/actors";
import { GroupHead } from "@/routes/dev/shared/cards";
import { Ago } from "@/routes/dev/shared/time";
import { LIST } from "@/routes/dev/styles";
import {
  type LiveRow,
  readLive,
  useLiveRows,
} from "@/routes/dev/use-live-actors";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** The starred live actors, then every one matching the search, in the
 * picked order at the last read. Or why there are none to show. */
export function LiveList() {
  return (
    <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
      <div className="sticky top-0 z-1 flex items-center bg-surface pr-1">
        <div className="min-w-0 flex-1">
          <LiveTitle />
        </div>
        <LiveButton />
      </div>
      <StarredLive />
      <ShownLive />
    </div>
  );
}

const liveRow = (row: LiveRow) => (
  <li key={row.near.hash}>
    <LiveActor row={row} />
  </li>
);

function StarredLive() {
  const view = useLiveRows(true);

  return (
    <StarredRows view={view} what="Live actors">
      {liveRow}
    </StarredRows>
  );
}

function ShownLive() {
  const view = useLiveRows(false);

  return (
    <ShownRows view={view} what="Live actors" reading="Reading the actors…">
      {liveRow}
    </ShownRows>
  );
}

/** The list's order, and how long ago it was read once it has been. */
function LiveTitle() {
  const near = useUi((s) => s.dev.sort.nearby === "near");
  const read = useDev((s) => s.live.read.status === "ok");

  return (
    <GroupHead
      title={near ? "Nearest First" : "A–Z"}
      count={
        read ? (
          <span className="normal-case tracking-normal">
            read <ReadAgo />
          </span>
        ) : undefined
      }
    />
  );
}

/** Reads the live actors again, once the game can be read. */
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
