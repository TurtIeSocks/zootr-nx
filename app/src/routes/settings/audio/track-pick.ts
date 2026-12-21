import { useMemo } from "react";
import type { TrackView } from "@/bindings";
import { trackMode } from "@/lib/audio";
import { useCustomSongs } from "@/stores/custom-songs";
import { useDraft } from "@/stores/draft";

const NONE: TrackView[] = [];

/** The game's tracks and the custom music folder's songs, each song once
 * per pool it joins: what a pick chooses from. */
export function useDonors(catalog: TrackView[]) {
  const folder = useDraft((s) => s.config.music) ?? "";

  const custom = useCustomSongs((s) => s.folders[folder]?.tracks) ?? NONE;

  return useMemo(
    () => (custom.length === 0 ? catalog : [...catalog, ...custom]),
    [catalog, custom],
  );
}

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
    ? (catalog.find((t) => t.id === pick && t.pool === track.pool) ??
      catalog.find((t) => t.id === pick))
    : undefined;
