import { Gem, Heart, type LucideIcon, Sparkle } from "lucide-react";
import type { DevSwitches } from "@/bindings";
import { Tip } from "@/components/tip";
import { Chip } from "@/routes/dev/header/chip";
import { send, setSwitches, useDev } from "@/stores/dev";

/** Each dev switch, its chip's label and icon, and what it does. */
const SWITCHES: {
  name: keyof DevSwitches;
  label: string;
  icon: LucideIcon;
  tip: string;
}[] = [
  { name: "health", label: "Health", icon: Heart, tip: "Keeps hearts full" },
  { name: "magic", label: "Magic", icon: Sparkle, tip: "Keeps magic full" },
  {
    name: "resources",
    label: "Resources",
    icon: Gem,
    tip: "Keeps every ammo and rupees full",
  },
];

/** An icon toggle for each infinite switch, showing what the game holds:
 * the last state read, or what a toggle read back since. */
export function InfinitySwitches() {
  return SWITCHES.map((s) => (
    <Tip key={s.name} tip={`Infinite ${s.label.toLowerCase()}: ${s.tip}`} wrap>
      <SwitchChip {...s} />
    </Tip>
  ));
}

/** Toggles one switch, showing what the game holds for it. */
function SwitchChip({
  name,
  label,
  icon,
}: Omit<(typeof SWITCHES)[number], "tip">) {
  const [on] = useDev.usePath(`game.state.switches.${name}`, false);

  const what = `infinite ${label.toLowerCase()}`;

  return (
    <Chip
      label={label}
      icon={icon}
      on={on}
      onClick={() =>
        send("switch", `turn ${what} ${on ? "off" : "on"}`, async () => {
          const now = await setSwitches(name, !on);
          return `Infinite ${label.toLowerCase()} ${now[name] ? "on" : "off"}`;
        })
      }
    />
  );
}
