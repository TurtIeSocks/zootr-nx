import { cn } from "@/lib/utils";

/** The app's name, set in its display face. */
export const Wordmark = ({ className }: { className?: string }) => (
  <span className={cn("type-display-sm text-ink", className)}>
    zootr<span className="text-primary-ink">-nx</span>
  </span>
);
