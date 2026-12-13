import { Star } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { useStars } from "@/dev/stars";
import { HOVER_ACTION, ROW, ROW_BUTTON } from "@/dev/styles";
import { cn } from "@/lib/utils";
import { useCanSend } from "@/stores/dev";
import type { DevStars } from "@/stores/ui";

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

/** Name kinds a field stars. */
export type Kind = Exclude<keyof DevStars, "actors">;

/** What an empty field's star says it would star. */
const NOUN: Record<Kind, string> = {
  items: "an item",
  quests: "a quest",
  values: "a GameData name",
};

/** The star after a name field: stars what's typed once the list has it,
 * and unstars a starred one. */
export function FieldStar({
  kind,
  value,
  names,
}: {
  kind: Kind;
  value: string;
  names: string[];
}) {
  const stars = useStars(kind);
  const name = value.trim();
  const on = stars.has(name);
  return (
    <div className="flex h-8 shrink-0 items-center [&_svg]:size-3.5">
      <StarButton
        shown
        name={name || NOUN[kind]}
        on={on}
        disabled={!on && !names.includes(name)}
        onToggle={() => stars.toggle(name)}
      />
    </div>
  );
}

/** A field's row of quick picks under it, after its title. */
export function PickRow({
  title,
  children,
}: {
  title: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
      <span className="flex items-center gap-1 text-ink-faint text-xs">
        {title}
      </span>
      {children}
    </div>
  );
}
