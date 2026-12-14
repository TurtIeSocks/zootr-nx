import { ArrowUpRight } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { Tip } from "@/components/tip";

/** Props for {@link Item}. */
interface ItemProps extends Omit<ComponentProps<"button">, "children"> {
  icon: ReactNode;
  /** Said at the trailing edge. */
  hint?: string;
  /** Leaves the app, which an arrow says. */
  external?: boolean;
  /** Why it can't act now: it stays hoverable and its click does nothing. */
  why?: ReactNode;
  children: string;
}

/** One line of the menu. */
export function Item({
  icon,
  hint,
  external,
  why,
  onClick,
  children,
  ...props
}: ItemProps) {
  const blocked = why != null && why !== false && why !== "";

  return (
    <Tip tip={blocked ? why : null}>
      <button
        type="button"
        aria-disabled={blocked || undefined}
        onClick={blocked ? undefined : onClick}
        className="flex h-[30px] w-full cursor-pointer items-center gap-2 rounded-sm px-2 text-left text-[13px] text-ink transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover aria-disabled:cursor-not-allowed aria-disabled:opacity-45 [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:text-ink-muted"
        {...props}
      >
        {icon}
        {children}
        {hint && <span className="ml-auto text-ink-faint text-xs">{hint}</span>}
        {external && (
          <ArrowUpRight
            aria-hidden
            className="ml-auto size-3! text-ink-faint!"
          />
        )}
      </button>
    </Tip>
  );
}
