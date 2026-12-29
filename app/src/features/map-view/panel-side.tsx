import { closeCard, pickOf } from "@/features/map-view/dev-picks";
import { usePanel } from "@/features/map-view/panel-store";
import { RoomCard } from "@/features/map-view/room-card";
import { useLevelMap } from "@/features/map-view/rooms-data";
import { otherAgeMap } from "@/features/map-view/shown-area";
import { useCarried } from "@/features/map-view/use-carried";
import { useChecks } from "@/stores/checks";

/** Beside the map (draw the logic spec, 2): in dev mode the card of the
 * room, area, zone, door, switch or warning sign picked on the map shown, in
 * place of `children`, the checks list. It needs no mark on the map to stand by, so a room opens
 * whichever layers are on, and never covers the map. A change of age
 * takes it to the other age's map. */
export function PanelSide({ children }: { children?: React.ReactNode }) {
  const picked = useChecks((s) => s.picked);

  const dev = usePanel((s) => s.dev.on);
  const bare = usePanel((s) => s.bare);
  const map = useLevelMap();
  const other = usePanel(otherAgeMap);

  const pick = dev && !bare ? pickOf(picked) : null;
  const carried = !!pick && pick.map === other;

  useCarried(carried ? pick : null);

  if (!pick || (pick.map !== map && !carried)) return children;

  return <RoomCard pick={pick} onClose={closeCard} />;
}
