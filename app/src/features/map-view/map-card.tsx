import { use, useMemo } from "react";
import {
  POPOVER_SURFACE,
  Popover,
  PopoverAnchor,
  PopoverContent,
} from "@/components/ui/popover";
import { FlatCards } from "@/features/map-view/flat-cards";
import { cn } from "@/lib/utils";

/** Props for {@link MapCard}. */
export interface MapCardProps {
  /** The mark or list entry it sits beside. */
  anchor: Element | null;
  onClose: () => void;
  /** The pointer came onto it, or left it. */
  onEnter?: () => void;
  onLeave?: () => void;
}

/** Props for {@link MapCard}'s shell. */
interface ShellProps extends MapCardProps {
  label: string;
  className?: string;
  children: React.ReactNode;
}

/** A card beside a mark on the map, which follows it as the map pans. */
export function MapCard({
  anchor,
  onClose,
  onEnter,
  onLeave,
  label,
  className,
  children,
}: ShellProps) {
  const flat = use(FlatCards);

  const at = useMemo(() => ({ current: anchor }), [anchor]);

  if (flat)
    return (
      <section
        aria-label={label}
        className={cn(POPOVER_SURFACE, "text-[13px]", className)}
        // As tall as its content, up to the room it's given.
        style={{ maxHeight: "var(--room, 100%)" }}
      >
        {children}
      </section>
    );

  if (!anchor) return null;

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
        // Nor is one on an outline being drawn, which this card holds.
        onInteractOutside={(e) => {
          if (
            e.target instanceof Element &&
            e.target.closest("[data-pin], [data-outline-draft]")
          )
            e.preventDefault();
        }}
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onPointerEnter={onEnter}
        onPointerLeave={onLeave}
        aria-label={label}
        className={cn("text-[13px]", className)}
      >
        {children}
      </PopoverContent>
    </Popover>
  );
}
