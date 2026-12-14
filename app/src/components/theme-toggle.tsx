import { Segmented } from "@/components/ui/segmented";
import type { Theme } from "@/lib/theme";
import { useUi } from "@/stores/ui";

const OPTIONS: { id: Theme; label: string }[] = [
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
  { id: "system", label: "Auto" },
];

/** The theme as Light, Dark or Auto (the system's). */
export function ThemeSwitch() {
  const [theme, setTheme] = useUi.usePath("theme");

  return (
    <Segmented
      aria-label="Theme"
      options={OPTIONS}
      value={theme}
      onValueChange={setTheme}
    />
  );
}
