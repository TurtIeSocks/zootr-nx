import { KIND_COLOR } from "@/features/map-view/object-kind";
import { viaColor } from "@/features/map-view/rooms";
import type { DraftLine } from "@/stores/moments-pages";

/** The colour of a draft: its way's, or a hookshot target's for a check
 * Link fetches. */
export const draftColor = ({ via }: DraftLine) =>
  via === null ? (KIND_COLOR.hookshot ?? "currentColor") : viaColor(via);
