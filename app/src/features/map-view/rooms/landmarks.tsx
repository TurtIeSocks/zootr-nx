import type { Landmark } from "@/bindings";
import { landmarkId, markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOutlines } from "@/features/map-view/rooms-data";
import { type Box, inside, xz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Landmarks}. */
interface LandmarksProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** A landmark's mark: what it asks, at a glance. */
function glyph({ sort, needs }: Landmark) {
  if (sort === "hookshot") return "🎯";
  if (sort === "climb") return "🧗";
  if (sort === "crawl") return "🕳️";
  if (sort === "water") return "🌊";
  if (sort === "hidden") return needs === "roll" ? "🌳" : "🐞";
  if (needs.includes("song")) return "🎵";
  if (needs === "push" || needs === "silver-gauntlets") return "📦";
  if (needs.includes("fire") || needs.includes("sticks")) return "🔥";
  if (sort === "obstacle") return "💥";
  return "🔘";
}

/** Each landmark on the floor drawn (landmark derive spec, phase 0): what
 * on the map asks a skill of Link, marked by what it asks, its links in
 * its hover card. Small-key doors are the Key doors layer's. */
export function Landmarks({ map, floor, frame, r }: LandmarksProps) {
  const outlines = useOutlines(map);

  const all = outlines.status === "ok" ? outlines.data.landmarks : [];

  return (
    <g data-landmarks>
      {all
        .filter(
          (l) =>
            l.sort !== "door" &&
            l.floor === floor &&
            (!frame || inside(frame, ...xz(l))),
        )
        .map((l) => (
          <SizedLandmark key={landmarkId(l)} landmark={l} map={map} r={r} />
        ))}
    </g>
  );
}

/** Props for {@link LandmarkMark}. */
interface LandmarkMarkProps {
  landmark: Landmark;
  map: string;
  r: number;
}

/** One landmark's mark at radius `r`, a check pin's. Its card opens on
 * hover. */
function LandmarkMark({ landmark, map, r: p }: LandmarkMarkProps) {
  const { enter, leave } = usePanelStore().getState();

  const [x, z] = xz(landmark);
  const pin = markKey({ kind: "landmark", map, id: landmarkId(landmark) });

  return (
    <g
      data-landmark={landmark.sort}
      data-pin={pin}
      className="pointer-events-auto"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
    >
      <circle
        cx={x}
        cy={z}
        r={p}
        fill="var(--color-surface)"
        fillOpacity={0.9}
        stroke="var(--color-ink)"
        strokeWidth={p * 0.12}
      />
      <text
        x={x}
        y={z}
        fontSize={p * 1.15}
        textAnchor="middle"
        dominantBaseline="central"
      >
        {glyph(landmark)}
      </text>
    </g>
  );
}

/** {@link LandmarkMark} at the size setting's radius, as a check's pin is: it
 * reads the setting itself, so a new size redraws each mark once. */
function SizedLandmark({ r, ...mark }: LandmarkMarkProps) {
  const size = useUi((s) => s.mapPinSize);

  return <LandmarkMark {...mark} r={r * size} />;
}
