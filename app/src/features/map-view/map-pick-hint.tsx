import { FootHint } from "@/features/map-view/foot-hint";
import { dropMapPick } from "@/features/map-view/map-pick";
import { usePanel } from "@/features/map-view/panel-store";
import { useLevelMap } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

const stop = () => dropMapPick();

const ASKS = {
  switch: "Click the switch, on any floor.",
  part: "Click a room or zone, on any floor.",
};

/** What the card open asks a click for, at the map's foot. */
export function MapPickHint() {
  const map = useShell((s) => s.pages?.mapPick?.map);
  const want = useShell((s) => s.pages?.mapPick?.want);

  const dev = usePanel((s) => s.dev.on && !s.bare);
  const shown = useLevelMap();

  if (!want || !dev || map !== shown) return null;

  return <FootHint onEscape={stop}>{ASKS[want]}</FootHint>;
}
