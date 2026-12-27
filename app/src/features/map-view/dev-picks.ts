import { useChecks } from "@/stores/checks";

/** What dev mode's docked card can show (draw the logic spec, 2, 6 and 7):
 * a room, an area or a zone, a door, or a switch. */
export type PickKind = "room" | "door" | "switch";

/** One of them picked, on map `map`. */
export interface DevPick {
  kind: PickKind;
  map: string;
  /** A part's `<room>:<part>`, a door's placement or a switch's flag. */
  id: string;
}

const SHAPE = /^(room|door|switch):(.+)#([^#]+)$/;

/** The pick that opens a card, as the Checks tab's pick keeps it. */
export const pickKey = ({ kind, map, id }: DevPick) => `${kind}:${map}#${id}`;

/** What a pick names, or null for a check's or a stone's. */
export function pickOf(picked: string | null): DevPick | null {
  const [, kind, map, id] = SHAPE.exec(picked ?? "") ?? [];
  return kind && map && id ? { kind: kind as PickKind, map, id } : null;
}

/** Opens a pick's card. */
export const openPick = (pick: DevPick) =>
  useChecks.setPath("picked", pickKey(pick));

/** Closes the card open. */
export const closeCard = () => useChecks.setPath("picked", null);

/** Closes dev mode's card, if one is open. A check's or a stone's closes
 * itself. */
export function deselect() {
  if (pickOf(useChecks.getState().picked)) closeCard();
}
