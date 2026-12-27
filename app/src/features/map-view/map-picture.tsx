import { Ground } from "@/features/map-view/ground";
import { MapSvg, type MapSvgProps } from "@/features/map-view/map-svg";
import { useThree } from "@/features/map-view/use-three";

/** The level's picture: flat, or its ground in 3D while debug asks for
 * it. */
export function MapPicture(props: MapSvgProps) {
  const three = useThree();

  const { area, frame, level, onMove, zoomBy } = props;

  if (!three || !area || !frame) return <MapSvg {...props} />;

  return (
    <Ground
      area={area}
      frame={frame}
      age={level.age}
      onMove={onMove}
      zoomBy={zoomBy}
    />
  );
}
