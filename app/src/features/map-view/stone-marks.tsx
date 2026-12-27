import { memo } from "react";
import type { Stone, StonePin } from "@/bindings";
import { STONE_R } from "@/features/map-view/pin-size";
import { Placed } from "@/features/map-view/placed";
import { StoneMark } from "@/features/map-view/stone-mark";
import { usePlace } from "@/features/map-view/use-spread";
import { stoneKey } from "@/lib/checks/stones";
import { useUi } from "@/stores/ui";

/** A stone's pick where the map offers none. */
const NONE = () => {};

/** Props for {@link StoneMarks}. */
interface StoneMarksProps {
  /** The stones' pins on this level. */
  said: StonePin[];
  stones: Stone[];
  r: number;
  picked: string | null;
  onPickStone?: (stone: Stone) => void;
  onHoverStone?: (stone: Stone | null) => void;
}

/** A mark for each gossip stone the seed has on this level. */
export const StoneMarks = memo(function StoneMarks({
  said,
  stones,
  r,
  picked,
  onPickStone,
  onHoverStone,
}: StoneMarksProps) {
  return said.map((p) => {
    const stone = stones.find((s) => s.name === p.name);
    if (!stone) return null;
    return (
      <SizedStone
        key={`${p.map}-${p.name}`}
        stone={stone}
        pin={p}
        r={r * STONE_R}
        picked={picked === stoneKey(stone.name)}
        onPick={onPickStone ?? NONE}
        onHover={onHoverStone}
      />
    );
  });
});

/** A gossip stone's mark at the Hints size's radius, as a check's pin
 * is. Memoized, and it reads the setting itself, so a new size redraws
 * each mark once. */
const SizedStone = memo(function SizedStone({
  pin,
  r,
  ...mark
}: React.ComponentProps<typeof StoneMark> & { pin: StonePin }) {
  const size = useUi((s) => s.mapHintSize);

  const at = usePlace(stoneKey(pin.name), pin);

  return (
    <Placed at={at}>
      <StoneMark {...mark} r={r * size} />
    </Placed>
  );
});
