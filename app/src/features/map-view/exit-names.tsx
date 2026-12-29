import type { DevRoom } from "@/bindings";
import { MapText } from "@/features/map-view/map-text";
import { usePanel } from "@/features/map-view/panel-store";
import { isPart } from "@/features/map-view/rooms-data";
import { useCutOff } from "@/features/map-view/use-cut-off";
import { exitsTo } from "@/features/map-view/zone-exits";

/** Props for {@link ExitNames}. */
interface ExitNamesProps {
  map: string;
  zone: DevRoom;
  r: number;
}

/** Where a zone's exits lead, a line each under its name: red where no link
 * gets Link to it. */
export function ExitNames({ map, zone, r }: ExitNamesProps) {
  const state = usePanel((s) => s.state);

  const cutOff = useCutOff(map).some((z) => isPart(z, zone));

  return exitsTo(state, map, zone).map((to, i) => (
    <g key={to} transform={`translate(0 ${r * 1.1 * (i + 1)})`}>
      {cutOff && <title>No link leads to this exit's zone</title>}
      <MapText
        r={r * 0.8}
        fill={cutOff ? "var(--color-danger)" : "var(--color-ink)"}
      >
        {`→ ${to}`}
      </MapText>
    </g>
  ));
}
