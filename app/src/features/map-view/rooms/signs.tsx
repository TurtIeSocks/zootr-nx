import type { Warning } from "@/bindings";
import { type DevPick, openPick, pickKey } from "@/features/map-view/dev-picks";
import { Glyph } from "@/features/map-view/glyph";
import { markKey } from "@/features/map-view/marks";
import { Placed } from "@/features/map-view/placed";
import { PickRing } from "@/features/map-view/rooms/pick-ring";
import { signsOn } from "@/features/map-view/rooms/room-spots";
import { signName, useSigns } from "@/features/map-view/signs-data";
import { usePlace } from "@/features/map-view/use-spread";
import type { Box } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Signs}. */
interface SignsProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** A warning sign on each puzzle no rule names and each zone no link leads
 * into, on the floor drawn (unmapped signs spec). */
export function Signs({ map, floor, frame, r }: SignsProps) {
  const signs = useSigns(map);

  const all = signs.status === "ok" ? signs.data : [];

  return (
    <g data-signs>
      {signsOn(all, floor, frame).map((s) => (
        <SizedSign key={s.id} sign={s} map={map} r={r} />
      ))}
    </g>
  );
}

/** Props for {@link SignMark}. */
interface SignMarkProps {
  sign: Warning;
  map: string;
  r: number;
}

/** One sign at radius `r`, ringed while its card is open. A click opens
 * that. */
function SignMark({ sign, map, r }: SignMarkProps) {
  const pick: DevPick = { kind: "sign", map, id: sign.id };

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-sign={sign.id}
      role="button"
      tabIndex={-1}
      aria-label={signName(sign)}
      className="pointer-events-auto cursor-pointer"
      onClick={() => openPick(pick)}
    >
      <PickRing pick={pickKey(pick)} r={r} />
      <Glyph glyph="⚠️" size={r * 1.6} />
    </g>
  );
}

/** {@link SignMark} at its size setting's radius, as a check's pin is, and
 * where the spread puts it: it reads both itself, so a change redraws each
 * mark once. */
function SizedSign({ r, ...mark }: SignMarkProps) {
  const size = useUi((s) => s.mapRoomSize);

  const at = usePlace(
    markKey({ kind: "sign", map: mark.map, id: mark.sign.id }),
    mark.sign,
  );

  return (
    <Placed at={at}>
      <SignMark {...mark} r={r * size} />
    </Placed>
  );
}
