import type { Landmark } from "@/bindings";
import { landmarkId, markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { landmarksOn } from "@/features/map-view/rooms/room-spots";
import { useOutlines } from "@/features/map-view/rooms-data";
import { useSpread } from "@/features/map-view/use-spread";
import { type Box, xz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Landmarks}. */
interface LandmarksProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** Marks by a word of the landmark's actor name, before its needs: a bomb
 * flower and a rock to smash ask alike but read apart. */
const BY_NAME: [string, string][] = [
  ["BombFlower", "💣"],
  ["LiftRock", "🪨"],
  ["WallCrack", "🧱"],
  ["CrackWall", "🧱"],
  ["SpiderWeb", "🕸️"],
  ["GlassTruth", "👁️"],
  ["DiggingHole", "🪏"],
  ["Tombstone", "🪦"],
  ["RedIce", "🧊"],
  ["Tentacle", "🪃"],
  ["ChainLock", "🔒"],
  ["StoneStatue", "🗿"],
  ["CandleStick", "🕯️"],
  ["RupeeToken", "💎"],
];

/** A landmark's mark: what it asks, at a glance. */
function glyph({ sort, needs, name }: Landmark) {
  const named = BY_NAME.find(([word]) => name.includes(word));
  if (named) return named[1];
  if (sort === "hookshot") return "🎯";
  if (sort === "climb") return "🧗";
  if (sort === "crawl") return "🕳️";
  if (sort === "water") return "🌊";
  if (sort === "hidden") return needs === "roll" ? "🌳" : "🐞";
  if (needs.includes("song")) return "🎵";
  if (needs === "push" || needs === "silver-gauntlets") return "📦";
  if (needs.includes("fire") || needs.includes("sticks")) return "🔥";
  if (needs === "hammer") return "🔨";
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
      {landmarksOn(all, floor, frame).map((l) => (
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
  /** Where it draws, the spread having moved it off any mark it covers. */
  x: number;
  z: number;
}

/** One landmark's mark at radius `r`, a check pin's. Its card opens on
 * hover. */
function LandmarkMark({ landmark, map, r: p, x, z }: LandmarkMarkProps) {
  const { enter, leave } = usePanelStore().getState();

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

/** {@link LandmarkMark} at its size setting's radius, as a check's pin is,
 * and where the spread puts it: it reads both itself, so a change redraws
 * each mark once. */
function SizedLandmark({ r, ...mark }: Omit<LandmarkMarkProps, "x" | "z">) {
  const size = useUi((s) => s.mapRoomSize);

  const spread = useSpread();

  const id = landmarkId(mark.landmark);
  const [x, z] =
    spread.get(markKey({ kind: "landmark", map: mark.map, id })) ??
    xz(mark.landmark);

  return <LandmarkMark {...mark} r={r * size} x={x} z={z} />;
}
