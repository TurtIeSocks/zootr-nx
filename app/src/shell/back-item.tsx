import { ArrowLeft } from "lucide-react";
import type { ReactNode } from "react";
import { go, type Place } from "@/stores/shell";

/** Props for {@link BackItem}. */
interface BackItemProps {
  to: Place;
  /** The page it goes back to, in words. */
  children: ReactNode;
}

/** The way back out of what is open, at the top of its sidebar. */
export function BackItem({ to, children }: BackItemProps) {
  return (
    <button
      type="button"
      onClick={() => go(to)}
      className="flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:text-ink-muted"
    >
      <ArrowLeft aria-hidden />
      {children}
    </button>
  );
}
