import { Locate, LocateFixed, LocateOff } from "lucide-react";
import { useEffect } from "react";
import type { Here, MapState } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { LinkMark } from "@/features/map-view/pins";
import { step, useMode } from "@/features/map-view/use-follow";
import { levelOf, linkOn } from "@/lib/map/follow";
import { type Box, inside, type Level } from "@/lib/map/levels";

/** What the button shows in each mode: its look, icon, name and tooltip. */
const LOOKS = {
  off: {
    variant: "secondary",
    Icon: Locate,
    name: "Follow",
    tip: "Follow Link",
  },
  following: {
    variant: "default",
    Icon: LocateFixed,
    name: "Following",
    tip: "Following Link. Click to stop",
  },
  on: {
    variant: "selected",
    Icon: Locate,
    name: "Follow",
    tip: "Back to Link",
  },
} as const;

/** Where `level` draws Link's mark and which way it points, if at all. */
function markOf(state: MapState, level: Level, here: Here) {
  const at = linkOn(state, level, here);
  return at && { x: at[0], z: at[1], yaw: here.yaw ?? 0 };
}

/** The Follow button for over the map, its state in its tooltip. */
export function FollowButton() {
  const store = usePanelStore();
  const start = usePanel((s) => s.mode);
  const mode = useMode(start);
  const look = LOOKS[mode];
  const lost = usePanel((s) => s.here === null) && mode !== "off";
  const Icon = lost ? LocateOff : look.Icon;
  const press = () => {
    const { state, here } = store.getState();
    step(start, { type: "button", level: here ? levelOf(state, here) : null });
  };
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          size="icon-sm"
          variant={look.variant}
          className="shadow-md"
          aria-label={lost ? "No game" : look.name}
          aria-pressed={mode === "following"}
          onClick={press}
        >
          <Icon />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="left">
        {lost ? "No game running" : look.tip}
      </TooltipContent>
    </Tooltip>
  );
}

/** Props for {@link FollowedLink}. */
interface FollowedLinkProps {
  state: MapState;
  level: Level;
  /** Half his arrow's length. */
  r: number;
  /** The level's picture, the most the map pans to keep him in. */
  whole: Box;
  setBox: React.Dispatch<React.SetStateAction<Box>>;
}

/** Link's mark where the game has him, while Follow's on (always, on the
 * minimap), and while following, the map panned to keep him in view. Only
 * this re-renders as he moves. */
export function FollowedLink({
  state,
  level,
  r,
  whole,
  setBox,
}: FollowedLinkProps) {
  const start = usePanel((s) => s.mode);
  const bare = usePanel((s) => s.bare);
  const mode = useMode(start);
  const here = usePanel((s) => s.here);
  const link =
    (bare || mode !== "off") && here ? markOf(state, level, here) : null;
  const following = mode === "following";
  const { x: lx, z: lz } = link ?? {};
  useEffect(() => {
    // Off the picture there's nothing to see round him.
    if (!following || lx === undefined || lz === undefined) return;
    if (!inside(whole, lx, lz)) return;
    setBox((b) =>
      near(b, lx, lz) ? b : [lx - b[2] / 2, lz - b[3] / 2, b[2], b[3]],
    );
  }, [following, lx, lz, whole, setBox]);
  if (!link) return null;
  return <LinkMark x={link.x} z={link.z} yaw={link.yaw} r={r} />;
}

/** Whether `(x, z)` lies well inside `box`, a tenth of it from each edge. */
function near([left, top, w, d]: Box, x: number, z: number) {
  return inside([left + w / 10, top + d / 10, w * 0.8, d * 0.8], x, z);
}
