import type { Piece } from "@/bindings";
import { pickOf } from "@/features/map-view/dev-picks";
import { Placed } from "@/features/map-view/placed";
import { useSigns } from "@/features/map-view/signs-data";
import { xyz } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Props for {@link SignPieces}. */
interface SignPiecesProps {
  map: string;
  floor: string | null;
  r: number;
}

/** While a puzzle's sign has its card open, a ring round each piece of it
 * on the floor drawn. It subscribes to the pick. */
export function SignPieces({ map, floor, r }: SignPiecesProps) {
  const picked = useChecks((s) => s.picked);

  const pick = pickOf(picked);
  const id = pick?.kind === "sign" && pick.map === map ? pick.id : null;

  const signs = useSigns(id && map);

  const sign =
    signs.status === "ok" ? signs.data.find((s) => s.id === id) : undefined;

  if (!sign?.puzzle) return null;

  return (
    <g data-sign-pieces className="pointer-events-none">
      {sign.puzzle.pieces
        .filter((p) => p.floor === floor)
        .map((p) => (
          <PieceMark key={p.hash} piece={p} r={r} />
        ))}
    </g>
  );
}

/** Props for {@link PieceMark}. */
interface PieceMarkProps {
  piece: Piece;
  r: number;
}

/** The ring round one piece, at its size setting's radius. */
function PieceMark({ piece, r }: PieceMarkProps) {
  const size = useUi((s) => s.mapRoomSize);

  return (
    <Placed at={xyz(piece)}>
      <circle
        data-sign-piece={piece.hash}
        r={r * size}
        fill="var(--color-gold)"
        fillOpacity={0.35}
        stroke="var(--color-gold)"
        strokeWidth={r * size * 0.2}
      />
    </Placed>
  );
}
