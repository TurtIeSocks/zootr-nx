/** Each way a link goes by, as its arrow's colour: the common ones apart,
 * the rest the ink's. */
const VIA_COLOR: Record<string, string> = {
  walk: "var(--color-ink-muted)",
  door: "hsl(275 55% 55%)",
  drop: "hsl(210 70% 50%)",
  fall: "hsl(210 70% 50%)",
  climb: "hsl(140 55% 38%)",
  crawl: "hsl(45 80% 42%)",
  jump: "hsl(30 85% 50%)",
  swim: "hsl(185 70% 40%)",
  dive: "hsl(185 70% 40%)",
  hookshot: "hsl(350 65% 50%)",
  longshot: "hsl(350 65% 50%)",
};

/** The colour of a link that goes by `via`. */
export const viaColor = (via: string) =>
  VIA_COLOR[via] ?? "var(--color-ink-muted)";
