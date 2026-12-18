import type { MapHook } from "@/bindings";
import type { Said } from "@/features/map-view/marks";

/** A hookshot target's card: its actor and placement, where its pull
 * lands, and how many floor zones each weapon reaches it from. */
export const hookSaid = (h: MapHook): Said => [
  [
    h.label ? `${h.name} (${h.label})` : h.name,
    `lands on ${h.lands ?? "no floor"}`,
    ...h.reach.map(
      (w) =>
        `${w.weapon} (${(w.range ?? 0).toFixed(1)} m): ${w.zones === 1 ? "1 zone" : `${w.zones} zones`}`,
    ),
  ],
];
