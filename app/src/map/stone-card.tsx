import { useMemo } from "react";
import type { Stone } from "@/bindings";
import { ReadButton } from "@/checks/hint-rows";
import { stoneText } from "@/checks/stones";
import { RequestError } from "@/components/request-error";
import {
  Popover,
  PopoverAnchor,
  PopoverContent,
} from "@/components/ui/popover";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link StoneCard}. */
interface StoneCardProps {
  stone: Stone | undefined;
  /** The stone's mark. */
  anchor: Element | null;
  onClose: () => void;
  /** The pointer came onto it, or left it. */
  onEnter?: () => void;
  onLeave?: () => void;
}

/** A gossip stone in a card beside its mark: "Read it" until read, then its
 * hint and "Mark unread", or "Read in the game". */
export function StoneCard({
  stone,
  anchor,
  onClose,
  onEnter,
  onLeave,
}: StoneCardProps) {
  const at = useMemo(() => ({ current: anchor }), [anchor]);
  if (!stone || !anchor) return null;
  return (
    <Popover open onOpenChange={(open) => !open && onClose()}>
      <PopoverAnchor virtualRef={at} />
      <PopoverContent
        side="right"
        align="start"
        sideOffset={10}
        collisionPadding={12}
        // The map pans and zooms under it: it follows its mark each frame.
        updatePositionStrategy="always"
        onInteractOutside={(e) => {
          if (e.target instanceof Element && e.target.closest("[data-pin]"))
            e.preventDefault();
        }}
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onPointerEnter={onEnter}
        onPointerLeave={onLeave}
        aria-label="Gossip stone"
        className="flex w-72 flex-col items-start gap-2 text-[13px]"
      >
        <RequestProvider>
          {stone.hint ? (
            <p className="font-semibold text-ap-ink">{stoneText(stone.hint)}</p>
          ) : (
            <p className="font-semibold">Gossip stone</p>
          )}
          <ReadButton stone={stone} />
          <RequestError />
        </RequestProvider>
      </PopoverContent>
    </Popover>
  );
}
