import type { DevLinkAt, LinkLine } from "@/bindings";

/** The ways a link may go, as a room file writes them. */
export const VIAS = [
  "walk",
  "door",
  "drop",
  "step",
  "climb",
  "crawl",
  "jump",
  "hover",
  "hookshot",
  "longshot",
  "swim",
  "dive",
  "sink",
  "fall",
  "event",
  "ride",
].map((v) => ({ id: v, label: v }));

/** Link `l` as its writers name it. */
export const atOf = (l: LinkLine): DevLinkAt => ({
  leaf: l.leaf,
  from: l.from,
  to: l.to,
  to_part: l.to_part,
  via: l.via,
});

/** The link back of `l` among `links`: from where it goes to where it
 * leaves, the same way. */
export const backOf = (links: LinkLine[], l: LinkLine) =>
  links.find(
    (b) =>
      b.from_room === l.to &&
      b.from === l.to_part &&
      b.to === l.from_room &&
      b.to_part === l.from &&
      b.via === l.via,
  );

/** Whether `l` and its link back are a pair: the same rule, both on or
 * both off. */
export const paired = (l: LinkLine, back: LinkLine | undefined) =>
  back !== undefined && back.line.needs === l.line.needs && back.off === l.off;
