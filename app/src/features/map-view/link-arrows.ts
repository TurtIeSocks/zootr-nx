import type { LinkLine } from "@/bindings";
import { backOf, paired } from "@/features/map-view/links";
import type { Lane } from "@/lib/map/arrows";

/** An arrow on the map: what of the links between two parts it stands
 * for. */
export interface LinkArrow {
  key: string;
  /** The links it draws, the way it's drawn. */
  ways: LinkLine[];
  /** The key of the ways back, where each makes a pair with one of `ways`:
   * the one arrow has a head on each end. */
  back: string | null;
  lane: Lane;
}

/** Whether link `l` is of yours: drawn, or reviewed since derive guessed
 * it. The file of a hand-owned place holds both kinds. */
export const isYours = ({ line }: LinkLine) =>
  !line.guess && !line.at.path.endsWith(".derived.toml");

/** Whether `l` has an arrow of its own, which can be placed. */
export const isOwn = (l: LinkLine) => isYours(l) || l.ends !== null;

const from = (l: LinkLine) => `${l.from_room}:${l.from}`;
const to = (l: LinkLine) => `${l.to}:${l.to_part}`;

/** The key of the arrow that draws `l`. */
const keyOf = (l: LinkLine) =>
  `${from(l)}>${to(l)}${isOwn(l) ? `:${l.via}` : ""}`;

/** The arrows that draw `links` (map debug tools spec, "Placed arrows"):
 * each of yours has its own, and derive's share one from a part to another.
 * Links that go both ways are one arrow. */
export function arrowsOf(links: LinkLine[]): LinkArrow[] {
  const by = new Map<string, LinkLine[]>();
  for (const l of links) by.set(keyOf(l), [...(by.get(keyOf(l)) ?? []), l]);
  const drawn = new Set<string>();
  const arrows: Omit<LinkArrow, "lane">[] = [];
  for (const [key, ways] of by) {
    if (drawn.has(key)) continue;
    const back = backKey(links, ways);
    const both = back !== null && by.get(back)?.length === ways.length;
    if (both) drawn.add(back);
    arrows.push({ key, ways, back: both ? back : null });
  }
  return inLanes(arrows);
}

/** The key of the one arrow that has the link back of each of `ways`, none
 * where one isn't half of a pair, or they're of more than one. */
function backKey(links: LinkLine[], ways: LinkLine[]) {
  const keys = ways.map((l) => {
    const back = backOf(links, l);
    return back && paired(l, back) ? keyOf(back) : null;
  });
  const [first = null] = keys;
  return keys.every((k) => k === first) ? first : null;
}

/** `arrows`, each with its lane. From label to label the first that goes
 * both ways is straight, and the rest bow to their right, so two that go
 * opposite ways run beside each other. */
function inLanes(arrows: Omit<LinkArrow, "lane">[]): LinkArrow[] {
  const by = new Map<string, Omit<LinkArrow, "lane">[]>();
  for (const a of arrows)
    by.set(sidesOf(a), [...(by.get(sidesOf(a)) ?? []), a]);
  return arrows.map((arrow) => {
    const all = by.get(sidesOf(arrow)) ?? [];
    const straight = all.find((a) => a.back !== null);
    const beside = all.filter(
      (a) => a !== straight && startOf(a) === startOf(arrow),
    );
    const bow = arrow === straight ? 0 : 0.15 * (beside.indexOf(arrow) + 1);
    return { ...arrow, lane: { nth: all.indexOf(arrow), of: all.length, bow } };
  });
}

/** The part an arrow leaves. */
const startOf = ({ ways }: Pick<LinkArrow, "ways">) =>
  ways.slice(0, 1).map(from).join();

/** The two parts an arrow joins, the same for one the other way. */
const sidesOf = ({ ways }: Pick<LinkArrow, "ways">) =>
  ways
    .slice(0, 1)
    .flatMap((l) => [from(l), to(l)])
    .sort()
    .join();

/** The arrow among `links`' that key `key` names, either way of it. */
export const arrowAt = (links: LinkLine[], key: string) =>
  arrowsOf(links).find((a) => a.key === key || a.back === key);
