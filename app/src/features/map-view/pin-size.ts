import { type Box, spanOf } from "@/lib/map/levels";

/** The check size slider: half the map's own radius to twice it, a tenth at
 * a time. 1 is what the map picks on its own. */
export const PIN_SIZE = { min: 0.5, max: 2, step: 0.1 };

/** A hint's radius against a check pin's, at the same size. */
export const HINT_R = 0.8;

/** A pin's radius as a share of the map it stands on: one part in this many
 * of its span.
 *
 * The game's own art draws its land inside a frame with room left over
 * round it, and houses and paths to set a mark against. A plan's frame is
 * its floor whole, so the same share leaves a plan's checks a dot on a bare
 * floor: a plan takes a bigger one.
 *
 * The art one is the share `zootr-derive` walks a past room's badge onto its
 * host picture with (`past.rs`, `PIN_RADII`): change it there in the same
 * pull request. */
export const PIN_SHARE = { art: 110, plan: 70 };

/** A pin's radius on a map showing `box` of the picture `whole`, drawn by the
 * game or by us.
 *
 * A plan's picture is its floor whole, so `spanOf`'s hold to the picture's
 * shape does nothing for a room taller than wide: it would measure the marks
 * against the narrow side and shrink them with the room's width. A plan takes
 * the longer side in view instead. */
export const pinRadius = (box: Box, whole: Box, plan: boolean) => {
  const span = spanOf(box, whole);
  if (!plan) return span / PIN_SHARE.art;
  return Math.max(span, box[2], box[3]) / PIN_SHARE.plan;
};
