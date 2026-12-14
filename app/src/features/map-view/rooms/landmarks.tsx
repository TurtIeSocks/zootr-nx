import type { Landmark } from "@/bindings";
import { landmarkId, markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOutlines } from "@/features/map-view/rooms-data";
import { type Box, inside, xz } from "@/lib/map/levels";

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

  const { enter, leave } = usePanelStore().getState();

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
        .map((l) => {
          const [x, z] = xz(l);
          const id = landmarkId(l);
          const pin = markKey({ kind: "landmark", map, id });
          return (
            <g
              key={id}
              data-landmark={l.sort}
              data-pin={pin}
              className="pointer-events-auto"
              // Not while a drag pans the map.
              onPointerEnter={(e) => !e.buttons && enter(pin)}
              onPointerLeave={leave}
            >
              <circle
                cx={x}
                cy={z}
                r={r * 0.7}
                fill="var(--color-surface)"
                fillOpacity={0.85}
                stroke="var(--color-ink)"
                strokeWidth={r * 0.08}
              />
              <text
                x={x}
                y={z}
                fontSize={r * 0.85}
                textAnchor="middle"
                dominantBaseline="central"
              >
                {glyph(l)}
              </text>
            </g>
          );
        })}
    </g>
  );
}
