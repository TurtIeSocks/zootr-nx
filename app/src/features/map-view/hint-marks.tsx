import { memo } from "react";
import type { HintPin, HintSource } from "@/bindings";
import { HintMark } from "@/features/map-view/hint-mark";
import { HINT_R } from "@/features/map-view/pin-size";
import { Placed } from "@/features/map-view/placed";
import { usePlace } from "@/features/map-view/use-spread";
import { hintKey } from "@/lib/checks/hints";
import { useUi } from "@/stores/ui";

/** A hint's pick where the map offers none. */
const NONE = () => {};

/** Props for {@link HintMarks}. */
interface HintMarksProps {
  /** The hints' pins on this level. */
  said: HintPin[];
  hints: HintSource[];
  r: number;
  picked: string | null;
  onPickHint?: (hint: HintSource) => void;
  onHoverHint?: (hint: HintSource | null) => void;
}

/** A mark for each of the seed's hints told on this level. */
export const HintMarks = memo(function HintMarks({
  said,
  hints,
  r,
  picked,
  onPickHint,
  onHoverHint,
}: HintMarksProps) {
  return said.map((p) => {
    const hint = hints.find((s) => s.name === p.name);
    if (!hint) return null;
    return (
      <SizedHint
        key={`${p.map}-${p.name}`}
        hint={hint}
        pin={p}
        r={r * HINT_R}
        picked={picked === hintKey(hint.name)}
        onPick={onPickHint ?? NONE}
        onHover={onHoverHint}
      />
    );
  });
});

/** A hint's mark at the Hints size's radius, as a check's pin
 * is. Memoized, and it reads the setting itself, so a new size redraws
 * each mark once. */
const SizedHint = memo(function SizedHint({
  pin,
  r,
  ...mark
}: React.ComponentProps<typeof HintMark> & { pin: HintPin }) {
  const size = useUi((s) => s.mapHintSize);

  const at = usePlace(hintKey(pin.name), pin);

  return (
    <Placed at={at}>
      <HintMark {...mark} r={r * size} />
    </Placed>
  );
});
