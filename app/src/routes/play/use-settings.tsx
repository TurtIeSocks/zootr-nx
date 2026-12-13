import { SlidersHorizontal } from "lucide-react";
import { TipButton } from "@/components/tip-button";

/** Props for {@link UseSettings}. */
export interface UseSettingsProps {
  /** How many settings and pane entries differ from the current ones. */
  differs: number;
  /** What using them does, said on hover. */
  tip: string;
  onUse: () => void;
}

/** Makes a row's draft the current one, unless it already is. */
export function UseSettings({ differs, tip, onUse }: UseSettingsProps) {
  return (
    <TipButton
      label="Use settings"
      tip={differs === 0 ? "Nothing here differs from what you have" : tip}
      variant="ghost"
      disabled={differs === 0}
      onClick={onUse}
    >
      <SlidersHorizontal />
    </TipButton>
  );
}
