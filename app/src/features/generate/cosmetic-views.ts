import type { AudioDraft, Pick, SeasonPick } from "@/bindings";
import type { ExtraView } from "@/features/generate/tiles";
import { POOL_LABELS, type ShownPool } from "@/lib/audio";
import { palettes } from "@/lib/catalogs";
import { PRESETS } from "@/lib/colors";
import { count } from "@/lib/format";
import { seasonWords } from "@/lib/season";

/** A palette's name from any catalog read so far, else its id: reading
 * one checks every palette against the dump, too slow for a tile. */
function paletteName(id: string) {
  for (const list of palettes.values()) {
    const found = list.find((p) => p.id === id);
    if (found) return found.label;
  }
  return id;
}

/** A pick in words: Random, a preset's name, or its color. */
function pickWords(pick: Pick) {
  if (typeof pick === "string") return pick === "random" ? "Random" : "";
  return PRESETS.find(([, hex]) => hex === pick.hex)?.[0] ?? pick.hex;
}

/** The Colors tile: the season, the Christmas lights and each palette set
 * off vanilla. Null with none. */
export function colorsView(
  colors: Record<string, Pick>,
  season: SeasonPick,
  lights: boolean,
): ExtraView | null {
  const chips = [
    ...(season === "vanilla" ? [] : [`Season: ${seasonWords(season)}`]),
    ...(lights ? ["Christmas lights"] : []),
    ...Object.entries(colors)
      .filter(([, p]) => p !== "vanilla")
      .map(([id, p]) => `${paletteName(id)}: ${pickWords(p)}`),
  ];
  return chips.length === 0 ? null : { meta: `${chips.length} set`, chips };
}

/** The Audio tile: each pool off vanilla and how many tracks are picked.
 * Null with neither. */
export function audioView(audio: AudioDraft): ExtraView | null {
  const pools = Object.entries(audio.pools ?? {}).filter(
    ([, m]) => m && m !== "vanilla",
  );
  const tracks = Object.keys(audio.tracks ?? {}).length;
  const n = pools.length + (tracks > 0 ? 1 : 0);
  if (n === 0) return null;
  return {
    meta: `${n} set`,
    chips: [
      ...pools.map(
        ([pool, mode]) =>
          `${POOL_LABELS[pool as ShownPool] ?? pool}: ${mode?.charAt(0).toUpperCase()}${mode?.slice(1)}`,
      ),
      ...(tracks > 0 ? [`${count(tracks, "track")} picked`] : []),
    ],
  };
}
