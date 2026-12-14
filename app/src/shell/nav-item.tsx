import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** Props for {@link NavItem}. */
interface NavItemProps {
  icon: LucideIcon;
  label: string;
  current: boolean;
  onClick: () => void;
  /** Trailing meta: a count, a dot or a badge. */
  children?: ReactNode;
}

export function NavItem({
  icon: Icon,
  label,
  current,
  onClick,
  children,
}: NavItemProps) {
  return (
    <button
      type="button"
      aria-current={current ? "page" : undefined}
      onClick={onClick}
      className={cn(
        "flex h-8 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-left font-medium text-[13.5px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-sidebar-hover [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:stroke-[1.75] [&>svg]:text-ink-muted",
        current &&
          "bg-surface shadow-[var(--shadow-xs),0_0_0_1px_var(--line)] hover:bg-surface [&>svg]:text-primary-ink",
      )}
    >
      <Icon />
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {children}
    </button>
  );
}
