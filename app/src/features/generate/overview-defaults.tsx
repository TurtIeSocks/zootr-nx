import { SwitchField } from "@/components/toggle-field";
import type { OverviewPlace } from "@/stores/moments-play";
import { useShell } from "@/stores/shell";

/** The build overview's Show Defaults Too. Subscribes to the switch. */
export function OverviewDefaults({ spot }: { spot: OverviewPlace }) {
  const on = useShell(
    (s) => s.play?.generate?.overview?.[spot]?.defaults ?? false,
  );

  return (
    <SwitchField
      id="show-defaults"
      label="Show Defaults Too"
      checked={on}
      onChange={(v) =>
        useShell.setPath(`play.generate.overview.${spot}.defaults`, v)
      }
    />
  );
}
