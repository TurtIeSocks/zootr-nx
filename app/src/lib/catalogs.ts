import {
  commands,
  type PaletteView,
  type PlandoOptions,
  type TrackView,
} from "@/bindings";
import { call } from "@/lib/api";
import { currentScope, runOf, useScope } from "@/lib/scope";
import { onMods } from "@/settings/mods";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";

/** Each palette catalog read, by {@link usePaletteKey}. Reading checks every
 * palette against the dump, which takes a while, so it's read once and
 * kept until the app quits. */
export const palettes = new Map<string, PaletteView[]>();

/** The palettes' key: the scope, the dump, game assets setting and on mods
 * they're read with. */
export function usePaletteKey() {
  const [game] = useConfig.usePath("config.game");
  const [art] = useConfig.usePath("config.game_assets");
  const mods = useDraft((s) => s.config.overlays);
  return `${runOf(useScope())}\n${game}\n${art}\n${onMods(mods)}`;
}

/** The palettes for `key`, read once. Kept even when no one waits on it
 * any more. */
export async function readPalettes(
  key: string,
  scope = currentScope(),
): Promise<PaletteView[]> {
  const kept = palettes.get(key);
  if (kept) return kept;
  const read = await call(commands.colorsCatalog(scope));
  palettes.set(key, read);
  return read;
}

/** The tracks, read once: they're the game's, the same in every dump. */
let tracks: Promise<TrackView[]> | undefined;

export function readTracks(): Promise<TrackView[]> {
  tracks ??= commands.audioCatalog().catch((e) => {
    tracks = undefined;
    throw e;
  });
  return tracks;
}

/** The checks and items a plando can pin, with the current settings. */
export const readPlando = (): Promise<PlandoOptions> =>
  call(commands.plandoOptions(currentScope()));
