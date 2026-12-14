import { memo } from "react";
import type { Stone, StonePin } from "@/bindings";
import { StoneMark } from "@/features/map-view/stone-mark";
import { useSpread } from "@/features/map-view/use-spread";
import { stoneKey } from "@/lib/checks/stones";
import { xz } from "@/lib/map/levels";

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
  const spread = useSpread();

  return said.map((p) => {
    const stone = stones.find((s) => s.name === p.name);
    if (!stone) return null;
    const [x, z] = spread.get(stoneKey(p.name)) ?? xz(p);
    return (
      <StoneMark
        key={`${p.map}-${p.name}`}
        stone={stone}
        x={x}
        z={z}
        r={r * 0.8}
        picked={picked === stoneKey(stone.name)}
        onPick={onPickStone ?? NONE}
        onHover={onHoverStone}
      />
    );
  });
});
