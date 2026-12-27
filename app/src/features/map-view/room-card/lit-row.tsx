import { type ReactNode, useEffect, useRef } from "react";
import { dim, type Lit, light } from "@/features/map-view/lit";
import { usePanelStore } from "@/features/map-view/panel-store";
import { cn } from "@/lib/utils";

/** Props for {@link LitRow}. */
interface LitRowProps {
  /** What it names on the map. */
  lit: Lit;
  /** Brings itself into view, then calls `onShown`. */
  show?: boolean;
  onShown?: () => void;
  className?: string;
  children: ReactNode;
}

/** A row of one of the card's lists, which lights what it names on the map
 * while the pointer or the focus is in it. */
export function LitRow({
  lit,
  show = false,
  onShown,
  className,
  children,
}: LitRowProps) {
  const store = usePanelStore();
  const row = useRef<HTMLLIElement>(null);

  // A row that goes while it's lit has no leave.
  useEffect(() => () => dim(store, lit), [store, lit]);

  useEffect(() => {
    if (!show) return;
    row.current?.scrollIntoView({ block: "nearest" });
    onShown?.();
  }, [show, onShown]);

  return (
    <li
      ref={row}
      className={cn("-mx-1 rounded px-1 hover:bg-hover", className)}
      onPointerEnter={() => light(store, lit)}
      onPointerLeave={() => dim(store, lit)}
      onFocus={() => light(store, lit)}
      onBlur={() => dim(store, lit)}
    >
      {children}
    </li>
  );
}
