import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, X } from "lucide-react";
import { useEffect } from "react";
import type { SongView } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { loadSongs, useCustomSongs } from "@/stores/custom-songs";
import { saveDraft, useDraft } from "@/stores/draft";
import { N64Music } from "./n64-music";
import { N64Rom } from "./n64-rom";
import { PoolsSelect } from "./pools-select";
import { SongLength } from "./song-length";

/** The custom music folder: its picker, and the songs found in it with
 * each one's pools. */
export function CustomMusic() {
  const folder = useDraft((s) => s.config.music);
  const rom = useDraft((s) => s.config.n64_rom);
  const n64 = useDraft((s) => s.config.audio.n64);

  useEffect(() => {
    if (folder || n64) void loadSongs(folder, rom, n64 ?? false);
  }, [folder, rom, n64]);

  return (
    <section className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <FolderRow />
      <N64Rom />
      <N64Music />
      <Songs />
    </section>
  );
}

/** The folder, and its pick and clear buttons. */
function FolderRow() {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">Custom music folder</span>
        <FolderPath />
      </div>
      <PickFolder />
      <ClearFolder />
    </div>
  );
}

/** Where the folder is, or what one is for. */
function FolderPath() {
  const folder = useDraft((s) => s.config.music);

  return (
    <span className="break-all text-ink-muted text-xs">
      {folder ??
        "Your own WAV, Ogg and FLAC songs, Ship .o2r music packs and .ootrs sequences, which join the pools below."}
    </span>
  );
}

/** Picks the folder. */
function PickFolder() {
  const folder = useDraft((s) => s.config.music);
  const scope = useScope();
  const save = useRequestState();

  const pick = () =>
    save.run(async () => {
      const path = await open({ directory: true });
      if (path) await saveDraft({ music: path }, scope);
    });

  return (
    <Button variant="secondary" disabled={save.busy} onClick={pick}>
      <FolderOpen /> {folder ? "Change" : "Choose folder"}
    </Button>
  );
}

/** Clears the folder, while there is one. */
function ClearFolder() {
  const folder = useDraft((s) => s.config.music);
  const scope = useScope();
  const save = useRequestState();

  if (!folder) return null;

  return (
    <TipButton
      label="Clear the custom music folder"
      tip="Play the game's songs alone"
      size="icon"
      variant="ghost"
      disabled={save.busy}
      onClick={() => save.run(() => saveDraft({ music: null }, scope))}
    >
      <X />
    </TipButton>
  );
}

/** The folder's songs and the files left out, or why they couldn't be
 * read. The N64 game's songs show in their pools' tabs instead. */
function Songs() {
  const folder = useDraft((s) => s.config.music) ?? "";

  const view = useCustomSongs((s) => s.folders[folder]);
  const error = useCustomSongs((s) => s.errors[folder]);

  const n64 = useDraft((s) => s.config.audio.n64);

  const own = view?.songs.filter((s) => !s.n64) ?? [];

  if (!folder && !n64) return null;

  if (error) return <p className="text-danger text-xs">{error}</p>;

  if (!view) return <p className="text-ink-muted text-xs">Reading…</p>;

  return (
    <div className="flex flex-col gap-3">
      {folder &&
        (own.length === 0 ? (
          <p className="text-ink-muted text-xs">No songs in this folder.</p>
        ) : (
          <ul className="flex flex-col divide-y divide-line">
            {own.map((song) => (
              <SongRow key={song.path} song={song} />
            ))}
          </ul>
        ))}
      {view.left_out.length > 0 && (
        <ul className="flex flex-col gap-1 text-ink-muted text-xs">
          {view.left_out.map((l) => (
            <li key={l.path}>
              <code>{l.path}</code> left out: {l.why}
            </li>
          ))}
        </ul>
      )}
    </div>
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
