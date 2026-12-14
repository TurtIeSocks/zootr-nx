import { ArrowDownUp, Eye, Locate, LocateFixed, RefreshCw } from "lucide-react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import { type Choices, PickMenu } from "@/routes/dev/actors-tab/pick-menu";
import { TeleportSpot } from "@/routes/dev/shared/actors";
import { takeLink } from "@/routes/dev/use-actors";
import { readLive, showAll } from "@/routes/dev/use-live-actors";
import { send, useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Each order and what the menu calls it. */
const ORDERS: Choices = [
  { id: "distance", label: "Distance" },
  { id: "az", label: "A–Z" },
  { id: "visibility", label: "Visibility" },
];

/** Which placements show, and what the menu calls each. */
const SHOWS: Choices = [
  { id: "all", label: "All" },
  { id: "loaded", label: "Loaded" },
  { id: "hidden", label: "Hidden" },
];

/** Under the search: the side a warp lands on, then the order, which
 * placements show, Follow and a read now. */
export function ListControls() {
  return (
    <div className="flex items-center gap-2">
      <TeleportSpot />
      <div className="ml-auto flex items-center gap-1">
        <PickMenu
          path="dev.actors.sort"
          what="Sort"
          icon={ArrowDownUp}
          choices={ORDERS}
        />
        <PickMenu path="dev.actors.show" what="Show" icon={Eye} choices={SHOWS}>
          <ResetHidden />
        </PickMenu>
        <FollowButton />
        <RefreshButton />
      </div>
    </div>
  );
}

/** Shows every actor the panel hid, on every map. Off while none is. */
function ResetHidden() {
  const none = useDev((s) => s.live.hidden.length === 0);

  const can = useCanSend();

  return (
    <DropdownMenuItem
      disabled={!can || none}
      onSelect={() => send("hide", "show every hidden actor", showAll)}
    >
      Reset Hidden
    </DropdownMenuItem>
  );
}

/** Reads the live actors and Link's place every few seconds while on,
 * kept between visits: the map's Follow look, an icon alone. */
function FollowButton() {
  const follow = useUi((s) => s.dev.actors.follow);

  const Icon = follow ? LocateFixed : Locate;

  return (
    <Tip tip={follow ? "Following Link. Click to stop" : "Follow Link"}>
      <Button
        size="icon-xs"
        variant={follow ? "default" : "ghost"}
        aria-label="Follow"
        aria-pressed={follow}
        onClick={() => useUi.setPath("dev.actors.follow", !follow)}
      >
        <Icon />
      </Button>
    </Tip>
  );
}

/** Reads the live actors and where Link stands again, once the game can
 * be read. */
function RefreshButton() {
  const ready = useDev((s) => s.ready);

  return (
    <Tip tip="Read the actors and their distances again">
      <GhostIconButton
        aria-label="Refresh"
        disabled={!ready}
        onClick={() => {
          takeLink();
          void readLive();
        }}
      >
        <RefreshCw />
      </GhostIconButton>
    </Tip>
  );
}
