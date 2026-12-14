import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** A faint line under a setting, after its icon, saying how another
 * setting holds it. */
export function Hint({
  icon: Icon,
  children,
}: {
  icon: LucideIcon;
  children: ReactNode;
}) {
  return (
    <p className="mt-1.5 flex items-center gap-1 text-ink-faint text-xs">
      <Icon className="size-3" />
      {children}
    </p>
  );
}
