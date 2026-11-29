import { Star } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { HOVER_ACTION, ROW, ROW_BUTTON } from "@/dev/styles";
import { cn } from "@/lib/utils";
import { useCanSend } from "@/stores/dev";

/** Props for {@link StarRow}: its main button's, plus its star's. */
interface StarRowProps extends Omit<ComponentProps<"button">, "type"> {
  star: StarButtonProps;
  /** Hover actions shown before the star. */
  actions?: ReactNode;
}

/** A list row: a main button, off while nothing can be sent to the game,
 * then its hover actions and its star. */
export function StarRow({
  star,
  actions,
  className,
  children,
  ...button
}: StarRowProps) {
  const can = useCanSend();
  return (
    <div className={cn(ROW, "group")}>
      <button
        type="button"
        disabled={!can}
        className={cn(ROW_BUTTON, className)}
        {...button}
      >
        {children}
      </button>
      {actions}
      <StarButton {...star} />
    </div>
  );
}

/** Props for {@link StarButton}. */
interface StarButtonProps {
  name: string;
  on: boolean;
  onToggle: () => void;
  shown?: boolean;
  disabled?: boolean;
}

/** Stars or unstars `name`: a row's hover action, or always shown with
 * `shown`. Gold once starred. */
export function StarButton({
  name,
  on,
  onToggle,
  shown,
  disabled,
}: StarButtonProps) {
  return (
    <button
      type="button"
      aria-label={`${on ? "Unstar" : "Star"} ${name}`}
      aria-pressed={on}
      disabled={disabled}
      onClick={onToggle}
      className={cn(
        HOVER_ACTION,
        (on || shown) && "opacity-100",
        on ? "text-gold [&_svg]:fill-gold" : "text-ink-faint",
      )}
    >
      <Star />
    </button>
  );
}
