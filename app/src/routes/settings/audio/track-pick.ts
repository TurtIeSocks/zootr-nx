import type { TrackView } from "@/bindings";
import { trackMode } from "@/lib/audio";
import { useDraft } from "@/stores/draft";

/** The song the draft picks for track `id`, if it picks one. */
export const useTrackPick = (id: string) =>
  useDraft((s) => s.config.audio.tracks?.[id]);

/** The audio draft holding only `pick` for track `id`. */
export const draftOf = (id: string, pick: string | undefined) => ({
  tracks: pick === undefined ? {} : { [id]: pick },
});

/** The song track `track` plays in the draft's stead, when its mode is
 * Pick, found in `catalog`. */
export const donorOf = (
  catalog: TrackView[],
  track: TrackView,
  pick: string | undefined,
) =>
  trackMode(draftOf(track.id, pick), track.id) === "pick"
    ? catalog.find((t) => t.id === pick)
    : undefined;
