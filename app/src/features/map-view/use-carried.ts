import { useEffect } from "react";
import type { DevRoom } from "@/bindings";
import {
  closeCard,
  type DevPick,
  pickKey,
} from "@/features/map-view/dev-picks";
import { showGuess } from "@/features/map-view/guesses";
import {
  type PanelState,
  usePanelStore,
} from "@/features/map-view/panel-store";
import {
  isPart,
  mapOf,
  openPart,
  partOf,
  roomsOf,
} from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";

/** The part of `to`, an age's rooms, that stands for `pick`, one of the
 * other age's `from`: a zone's namesake, or else the area itself. */
function namesake(pick: DevPick, from: DevRoom[], to: DevRoom[]) {
  const at = partOf(pick);
  const name =
    at?.part !== "a" && from.find((r) => at && isPart(r, at))?.part_name;
  const own = to.find((r) => r.part === "a");
  return (name && to.find((r) => r.part_name === name)) || own;
}

/** Opens what `pick`, of the area's other age, is on the map shown. */
async function carry(s: PanelState, pick: DevPick, live: () => boolean) {
  const map = mapOf(s);
  if (!map) return;
  if (pick.kind === "guesses") return showGuess(map);
  const [from, to] = await Promise.all(
    [pick.map, map].map((m) =>
      roomsOf(s, m).then(
        (d) => d.rooms,
        () => [],
      ),
    ),
  );
  if (!live() || useChecks.getState().picked !== pickKey(pick)) return;
  const part = namesake(pick, from ?? [], to ?? []);
  if (part) openPart({ map, room: part.room, part: part.part });
  else closeCard();
}

/** Takes the card open for `pick`, of the age the map just left, to the map
 * shown. None while the card is on it already. */
export function useCarried(pick: DevPick | null) {
  const panel = usePanelStore();

  const key = pick && pickKey(pick);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` says what `pick` is, an object of each render's own
  useEffect(() => {
    if (!pick) return;
    let live = true;
    void carry(panel.getState(), pick, () => live);
    return () => {
      live = false;
    };
  }, [panel, key]);
}
