import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, type MusicView, type Pool } from "@/bindings";
import { call, message } from "@/lib/api";
import type { FullConfig } from "@/lib/config";

interface CustomSongs {
  /** The music folders' songs and the N64 game's, as last read. */
  view: MusicView | null;
  /** Why they couldn't be read. */
  error: string | null;
}

/** The custom songs, as the backend last read them. Not saved: they are
 * read again each time the pane opens. */
export const useCustomSongs = create<CustomSongs>()(
  dotPath((): CustomSongs => ({ view: null, error: null })),
);

/** The latest read asked for: an older one that answers late is dropped. */
let asked = 0;

/** Reads the songs in `folders`, their N64 sequences played with the ROM
 * at `rom`, and with `n64` the N64 game's own songs in the pools
 * `n64Pools` sets, keeping why when it can't. */
export async function loadSongs(
  folders: string[],
  rom: string | null,
  n64: boolean,
  n64Pools: Record<string, Pool[]>,
) {
  const mine = ++asked;
  try {
    const view = await call(commands.customSongs(folders, rom, n64, n64Pools));
    if (mine === asked) useCustomSongs.setState({ view, error: null });
  } catch (e) {
    if (mine === asked) useCustomSongs.setState({ error: message(e) });
  }
}

/** Reads the songs again from `config`'s music folders, ROM and N64
 * music. */
export const reloadSongs = (config: FullConfig) =>
  loadSongs(
    config.music,
    config.n64_rom,
    config.audio.n64 ?? false,
    config.audio.n64_pools ?? {},
  );

/** Sets the song at `path` in music folder `folder` to join `pools`, in
 * the folder's list. Throws when it can't. */
export async function setSongPools(
  folder: string,
  path: string,
  pools: Pool[],
) {
  await call(commands.setSongPools(folder, path, pools));
}
