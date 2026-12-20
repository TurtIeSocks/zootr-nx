import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { commands, type FolderView, type Pool } from "@/bindings";
import { call, message } from "@/lib/api";

interface CustomSongs {
  /** Each custom music folder as last read, by its path. */
  folders: Record<string, FolderView>;
  /** Why a folder couldn't be read, by its path. */
  errors: Record<string, string>;
}

/** The custom music folders' songs, as the backend last read them. Not
 * saved: the folder is read again each time the pane opens. */
export const useCustomSongs = create<CustomSongs>()(
  dotPath((): CustomSongs => ({ folders: {}, errors: {} })),
);

/** Keeps `view` as `folder`'s songs. */
const keep = (folder: string, view: FolderView) =>
  useCustomSongs.setState((s) => {
    const { [folder]: _, ...errors } = s.errors;
    return { folders: { ...s.folders, [folder]: view }, errors };
  });

/** Reads `folder`'s songs again, its N64 sequences played with the ROM
 * at `rom`, keeping why when it can't. Paths hold dots, so the maps are
 * set whole rather than by a dotted path. */
export async function loadSongs(folder: string, rom: string | null) {
  try {
    keep(folder, await call(commands.customSongs(folder, rom)));
  } catch (e) {
    useCustomSongs.setState((s) => ({
      errors: { ...s.errors, [folder]: message(e) },
    }));
  }
}

/** Sets the song at `path` in `folder` to join `pools`, the folder read
 * again with the ROM at `rom`. Throws when it can't, the songs kept as
 * they were. */
export async function setSongPools(
  folder: string,
  path: string,
  pools: Pool[],
  rom: string | null,
) {
  keep(folder, await call(commands.setSongPools(folder, path, pools, rom)));
}
