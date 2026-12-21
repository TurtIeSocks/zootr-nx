import { X } from "lucide-react";
import type { SongView } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { useCustomSongs } from "@/stores/custom-songs";
import { saveDraft } from "@/stores/draft";
import { LeftOut } from "./left-out";
import { PoolsSelect } from "./pools-select";
import { SongLength } from "./song-length";

/** Props for {@link MusicFolder}. */
interface MusicFolderProps {
  folder: string;
}

/** One music folder: where it is, its remove button, its songs with each
 * one's pools, and the files left out of it. */
export function MusicFolder({ folder }: MusicFolderProps) {
  return (
    <div className="flex flex-col gap-2 rounded-md border border-line p-3">
      <div className="flex items-center gap-3">
        <span className="min-w-40 flex-1 break-all font-medium text-sm">
          {folder}
        </span>
        <RemoveFolder folder={folder} />
      </div>
      <FolderSongs folder={folder} />
      <LeftOut folder={folder} />
    </div>
  );
}

/** Takes the folder out of the list. */
function RemoveFolder({ folder }: MusicFolderProps) {
  const scope = useScope();
  const save = useRequestState();

  const remove = () =>
    save.run(() =>
      saveDraft((c) => ({ music: c.music.filter((f) => f !== folder) }), scope),
    );

  return (
    <TipButton
      label="Remove this music folder"
      tip="Its songs leave the pools"
      size="icon"
      variant="ghost"
      disabled={save.busy}
      onClick={remove}
    >
      <X />
    </TipButton>
  );
}

/** The songs found in the folder. */
function FolderSongs({ folder }: MusicFolderProps) {
  const songs = useCustomSongs((s) => s.view?.songs);

  const own = (songs ?? []).filter((s) => s.folder === folder);

  if (!songs) return <p className="text-ink-muted text-xs">Reading…</p>;

  if (own.length === 0)
    return <p className="text-ink-muted text-xs">No songs in this folder.</p>;

  return (
    <ul className="flex flex-col divide-y divide-line">
      {own.map((song) => (
        <SongRow key={song.path} song={song} />
      ))}
    </ul>
  );
}

/** Props for {@link SongRow}. */
interface SongRowProps {
  song: SongView;
}

/** One of the folder's songs: its title, length and loop, and the pools it
 * joins. */
function SongRow({ song }: SongRowProps) {
  return (
    <li className="flex flex-wrap items-center gap-3 py-2">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">{song.title}</span>
        <span className="text-ink-muted text-xs">
          <SongLength song={song} />
          <span className="ml-2 text-ink-faint">{song.path}</span>
        </span>
      </div>
      <PoolsSelect song={song} />
    </li>
  );
}
