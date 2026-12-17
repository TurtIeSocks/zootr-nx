import { type LinkMark, linkMarks } from "@/features/map-view/game-link-marks";
import { useGameLinks } from "@/features/map-view/game-links-data";
import { markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { VIA_COLOR } from "@/features/map-view/rooms";
import type { Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link GameLinks}. */
interface GameLinksProps {
  /** The dungeon's map, by Banc param name. */
  map: string;
  floor: string;
  r: number;
  level: Level;
  onLevel: (level: Level) => void;
}

/** Each way between two of the game's rooms on the floor shown (derive
 * from rooms spec, step 2), a dot where it crosses coloured by its way,
 * with its way's icon (a pit's ⬇️), its rooms and ways in its card. A
 * way between floors is lettered alike on both, and a click on it opens
 * the other floor with its dot's card. */
export function GameLinks({ map, floor, r, level, onLevel }: GameLinksProps) {
  const links = useGameLinks(map);

  const marks = links.status === "ok" ? linkMarks(links.data, floor) : [];

  return (
    <g data-game-links>
      {marks.map((m) => (
        <SizedDot
          key={m.id}
          mark={m}
          map={map}
          r={r}
          level={level}
          onLevel={onLevel}
        />
      ))}
    </g>
  );
}

/** Props for {@link LinkDot}. */
interface LinkDotProps {
  mark: LinkMark;
  map: string;
  r: number;
  level: Level;
  onLevel: (level: Level) => void;
}

/** {@link LinkDot} at the room marks' size setting, scaled from pin
 * radius `r`: it reads the setting itself, so a change redraws each dot
 * once. */
function SizedDot({ r, ...dot }: LinkDotProps) {
  const size = useUi((s) => s.mapRoomSize);

  return <LinkDot {...dot} r={r * size * 0.8} />;
}

/** One dot at radius `r`, lettered when it leads to another floor. Its
 * card opens on hover. A click opens the card at once, or for a way to
 * another floor, that floor with its dot's card. */
function LinkDot({ mark, map, r, level, onLevel }: LinkDotProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "game-link", map, id: mark.id });
  const { other } = mark;
  const open = () => {
    if (!other) return enter(pin);
    leave();
    onLevel({ ...level, floor: other.floor });
    enter(markKey({ kind: "game-link", map, id: other.id }));
  };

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
      onClick={open}
    >
      <circle
        cx={mark.at[0]}
        cy={mark.at[1]}
        r={r}
        fill="var(--color-surface)"
        fillOpacity={0.9}
        stroke={VIA_COLOR[mark.via] ?? "var(--color-ink-muted)"}
        strokeWidth={r * 0.3}
      />
      <text
        x={mark.at[0]}
        y={mark.at[1]}
        fontSize={r * 1.1}
        textAnchor="middle"
        dominantBaseline="central"
      >
        {mark.glyph}
      </text>
      {mark.letter && (
        <>
          <circle
            cx={mark.at[0] + r * 0.85}
            cy={mark.at[1] - r * 0.85}
            r={r * 0.6}
            fill={VIA_COLOR[mark.via] ?? "var(--color-ink-muted)"}
            stroke="var(--color-surface)"
            strokeWidth={r * 0.12}
          />
          <text
            x={mark.at[0] + r * 0.85}
            y={mark.at[1] - r * 0.85}
            fontSize={r * 0.8}
            textAnchor="middle"
            dominantBaseline="central"
            fill="var(--color-surface)"
            className="font-bold"
          >
            {mark.letter}
          </text>
        </>
      )}
    </g>
  );
}
