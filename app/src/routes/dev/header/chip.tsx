import type { LucideIcon } from "lucide-react";
import { useCanSend } from "@/stores/dev";

/** An icon button of the header that is on or off, and waits while a
 * request runs. */
export function Chip({
  label,
  icon: Icon,
  on,
  onClick,
}: {
  label: string;
  icon: LucideIcon;
  on: boolean;
  onClick: () => void;
}) {
  const can = useCanSend();

  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={on}
      disabled={!can}
      onClick={onClick}
      className="inline-flex size-7 cursor-pointer items-center justify-center rounded-md border border-line-strong bg-surface text-ink-muted transition-colors duration-(--duration-fast) enabled:hover:bg-surface-hover disabled:cursor-not-allowed disabled:opacity-45 aria-pressed:border-transparent aria-pressed:bg-primary-soft aria-pressed:text-primary-ink [&_svg]:size-3.5 [&_svg]:shrink-0"
    >
      <Icon aria-hidden />
    </button>
  );
}
