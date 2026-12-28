import { useEffect } from "react";
import { PaintButton } from "@/features/map-view/paint-button";
import { closePaint } from "@/features/map-view/paint-tool";
import { useThree } from "@/features/map-view/use-three";

/** The 3D map's auto paint, gap closer, bucket, brush and eraser. The flat map
 * has no ground to paint, so what's out is put away with 3D. */
export function PaintButtons() {
  const three = useThree();

  useEffect(() => {
    if (!three) closePaint();
  }, [three]);

  return (
    <>
      <PaintButton tool="auto" off={!three} />
      <PaintButton tool="gaps" off={!three} />
      <PaintButton tool="bucket" off={!three} />
      <PaintButton tool="brush" off={!three} />
      <PaintButton tool="eraser" off={!three} />
    </>
  );
}
