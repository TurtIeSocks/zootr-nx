import type { Row } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { hintText } from "@/lib/checks/rows";

/** Props for {@link RoomBadges}. */
interface RoomBadgesProps {
  row: Row;
}

/** Who checked a check when the game didn't, "Room" or "By hand", and
 * "AP hint" while a room hint points at it. */
export function RoomBadges({ row }: RoomBadgesProps) {
  return (
    <>
      {row.by === "Hand" && (
        <Tip tip="Marked got by hand, not seen in your game" focusable>
          <Badge shape="square">By hand</Badge>
        </Tip>
      )}
      {row.by === "Room" && (
        <Tip
          tip="Checked in the room (!collect or !release), not in your game"
          focusable
        >
          <Badge variant="ap" shape="square">
            Room
          </Badge>
        </Tip>
      )}
      {row.hint && (
        <Tip tip={hintText(row.hint)} focusable>
          <Badge variant="ap" shape="square">
            AP hint
          </Badge>
        </Tip>
      )}
    </>
  );
}
