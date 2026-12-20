import { X } from "lucide-react";
import { commands, type DevRoom } from "@/bindings";
import { Button } from "@/components/ui/button";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { call } from "@/lib/api";

/** Props for {@link CardHead}. */
interface CardHeadProps {
  heading: string;
  /** The part shown, none where the map has no such part. */
  room: DevRoom | undefined;
  /** How many of its entries she hasn't confirmed. */
  unreviewed: number;
  onClose?: () => void;
}

/** The card's title, how many of its entries are unreviewed with a button
 * that marks the whole room reviewed, and its close. */
export function CardHead({
  heading,
  room,
  unreviewed,
  onClose,
}: CardHeadProps) {
  return (
    <header className="flex items-center gap-2">
      <h2 className="font-medium">{heading}</h2>
      {unreviewed > 0 && (
        <span className="text-[11px] text-gold-ink">
          {unreviewed} unreviewed
        </span>
      )}
      {room?.drawn && unreviewed > 0 && (
        <WriteButton
          className="h-6 px-1.5 text-[11px]"
          write={() =>
            call(commands.devReview({ kind: "room", leaf: room.leaf }))
          }
        >
          Mark the room reviewed
        </WriteButton>
      )}
      <Button
        size="icon-sm"
        variant="ghost"
        className="-my-1.5 -mr-1 ml-auto size-6"
        aria-label="Close room detail"
        onClick={onClose}
      >
        <X />
      </Button>
    </header>
  );
}
