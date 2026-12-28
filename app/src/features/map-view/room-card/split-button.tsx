import { Scissors } from "lucide-react";
import type { DevRoom } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { openSplit } from "@/features/map-view/split-tool";
import { useThree } from "@/features/map-view/use-three";

/** Props for {@link SplitButton}. */
interface SplitButtonProps {
  map: string;
  /** The zone the card shows. */
  room: DevRoom;
}

/** Starts splitting the zone in two along a line clicked across it, on the
 * 3D map alone. */
export function SplitButton({ map, room }: SplitButtonProps) {
  const three = useThree();

  return (
    <Tip
      tip={
        three
          ? "Click a line across the zone to make two of it"
          : "Show the map in 3D first: the line goes on its ground"
      }
      wrap
    >
      <Button
        size="sm"
        variant="secondary"
        className="h-6 px-2 text-xs"
        disabled={!three || !room.drawn}
        onClick={() => openSplit(map, room)}
      >
        <Scissors /> Split
      </Button>
    </Tip>
  );
}
