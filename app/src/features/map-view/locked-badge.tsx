import type { ComponentProps } from "react";
import { Badge } from "@/features/map-view/badge";
import { useChecks } from "@/stores/checks";

/** Props for {@link LockedBadge}. */
interface LockedBadgeProps
  extends Omit<ComponentProps<typeof Badge>, "locked"> {
  /** The game map behind it, at the age shown. */
  map: string | null | undefined;
  age: 0 | 1;
}

/** A {@link Badge} with a padlock while logic says Link can't get into its
 * map at `age`. It subscribes to the maps out of reach at that age. */
export function LockedBadge({ map, age, label, ...badge }: LockedBadgeProps) {
  const unreached = useChecks((s) => s.unreached[age]);

  const locked = !!map && unreached.includes(map);

  return (
    <Badge
      {...badge}
      locked={locked}
      label={locked ? `${label}, out of reach` : label}
    />
  );
}
