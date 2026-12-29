import type { PaletteView, Pick, Picked } from "@/bindings";
import type { FullConfig } from "@/lib/config";
import { modsTag, onMods } from "@/lib/mods";
import { schemeUrl } from "@/lib/platform";
import { type Change, without } from "@/lib/saved-sets";
import { currentScope, runOf } from "@/lib/scope";
import { draftNow } from "@/stores/draft";

/** The picker's preset swatches: plain colors with names, not a mode. */
export const PRESETS: readonly [name: string, hex: string][] = [
  ["Kokiri Green", "#2f8f3a"],
  ["Goron Red", "#b0201e"],
  ["Zora Blue", "#2a55c0"],
  ["Navi White", "#e8f2ff"],
  ["Gold", "#d4a020"],
  ["Silver", "#b8bcc4"],
  ["Black", "#1a1a1a"],
  ["White", "#f4f4f4"],
  ["Purple", "#7a30b0"],
  ["Pink", "#e060a8"],
  ["Orange", "#e07018"],
  ["Teal", "#18a0a0"],
];

/** What a palette's row sets it to. */
export type Mode = "vanilla" | "random" | "color";

/** What `pick` is, as the row's three-way switch shows it. */
export const modeOf = (pick: Pick | undefined): Mode =>
  pick === undefined || pick === "vanilla"
    ? "vanilla"
    : pick === "random"
      ? "random"
      : "color";

/** The color `palette`'s swatch shows: the picked one, or vanilla's. */
export const swatchOf = (palette: PaletteView, pick: Pick | undefined) =>
  typeof pick === "object" ? pick.hex : (palette.vanilla[0] ?? "#000000");

/** `picked` with slot `slot` set to `hex`: the first, or a split one. */
export const withSlot = (picked: Picked, slot: number, hex: string): Picked =>
  slot === 0
    ? { ...picked, hex }
    : {
        ...picked,
        split: (picked.split ?? []).map((s, i) => (i === slot - 1 ? hex : s)),
      };

/** Sets palette `id` to `pick`. Vanilla leaves the draft, as it's what an
 * unnamed palette is. */
export const setPick =
  (id: string, pick: Pick): Change =>
  (c) => ({
    colors:
      pick === "vanilla" ? without(c.colors, id) : { ...c.colors, [id]: pick },
  });

/** Sets every unlocked palette of `ids` to what `pick` gives it. */
export const setAll =
  (ids: string[], pick: (id: string) => Pick): Change =>
  (c) => {
    const colors = { ...c.colors };
    for (const id of ids.filter((id) => !c.color_locks.includes(id))) {
      const p = pick(id);
      if (p === "vanilla") delete colors[id];
      else colors[id] = p;
    }
    return { colors };
  };

/** Locks palette `id` against Randomize and the resets, or unlocks it. */
export const toggleLock =
  (id: string): Change =>
  (c: FullConfig) => ({
    color_locks: c.color_locks.includes(id)
      ? c.color_locks.filter((l) => l !== id)
      : [...c.color_locks, id].sort(),
  });

/** What a preview shows of a palette. */
export interface PreviewOf {
  id: string;
  /** Which of its sheets (textures, then material spheres), from 0. */
  sheet: number;
  /** The color painted, or null for vanilla. */
  picked: Picked | null;
  /** Grey what the palette leaves alone. */
  changes?: boolean;
}

const digits = (hex: string) => hex.replace(/^#/, "");

/** A path on the backend's colors scheme, its query already begun, as this
 * platform reaches it: with the run whose mods it's drawn through, and
 * tagged with the on ones, so the webview never shows another set's cached
 * render. */
function colorsUrl(path: string) {
  const run = runOf(currentScope());
  const tag = modsTag(onMods(draftNow().overlays));
  const named = run === null ? path : `${path}&r=${run}`;
  return schemeUrl("zootr-colors", tag ? `${named}&m=${tag}` : named);
}

/** `query` with `picked`'s colors, for a render painted with them. */
function withColors(query: URLSearchParams, picked: Picked | null) {
  if (picked) {
    query.set("c", digits(picked.hex));
    for (const s of picked.split ?? []) query.append("s", digits(s));
  }
  return query;
}

/** The backend's render of `preview`, as the seed would paint it. */
export function previewUrl({ id, sheet, picked, changes }: PreviewOf) {
  const query = withColors(new URLSearchParams({ t: String(sheet) }), picked);
  if (changes) query.set("v", "changes");
  return colorsUrl(`${id}.png?${query}`);
}

/** Palette `id`'s model in view number `view`: the binary
 * `colors::model::mesh` writes. */
export const modelUrl = (id: string, view: number) =>
  colorsUrl(`${id}.model?v=${view}`);

/** Albedo `name` of palette `id`'s model, painted with `picked` when it's
 * one the palette paints. */
export function albedoUrl(id: string, name: string, picked: Picked | null) {
  const query = withColors(new URLSearchParams({ a: name }), picked);
  return colorsUrl(`${id}.png?${query}`);
}

/** A `#rrggbb` color's WCAG relative luminance, 0 for black to 1 for
 * white, or null for anything else. A `#rrggbbaa` one reads as its color:
 * what shows through it can't be known. */
export function luminance(color: string): number | null {
  const hex = /^#([0-9a-f]{6})(?:[0-9a-f]{2})?$/i.exec(color)?.[1];
  if (!hex) return null;
  const linear = (i: number) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(0) + 0.7152 * linear(2) + 0.0722 * linear(4);
}

/** Whether a background wants dark ink: black contrasts with it more than
 * white does, by WCAG's contrast ratio. Anything unreadable gets white. */
export function isLight(background: string): boolean {
  const l = luminance(background);
  if (l === null) return false;
  return (l + 0.05) / 0.05 > 1.05 / (l + 0.05);
}
