import { Rotate3d, Video } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { linkLevel, step, useMode } from "@/features/map-view/use-follow";
import { useUi } from "@/stores/ui";

/** What the button shows for each choice, its tooltip, and what a click
 * picks. */
const LOOKS = {
  off: {
    Icon: Video,
    tip: "Turn and tilt with the game's camera",
    next: "tilt",
  },
  tilt: {
    Icon: Rotate3d,
    tip: "Turning and tilting with the game's camera. Click to only turn",
    next: "turn",
  },
  turn: {
    Icon: Video,
    tip: "Turning with the game's camera. Click to stop",
    next: "off",
  },
} as const;

/** Turns and tilts the 3D map with the game's camera, only turns it, or neither, while
 * Follow is on. Once she's moved the map by hand, a click takes it back
 * up, and Follow with it. */
export function TurnButton() {
  const turns = useUi((s) => s.mapTurns);

  const store = usePanelStore();
  const start = usePanel((s) => s.mode);
  const mode = useMode(start);

  const { Icon, tip, next } = LOOKS[turns];
  const off = mode === "off";
  const letGo = mode === "on" && turns !== "off";
  const on = mode === "following" && turns !== "off";

  const press = () => {
    if (!letGo) useUi.setPath("mapTurns", next);
    if (mode === "on")
      step(start, { type: "back", level: linkLevel(store.getState()) });
  };

  return (
    <TipButton
      label="Turn with the game"
      pressed={on}
      variant={on ? "default" : letGo ? "selected" : "secondary"}
      className="absolute right-24 bottom-3 z-10 rounded-full shadow-md"
      disabled={off}
      tip={
        off
          ? "Follow Link first: the map turns about him"
          : letGo
            ? "Back to the game's camera"
            : tip
      }
      onClick={press}
    >
      <Icon />
    </TipButton>
  );
}
