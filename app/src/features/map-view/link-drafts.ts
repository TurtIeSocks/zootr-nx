import { commands, type DevLinkDraft, type DevRooms } from "@/bindings";
import { showZones } from "@/features/map-view/debug-layers";
import { isPart } from "@/features/map-view/rooms-data";
import { closeRuler, NO_TOOL } from "@/features/map-view/ruler-tool";
import { call } from "@/lib/api";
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
const keyOf = (d: DevLinkDraft) => `${from(d)}>${to(d)}`;

/** `drafts` as they're listed and drawn: one way and the way back as one
 * where they ask the same. */
export function pairsOf(drafts: DevLinkDraft[]): LinkPair[] {
  const by = new Map(drafts.map((d) => [keyOf(d), d]));
  const paired = new Set<DevLinkDraft>();
  return drafts.flatMap((d) => {
    if (paired.has(d)) return [];
    const back = by.get(`${to(d)}>${from(d)}`);
    const both =
      back && back.needs === d.needs && back.at.via === d.at.via ? back : null;
    if (both) paired.add(both);
    return [{ key: keyOf(d), there: d, back: both }];
  });
}

/** The drafts of `pair`. */
export const waysOf = ({ there, back }: LinkPair) =>
  back ? [there, back] : [there];

/** Those of `drafts` whose zones are on the map still, with no link of
 * their own by now. */
export const stillOpen = (drafts: DevLinkDraft[], { rooms, links }: DevRooms) =>
  drafts.filter((d) => {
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

/** Those of `drafts` that the map's links and the rest of them cover, by
 * their keys: undefined while a rule being typed doesn't read. */
export async function coveredIn(drafts: DevLinkDraft[]) {
  const covered = await call(commands.devCoveredDrafts(drafts));
  return covered
    ? drafts.filter((_, i) => covered[i]).map(keyOf)
    : draftsNow()?.covered;
}

/** `drafts` without those of `covered`. */
export const uncovered = (drafts: DevLinkDraft[], covered: string[] = []) =>
  drafts.filter((d) => !covered.includes(keyOf(d)));

/** Shows the pair `key` picked, or none if it was. */
export const pickDraft = (key: string) =>
  setDrafts({ picked: draftsNow()?.picked === key ? undefined : key });

/** Drops `pair`: it isn't saved. */
export function dropDraft(pair: LinkPair) {
  const gone = waysOf(pair).map(keyOf);
  setDrafts({
    found: draftsNow()?.found?.filter((d) => !gone.includes(keyOf(d))),
    picked: undefined,
  });
}

/** Has `pair` ask for `needs`, both ways where it goes both. It's listed
 * from then on, whatever covers it. */
export function ruleDraft(pair: LinkPair, needs: string) {
  const changed = waysOf(pair).map(keyOf);
  setDrafts({
    found: draftsNow()?.found?.map((d) =>
      changed.includes(keyOf(d)) ? { ...d, needs, kept: true } : d,
    ),
  });
}
