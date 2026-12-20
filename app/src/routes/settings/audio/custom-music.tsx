import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, X } from "lucide-react";
import { useEffect } from "react";
import type { Pool, SongView } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { clock } from "@/lib/audio";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { loadSongs, setSongPools, useCustomSongs } from "@/stores/custom-songs";
import { draftNow, saveDraft, useDraft } from "@/stores/draft";
import { N64Music } from "./n64-music";
import { N64Rom } from "./n64-rom";

/** The pools a song may join together: looping ones or one-shot ones,
 * never both. */
const POOL_CHOICES: { pools: Pool[]; label: string }[] = [
  { pools: ["area"], label: "Area" },
  { pools: ["battle"], label: "Battle" },
  { pools: ["area", "battle"], label: "Area and Battle" },
  { pools: ["fanfare"], label: "Fanfare" },
  { pools: ["event"], label: "Event" },
  { pools: ["fanfare", "event"], label: "Fanfare and Event" },
];

const keyOf = (pools: Pool[]) => pools.join("+");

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

/** The folder's songs, the N64 game's with N64 music on, and the files
 * left out, or why they couldn't be read. */
function Songs() {
  const folder = useDraft((s) => s.config.music) ?? "";

  const view = useCustomSongs((s) => s.folders[folder]);
  const error = useCustomSongs((s) => s.errors[folder]);

  const n64 = useDraft((s) => s.config.audio.n64);

  if (!folder && !n64) return null;

  if (error) return <p className="text-danger text-xs">{error}</p>;

  if (!view) return <p className="text-ink-muted text-xs">Reading…</p>;

  return (
    <div className="flex flex-col gap-3">
      {view.songs.length === 0 ? (
        <p className="text-ink-muted text-xs">No songs found.</p>
      ) : (
        <ul className="flex flex-col divide-y divide-line">
          {view.songs.map((song) => (
            <SongRow key={song.path} folder={folder} song={song} />
          ))}
        </ul>
      )}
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
  folder: string;
  song: SongView;
}

/** One song: its title, length and loop, and the pools it joins. */
function SongRow({ folder, song }: SongRowProps) {
  const loop =
    song.loop_ms === null
      ? "loops whole"
      : `loops from ${clock(song.loop_ms / 1000)}`;

  return (
    <li className="flex flex-wrap items-center gap-3 py-2">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">{song.title}</span>
        <span className="text-ink-muted text-xs">
          <code>{clock(song.ms / 1000)}</code>
          {song.looping ? ` ${loop}` : " once"}
          <span className="ml-2 text-ink-faint">{song.path}</span>
        </span>
      </div>
      <div className="w-48">
        <PoolsSelect folder={folder} song={song} />
      </div>
    </li>
  );
}

/** The pools a song joins, written to the folder's list as it changes:
 * fixed without a folder to write it to. */
function PoolsSelect({ folder, song }: SongRowProps) {
  const scope = useScope();
  const save = useRequestState();

  const set = (key: string) => {
    const draft = draftNow(scope);
    return setSongPools(
      folder,
      song.path,
      key.split("+") as Pool[],
      draft.n64_rom,
      draft.audio.n64 ?? false,
    );
  };

  return (
    <Select
      value={keyOf(song.pools)}
      disabled={save.busy || !folder}
      onValueChange={(key) => save.run(() => set(key))}
    >
      <SelectTrigger className="w-full" aria-label={`${song.title}'s pools`}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="start">
        {POOL_CHOICES.map((c) => (
          <SelectItem key={keyOf(c.pools)} value={keyOf(c.pools)}>
            {c.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
