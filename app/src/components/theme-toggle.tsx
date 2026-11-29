import { Moon, Sun, SunMoon } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { nextTheme, useUi } from "@/stores/ui";

const ICONS = { system: SunMoon, light: Sun, dark: Moon };

export function ThemeToggle() {
  const [theme] = useUi.usePath("theme");
  const Icon = ICONS[theme];
  return (
    <TipButton
      label={`Theme: ${theme}`}
      tip={`Theme: ${theme}`}
      variant="ghost"
      onClick={nextTheme}
    >
      <Icon />
    </TipButton>
  );
}
