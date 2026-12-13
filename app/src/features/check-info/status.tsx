import type { Age, Row } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { hintText, kindOf, statusLabel } from "@/lib/checks/rows";
import { LOOKS } from "@/lib/checks/status-looks";
import { cn } from "@/lib/utils";

/** Props for {@link StatusIcon}. */
interface StatusIconProps {
  row: Row;
}

/** A check's status as its circle. A ticked check is done whatever logic
 * last said. */
export function StatusIcon({ row }: StatusIconProps) {
  const status = row.checked ? "done" : row.status;
  const { icon: Icon, className } = LOOKS[kindOf(status)];
  const label = statusLabel(status);
  return label ? (
    <Icon className={cn("size-4", className)} aria-label={label} />
  ) : (
    <Icon className={cn("size-4", className)} aria-hidden />
  );
}

/** Props for {@link RoomBadges}. */
interface RoomBadgesProps {
  row: Row;
}

/** Who checked a check when the game didn't, "Room" or "By hand", and
 * "AP hint" while a room hint points at it. */
export function RoomBadges({ row }: RoomBadgesProps) {
  return (
    <>
      {row.by === "Hand" && (
        <Tip tip="Marked got by hand, not seen in your game" focusable>
          <Badge shape="square">By hand</Badge>
        </Tip>
      )}
      {row.by === "Room" && (
        <Tip
          tip="Checked in the room (!collect or !release), not in your game"
          focusable
        >
          <Badge variant="ap" shape="square">
            Room
          </Badge>
        </Tip>
      )}
      {row.hint && (
        <Tip tip={hintText(row.hint)} focusable>
          <Badge variant="ap" shape="square">
            AP hint
          </Badge>
        </Tip>
      )}
    </>
  );
}

/** Props for {@link HintLine}. */
interface HintLineProps {
  row: Row;
  className?: string;
}

/** The room's hint at a check, in words, while it has one. */
export function HintLine({ row, className }: HintLineProps) {
  if (!row.hint) return null;
  return (
    <p className={cn("text-ap-ink text-xs", className)}>{hintText(row.hint)}</p>
  );
}

/** Props for {@link AgeBadge}. */
interface AgeBadgeProps {
  age: Age | null;
  /** The other age, when Link must do something as it first. */
  first: Age | null;
}

/** C or A on a check only one age can get, or "C→A" (child first, then
 * adult) or "A→C" when it needs the other age first. */
export function AgeBadge({ age, first }: AgeBadgeProps) {
  if (first) {
    const then = first === "Child" ? "Adult" : "Child";
    const as = first === "Child" ? "a child" : "an adult";
    return (
      <Tip tip={`Needs something done as ${as} first`} focusable>
        <Badge shape="square">
          <span aria-hidden>{`${first[0]}→${then[0]}`}</span>
          <span className="sr-only">
            {first} first, then {then.toLowerCase()}
          </span>
        </Badge>
      </Tip>
    );
  }
  if (!age) return null;
  return (
    <Tip tip={`Only ${age.toLowerCase()} Link can get this`} focusable>
      <Badge shape="square">
        <span aria-hidden>{age[0]}</span>
        <span className="sr-only">{age} only</span>
      </Badge>
    </Tip>
  );
}
