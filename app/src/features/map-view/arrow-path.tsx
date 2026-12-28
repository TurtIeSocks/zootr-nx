import { Track } from "@/features/map-view/track";
import { near, useStood } from "@/features/map-view/view-3d";
import { pathsOf, type Run, throughOf } from "@/lib/map/arrows";

/** Props for {@link ArrowPath}. */
export interface ArrowPathProps
  extends Omit<React.ComponentProps<typeof Track>, "through" | "draw"> {
  run: Run;
  /** About how high its two ends are, which says which floors they mean. */
  heights: [number, number];
  /** A head's length. */
  size: number;
  /** It has a head on each end. */
  both: boolean;
  /** Which of the arrow's paths it is. */
  draw: (paths: ReturnType<typeof pathsOf>) => string;
}

/** One of an arrow's paths, floor to floor. */
export function ArrowPath({
  run,
  heights,
  size,
  both,
  draw,
  ...look
}: ArrowPathProps) {
  const [a, b, by] = throughOf(run);

  const from = useStood(a, near(heights[0]));
  const to = useStood(b, near(heights[1]));

  return (
    <Track
      fill="none"
      through={[
        [a[0], from, a[1]],
        [b[0], to, b[1]],
        [by[0], (from + to) / 2, by[1]],
      ]}
      draw={([a, b, by]) =>
        a && b && by ? draw(pathsOf([a, b, by], { size, both })) : ""
      }
      {...look}
    />
  );
}
