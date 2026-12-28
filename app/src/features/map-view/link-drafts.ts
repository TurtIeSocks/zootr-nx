import type { DevLinkDraft, DevRooms } from "@/bindings";
import { showZones } from "@/features/map-view/debug-layers";
import { isPart } from "@/features/map-view/rooms-data";
import { closeRuler, NO_TOOL } from "@/features/map-view/ruler-tool";
import type { LinkDrafts, LinkPair } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Links drafted between a map's zones, in the shell store until they're
 * saved. */

/** The drafts, while they're out. */
export const draftsNow = () => useShell.getState().pages?.linkDrafts;

/** Takes them out on `map`. What else takes the map's clicks is put away. */
export function openLinkDrafts(map: string) {
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    ...NO_TOOL,
    linkDrafts: { map },
  }));
}

/** Puts them away, saved or not. */
export function closeLinkDrafts() {
  if (draftsNow()) useShell.setPath("pages.linkDrafts", undefined);
}

/** Changes them, while they're out. */
export function setDrafts(to: Partial<LinkDrafts>) {
  const now = draftsNow();
  if (now) useShell.setPath("pages.linkDrafts", { ...now, ...to });
}

const from = (d: DevLinkDraft) => `${d.room}:${d.at.from}`;
const to = (d: DevLinkDraft) => `${d.at.to}:${d.at.to_part}`;

/** `drafts` as they're listed and drawn: one way and the way back as one
 * where they ask the same. */
export function pairsOf(drafts: DevLinkDraft[]): LinkPair[] {
  const by = new Map(drafts.map((d) => [`${from(d)}>${to(d)}`, d]));
  const paired = new Set<DevLinkDraft>();
  return drafts.flatMap((d) => {
    if (paired.has(d)) return [];
    const back = by.get(`${to(d)}>${from(d)}`);
    const both =
      back && back.needs === d.needs && back.at.via === d.at.via ? back : null;
    if (both) paired.add(both);
    return [{ key: `${from(d)}>${to(d)}`, there: d, back: both }];
  });
}

/** Those of `pairs` whose zones are on the map still, with no link of
 * their own by now. */
export const stillOpen = (pairs: LinkPair[], { rooms, links }: DevRooms) =>
  pairs.filter(({ there: d }) => {
    const on = (room: number, part: string) =>
      rooms.some((r) => isPart(r, { room, part }));
    const linked = links.some(
      (l) =>
        l.from_room === d.room &&
        l.from === d.at.from &&
        l.to === d.at.to &&
        l.to_part === d.at.to_part,
    );
    return on(d.room, d.at.from) && on(d.at.to, d.at.to_part) && !linked;
  });

/** Shows the draft `key` picked, or none if it was. */
export const pickDraft = (key: string) =>
  setDrafts({ picked: draftsNow()?.picked === key ? undefined : key });

/** Drops the draft `key`: it isn't saved. */
export const dropDraft = (key: string) =>
  setDrafts({
    pairs: draftsNow()?.pairs?.filter((p) => p.key !== key),
    picked: undefined,
  });

/** Has the draft `key` ask for `needs`, both ways where it goes both. */
export const ruleDraft = (key: string, needs: string) =>
  setDrafts({
    pairs: draftsNow()?.pairs?.map((p) =>
      p.key === key
        ? {
            ...p,
            there: { ...p.there, needs },
            back: p.back && { ...p.back, needs },
          }
        : p,
    ),
  });
