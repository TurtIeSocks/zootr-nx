import {
  ArrowDown,
  ArrowDownToLine,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpToLine,
  type LucideIcon,
  Sparkles,
} from "lucide-react";
import type { ReactNode } from "react";
import type { WarpSpot } from "@/bindings";
import { SplitButton, type SplitOption } from "@/components/split-button";
import { AUTO, SPOTS, type SpotOption } from "@/lib/sides";
import { useUi } from "@/stores/ui";

/** Each spot's mark in the menu. */
const ICONS: Record<WarpSpot, LucideIcon> = {
  auto: Sparkles,
  front: ArrowDown,
  back: ArrowUp,
  left: ArrowLeft,
  right: ArrowRight,
  top: ArrowUpToLine,
  below: ArrowDownToLine,
};

/** Props for {@link SpotSplit}. */
interface SpotSplitProps {
  /** The lead's label, from the spot's: `Warp here · Auto`. */
  label: (spot: string) => string;
  /** The lead's icon. */
  icon: LucideIcon;
  /** Warps with a spot: the lead's click, and a pick from the menu. None
   * where the lead only shows the spot and opens the menu, something else
   * warping. */
  warp?: (spot: WarpSpot) => void;
  /** Why it can't warp now, or false when it can. */
  why?: ReactNode | false;
}

/** The spot a warp lands at by a thing, picked from a split button: the
 * one picked last leads, `Auto` until the first pick. One remembered spot
 * for every warp that shows this. */
export function SpotSplit({ label, icon, warp, why = false }: SpotSplitProps) {
  const [spot, setSpot] = useUi.usePath("dev.warp.spot");
  const option = (s: SpotOption): SplitOption => ({
    icon: ICONS[s.id],
    label: s.label,
    line: s.line,
    why: warp ? why : false,
    act: () => {
      setSpot(s.id);
      warp?.(s.id);
    },
  });
  const shown = SPOTS.find((s) => s.id === spot) ?? AUTO;
  const lead: SplitOption = {
    ...option(shown),
    icon,
    label: label(shown.label),
    why,
    act: () => warp?.(shown.id),
  };
  return (
    <SplitButton
      variant="secondary"
      options={SPOTS.map(option)}
      lead={lead}
      more="Where by it to land"
      opens={!warp}
    />
  );
}
