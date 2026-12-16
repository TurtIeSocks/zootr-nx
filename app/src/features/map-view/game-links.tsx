import { type LinkMark, linkMarks } from "@/features/map-view/game-link-marks";
import { useGameLinks } from "@/features/map-view/game-links-data";
import { markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { VIA_COLOR } from "@/features/map-view/rooms";
import { useUi } from "@/stores/ui";

/** Props for {@link GameLinks}. */
interface GameLinksProps {
  /** The dungeon's map, by Banc param name. */
  map: string;
  floor: string;
  r: number;
}

/** Each way between two of the game's rooms on the floor shown (derive
 * from rooms spec, step 2), a dot where it crosses coloured by its way,
 * its rooms and ways in its card. A pit, or where Link lands from another
 * floor, carries ↓ or ↑. */
export function GameLinks({ map, floor, r }: GameLinksProps) {
  const links = useGameLinks(map);

  const marks = links.status === "ok" ? linkMarks(links.data, floor) : [];

  return (
    <g data-game-links>
      {marks.map((m) => (
        <SizedDot key={m.id} mark={m} map={map} r={r} />
      ))}
    </g>
  );
}

/** Props for {@link LinkDot}. */
interface LinkDotProps {
  mark: LinkMark;
  map: string;
  r: number;
}

/** {@link LinkDot} at the room marks' size setting, scaled from pin
 * radius `r`: it reads the setting itself, so a change redraws each dot
 * once. */
function SizedDot({ r, ...dot }: LinkDotProps) {
  const size = useUi((s) => s.mapRoomSize);

  return <LinkDot {...dot} r={r * size * 0.6} />;
}

/** One dot at radius `r`. Its card opens on hover, or at once on a
 * click. */
function LinkDot({ mark, map, r }: LinkDotProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "game-link", map, id: mark.id });

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-via={mark.via}
      data-pin={pin}
      role="button"
      tabIndex={-1}
      aria-label={mark.title}
      className="pointer-events-auto cursor-pointer"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
      onClick={() => enter(pin)}
    >
      <circle
        cx={mark.at[0]}
        cy={mark.at[1]}
        r={r}
        fill={VIA_COLOR[mark.via] ?? "var(--color-ink-muted)"}
        stroke="var(--color-surface)"
        strokeWidth={r * 0.25}
      />
      {mark.glyph && (
        <text
          x={mark.at[0]}
          y={mark.at[1]}
          fontSize={r * 1.4}
          textAnchor="middle"
          dominantBaseline="central"
          fill="var(--color-surface)"
          className="font-bold"
        >
          {mark.glyph}
        </text>
      )}
    </g>
  );
}
