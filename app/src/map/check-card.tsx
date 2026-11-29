import { useMemo } from "react";
import type { Row } from "@/bindings";
import { CheckInfo } from "@/checks/detail";
import {
  Popover,
  PopoverAnchor,
  PopoverContent,
} from "@/components/ui/popover";

/** Props for {@link CheckCard}. */
interface CheckCardProps {
  row: Row | undefined;
  /** The mark or list entry it sits beside. */
  anchor: Element | null;
  /** Clicked, so it stays and offers to close, where hovered it goes
   * once the pointer leaves. */
  pinned: boolean;
  onClose: () => void;
  /** The pointer came onto it, or left it. */
  onEnter?: () => void;
  onLeave?: () => void;
}

/** A check's details in a card beside its mark, for the map. */
export function CheckCard({
  row,
  anchor,
  pinned,
  onClose,
  onEnter,
  onLeave,
}: CheckCardProps) {
  const at = useMemo(() => ({ current: anchor }), [anchor]);
  if (!row || !anchor) return null;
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
        // A press on a pin isn't outside: its click pins this card, or
        // moves it to that pin, where closing first would undo the click.
        onInteractOutside={(e) => {
          if (e.target instanceof Element && e.target.closest("[data-pin]"))
            e.preventDefault();
        }}
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onPointerEnter={onEnter}
        onPointerLeave={onLeave}
        aria-label={pinned ? "Check detail" : "Check preview"}
        className="max-h-80 w-96 overflow-auto text-[13px]"
      >
        <CheckInfo row={row} onClose={pinned ? onClose : undefined} />
      </PopoverContent>
    </Popover>
  );
}
