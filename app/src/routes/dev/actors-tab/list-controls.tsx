import { Eye, RefreshCw } from "lucide-react";
import { GhostIconButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { SwitchField } from "@/components/toggle-field";
import { SortMenu } from "@/routes/dev/actors-tab/sort-menu";
import { TeleportSpot } from "@/routes/dev/shared/actors";
import { readLink } from "@/routes/dev/use-actors";
import { readLive, showAll } from "@/routes/dev/use-live-actors";
import { send, useCanSend, useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Under the search: the side a warp lands on, then the order, Follow,
 * a read now, and showing every hidden actor. */
export function ListControls() {
  return (
    <div className="flex items-center gap-2">
      <TeleportSpot />
      <div className="ml-auto flex items-center gap-1">
        <SortMenu />
        <FollowSwitch />
        <RefreshButton />
        <ShowAllButton />
      </div>
    </div>
  );
}

/** Reads the live actors and Link's place every few seconds while on,
 * kept between visits. */
function FollowSwitch() {
  const [follow, setFollow] = useUi.usePath("dev.actors.follow");

  return (
    <SwitchField
      id="actors-follow"
      label="Follow"
      labelClassName="text-xs"
      checked={follow}
      onChange={setFollow}
    />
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
        onClick={() => void Promise.all([readLive(), readLink()])}
      >
        <RefreshCw />
      </GhostIconButton>
    </Tip>
  );
}

/** Shows every actor hidden, on every map. Off while none is. */
function ShowAllButton() {
  const none = useDev((s) => s.live.hidden.length === 0);

  const can = useCanSend();

  return (
    <Tip tip="Show every hidden actor" wrap>
      <GhostIconButton
        aria-label="Show all"
        disabled={!can || none}
        onClick={() => send("hide", "show every hidden actor", showAll)}
      >
        <Eye />
      </GhostIconButton>
    </Tip>
  );
}
