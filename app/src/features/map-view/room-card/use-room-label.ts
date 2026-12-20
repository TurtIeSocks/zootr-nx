import type { DevRoom } from "@/bindings";
import { useOutlines } from "@/features/map-view/rooms-data";

/** Where room `room`'s label stands on `map`, as a new zone's spot until
 * it's outlined: none before the outlines are read. */
export function useRoomLabel(
  map: string,
  room: DevRoom,
): [number, number, number] | undefined {
  const outlines = useOutlines(map);

  const label =
    outlines.status === "ok"
      ? outlines.data.shapes.find((s) => s.room === room.room && s.part === "a")
          ?.label
      : undefined;

  return label ? [label[0] ?? 0, label[1] ?? 0, label[2] ?? 0] : undefined;
}
