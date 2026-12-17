import { Star } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import type { GameOptions } from "@/bindings";
import { NameField } from "@/components/name-field";
import { Tip } from "@/components/tip";
import { cn } from "@/lib/utils";
import { useStar } from "@/routes/dev/stars";
import { HOVER_ACTION, ROW, ROW_BUTTON } from "@/routes/dev/styles";
import { useCanSend, useDev } from "@/stores/dev";
import { type DevStars, useUi } from "@/stores/ui";

/** Props for a row's main button. */
type RowButtonProps = Omit<ComponentProps<"button">, "type">;

/** Props for {@link StarRow}: its main button's, plus its star's. */
interface StarRowProps extends RowButtonProps {
  star: StarButtonProps;
  /** What hovering the main button says. */
  tip?: ReactNode;
  /** Hover actions shown before the star. */
  actions?: ReactNode;
}

/** A list row: its main button, then its hover actions and its star. */
export function StarRow({ star, tip, actions, ...button }: StarRowProps) {
  return (
    <div className={cn(ROW, "group")}>
      <Tip tip={tip} lazy>
        <RowButton {...button} />
      </Tip>
      {actions}
      <StarButton {...star} />
    </div>
  );
}

/** A row's main button, off while nothing can be sent to the game. */
function RowButton({ className, ...button }: RowButtonProps) {
  const can = useCanSend();

  return (
    <button
      type="button"
      disabled={!can}
      className={cn(ROW_BUTTON, className)}
      {...button}
    />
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

/** Where a starred field keeps what's typed in it. */
type NamePath = "dev.quest.challenge" | "dev.set.name";

/** The game's names of each kind a name field suggests. */
const NAMES = {
  values: (o: GameOptions) => o.names,
};

/** Each kind's field: what an empty one's star says it would star, and
 * whether the game has a name. */
const FIELDS: Record<
  Kind,
  { noun: string; has: (o: GameOptions, name: string) => boolean }
> = {
  quests: { noun: "a quest", has: (o, name) => Object.hasOwn(o.quests, name) },
  values: {
    noun: "a GameData name",
    has: (o, name) => o.names.includes(name),
  },
};

/** Props for {@link StarredField} and {@link FieldStar}: the kind of name,
 * and where the field keeps it. */
interface FieldProps<K extends Kind = Kind> {
  kind: K;
  path: NamePath;
}

/** A name field suggesting the game's names of `kind`, the starred ones
 * first. */
export function StarredField({
  kind,
  path,
  label,
}: FieldProps<keyof typeof NAMES> & { label: string }) {
  const names = useDev((s) => NAMES[kind](s.options));
  const [value, setValue] = useUi.usePath(path);
  const first = useUi((s) => s.dev.stars[kind]);

  return (
    <NameField
      label={label}
      names={names}
      value={value}
      onChange={setValue}
      first={first}
    />
  );
}

/** The star after a name field: stars what's typed once the game has it,
 * and unstars a starred one. */
export function FieldStar({ kind, path }: FieldProps) {
  const [value] = useUi.usePath(path);

  const name = value.trim();

  const known = useDev((s) => FIELDS[kind].has(s.options, name));

  const { on, toggle } = useStar(kind, name);

  return (
    <div className="flex h-8 shrink-0 items-center [&_svg]:size-3.5">
      <StarButton
        shown
        name={name || FIELDS[kind].noun}
        on={on}
        disabled={!on && !known}
        onToggle={toggle}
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
