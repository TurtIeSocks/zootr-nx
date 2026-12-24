import { usePanel } from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { closeCard, roomOf, useLevelMap } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";

/** Beside the map (draw the logic spec, 2): in dev mode the card of the
 * room, area or zone picked on the map shown, in place of `children`, the
 * checks list. It needs no mark on the map to stand by, so a room opens
 * whichever layers are on, and never covers the map. */
export function PanelSide({ children }: { children?: React.ReactNode }) {
  const picked = useChecks((s) => s.picked);

  const dev = usePanel((s) => s.dev.on);
  const bare = usePanel((s) => s.bare);
  const map = useLevelMap();

  const at = dev && !bare && picked ? roomOf(picked) : null;

  if (!at || at.map !== map) return children;

  return <RoomCard at={at} onClose={closeCard} />;
}
