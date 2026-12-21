import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { loadSongs, useCustomSongs } from "@/stores/custom-songs";
import { saveDraft, useDraft } from "@/stores/draft";
import { LeftOut } from "./left-out";
import { MusicFolder } from "./music-folder";
import { N64Music } from "./n64-music";
import { N64Rom } from "./n64-rom";

/** The custom music folders, each with the songs found in it and each
 * one's pools, then the N64 ROM and music. */
export function CustomMusic() {
  const folders = useDraft((s) => s.config.music);
  const rom = useDraft((s) => s.config.n64_rom);
  const n64 = useDraft((s) => s.config.audio.n64);
  const n64Pools = useDraft((s) => s.config.audio.n64_pools);

  useEffect(() => {
    void loadSongs(folders, rom, n64 ?? false, n64Pools ?? {});
  }, [folders, rom, n64, n64Pools]);

  return (
    <section className="flex flex-col gap-3 rounded-lg border border-line p-4">
      <FoldersHead />
      <Folders />
      <ReadError />
      <N64Rom />
      <N64Music />
      <LeftOut folder={null} />
    </section>
  );
}

/** What the folders are for, and the button that adds one. */
function FoldersHead() {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">Custom music folders</span>
        <span className="text-ink-muted text-xs">
          Your own WAV, Ogg and FLAC songs, Ship .o2r music packs and .ootrs
          sequences, which join the pools below. A song in two folders plays
          from the first.
        </span>
      </div>
      <AddFolder />
    </div>
  );
}

/** Each folder, in the order they're read. */
function Folders() {
  const folders = useDraft((s) => s.config.music);

  return folders.map((folder) => <MusicFolder key={folder} folder={folder} />);
}

/** Adds a folder, unless it's already there. */
function AddFolder() {
  const scope = useScope();
  const save = useRequestState();

  const pick = () =>
    save.run(async () => {
      const path = await open({ directory: true });
      if (!path) return;
      await saveDraft(
        (c) => ({
          music: c.music.includes(path) ? c.music : [...c.music, path],
        }),
        scope,
      );
    });

  return (
    <Button variant="secondary" disabled={save.busy} onClick={pick}>
      <FolderPlus /> Add folder
    </Button>
  );
}

/** Why the songs couldn't be read at all. */
function ReadError() {
  const error = useCustomSongs((s) => s.error);

  if (!error) return null;

  return <p className="text-danger text-xs">{error}</p>;
}
