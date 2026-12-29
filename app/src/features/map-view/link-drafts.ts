import {
  commands,
  type DevDrafts,
  type DevFetchDraft,
  type DevLinkDraft,
  type DevRooms,
} from "@/bindings";
import { showZones } from "@/features/map-view/debug-layers";
import { isPart } from "@/features/map-view/rooms-data";
import { closeRuler, NO_TOOL } from "@/features/map-view/ruler-tool";
import { call } from "@/lib/api";
import type { DraftLine, LinkDrafts } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Links drafted between a map's zones, and the checks Link fetches from
 * one, in the shell store until they're saved. */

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

/** A draft's own key: its zone, and the zone or the check it goes to. */
const linkId = (d: DevLinkDraft) =>
  `${d.room}:${d.at.from}>${d.at.to}:${d.at.to_part}`;
const checkId = (d: DevFetchDraft) => `${d.room}:${d.part}>check:${d.hash}`;

/** Drafts with each one put through `links` or `checks`: a list of none
 * leaves it out. */
const each = (
  drafts: DevDrafts,
  links: (d: DevLinkDraft) => DevLinkDraft[],
  checks: (d: DevFetchDraft) => DevFetchDraft[],
): DevDrafts => ({
  links: drafts.links.flatMap(links),
  checks: drafts.checks.flatMap(checks),
});

/** `drafts` without those of `keys`. */
export const without = (drafts: DevDrafts, keys: string[] = []) =>
  each(
    drafts,
    (d) => (keys.includes(linkId(d)) ? [] : [d]),
    (d) => (keys.includes(checkId(d)) ? [] : [d]),
  );

/** How many `drafts` hold. */
export const sizeOf = ({ links, checks }: DevDrafts) =>
  links.length + checks.length;

/** `drafts` as they're listed and drawn: one way and the way back as one
 * where they ask the same, then the checks. */
export function linesOf({ links, checks }: DevDrafts): DraftLine[] {
  const by = new Map(links.map((d) => [linkId(d), d]));
  const paired = new Set<DevLinkDraft>();
  const lines = links.flatMap((d): DraftLine[] => {
    if (paired.has(d)) return [];
    const { at, room, needs, why, ends, heights } = d;
    const back = by.get(`${at.to}:${at.to_part}>${room}:${at.from}`);
    const both = back && back.needs === needs && back.at.via === at.via;
    if (both) paired.add(back);
    return [
      {
        key: linkId(d),
        keys: both ? [linkId(d), linkId(back)] : [linkId(d)],
        from: { room, part: at.from },
        to: { room: at.to, part: at.to_part },
        via: at.via,
        needs,
        why,
        ends,
        heights,
      },
    ];
  });
  const fetched = checks.map((d): DraftLine => {
    const { room, part, needs, why, ends, heights } = d;
    return {
      key: checkId(d),
      keys: [checkId(d)],
      from: { room, part },
      to: d.name,
      via: null,
      needs,
      why,
      ends,
      heights,
    };
  });
  return [...lines, ...fetched];
}

/** Those of `drafts` whose zones are on the map still, with no link or
 * check of their own by now. */
export const stillOpen = (drafts: DevDrafts, { rooms, links }: DevRooms) => {
  const zone = (room: number, part: string) =>
    rooms.find((r) => isPart(r, { room, part }));
  const linked = (d: DevLinkDraft) =>
    links.some(
      (l) =>
        l.from_room === d.room &&
        l.from === d.at.from &&
        l.to === d.at.to &&
        l.to_part === d.at.to_part,
    );
  return each(
    drafts,
    (d) =>
      zone(d.room, d.at.from) && zone(d.at.to, d.at.to_part) && !linked(d)
        ? [d]
        : [],
    (d) => {
      const from = zone(d.room, d.part);
      return from && !from.rules.some((r) => r.hash === d.hash) ? [d] : [];
    },
  );
};

/** Those of `drafts` that the map's links and the rest of them cover, by
 * their keys: undefined while a rule being typed doesn't read. */
export async function coveredIn(drafts: DevDrafts) {
  const covered = await call(commands.devCoveredDrafts(drafts));
  if (!covered) return draftsNow()?.covered;
  return [
    ...drafts.links.filter((_, i) => covered.links[i]).map(linkId),
    ...drafts.checks.filter((_, i) => covered.checks[i]).map(checkId),
  ];
}

/** Shows the draft `key` picked, or none if it was. */
export const pickDraft = (key: string) =>
  setDrafts({ picked: draftsNow()?.picked === key ? undefined : key });

/** Drops the drafts of `line`: they aren't saved. */
export function dropDraft({ keys }: DraftLine) {
  const found = draftsNow()?.found;
  if (found) setDrafts({ found: without(found, keys), picked: undefined });
}

/** Has the drafts of `line` ask for `needs`, both ways where it goes both.
 * They're listed from then on, whatever covers them. */
export function ruleDraft({ keys }: DraftLine, needs: string) {
  const found = draftsNow()?.found;
  if (!found) return;
  const ruled = <T extends object>(d: T, id: string) =>
    keys.includes(id) ? { ...d, needs, kept: true } : d;
  setDrafts({
    found: each(
      found,
      (d) => [ruled(d, linkId(d))],
      (d) => [ruled(d, checkId(d))],
    ),
  });
}
