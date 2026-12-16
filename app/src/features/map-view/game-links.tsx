import { linkMarks } from "@/features/map-view/game-link-marks";
import { useGameLinks } from "@/features/map-view/game-links-data";
import { VIA_COLOR } from "@/features/map-view/rooms";

/** Props for {@link GameLinks}. */
interface GameLinksProps {
  /** The dungeon's map, by Banc param name. */
  map: string;
  floor: string;
  r: number;
}

/** Each way between two of the game's rooms on the floor shown (derive
 * from rooms spec, step 2), labelled where it crosses: the rooms it joins
 * and how, coloured by its way. A pit says the room below it, and where
 * Link lands from another floor says the room he came from. */
export function GameLinks({ map, floor, r }: GameLinksProps) {
  const links = useGameLinks(map);

  const marks = links.status === "ok" ? linkMarks(links.data, floor) : [];

  return (
    <g data-game-links>
      {marks.map((m) => (
        <text
          key={`${m.text}@${m.at[0]},${m.at[1]}`}
          data-via={m.via}
          x={m.at[0]}
          y={m.at[1]}
          fontSize={r * 0.6}
          textAnchor="middle"
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.25}
          paintOrder="stroke"
          fill={VIA_COLOR[m.via] ?? "var(--color-ink-muted)"}
          className="font-semibold"
        >
          {m.text}
        </text>
      ))}
    </g>
  );
}
