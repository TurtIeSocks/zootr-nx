import type { SettingDef } from "@/bindings";
import { useShell } from "@/stores/shell";

/** Props for {@link StepCount}. */
interface StepCountProps {
  def: SettingDef;
  group: string;
}

/** The open card's count for `group`. Subscribes to it. */
export function StepCount({ def, group }: StepCountProps) {
  const n = useShell(
    (s) => s.settings?.goal?.[def.id]?.edit?.card.groups[group],
  );

  return (
    <span className="w-4 text-center text-ink tabular-nums">{n ?? 0}</span>
  );
}
