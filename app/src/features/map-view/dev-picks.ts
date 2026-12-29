import { useChecks } from "@/stores/checks";

/** What dev mode's docked card can show (draw the logic spec, 2, 6 and 7):
 * a room, an area or a zone, a door, a switch, a warning sign, or the map's
 * guesses. */
export type PickKind = "room" | "door" | "switch" | "sign" | "guesses";

/** One of them picked, on map `map`. */
export interface DevPick {
  kind: PickKind;
  map: string;
  /** A part's `<room>:<part>`, a door's placement, a switch's flag, a
   * sign's id, or the guess shown, {@link NO_GUESS} for none. */
  id: string;
}

/** The guesses' id while none of them is shown. */
export const NO_GUESS = "none";

const SHAPE = /^(room|door|switch|sign|guesses):(.+)#([^#]+)$/;

/** The pick that opens a card, as the Checks tab's pick keeps it. */
export const pickKey = ({ kind, map, id }: DevPick) => `${kind}:${map}#${id}`;

/** What a pick names, or null for a check's or a hint's. */
export function pickOf(picked: string | null): DevPick | null {
  const [, kind, map, id] = SHAPE.exec(picked ?? "") ?? [];
  return kind && map && id ? { kind: kind as PickKind, map, id } : null;
}

/** Opens a pick's card. */
export const openPick = (pick: DevPick) =>
  useChecks.setPath("picked", pickKey(pick));

/** Closes the card open. */
export const closeCard = () => useChecks.setPath("picked", null);

/** Closes dev mode's card, if one is open. A check's or a hint's closes
 * itself. The guesses' stays, to go on down the list. */
export function deselect() {
  const pick = pickOf(useChecks.getState().picked);
  if (pick?.kind === "guesses") openPick({ ...pick, id: NO_GUESS });
  else if (pick) closeCard();
}
