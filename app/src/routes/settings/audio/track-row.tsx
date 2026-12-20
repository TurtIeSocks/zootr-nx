import { RotateCcw } from "lucide-react";
import { memo } from "react";
import type { TrackView } from "@/bindings";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  bandNote,
  length,
  setTrack,
  songsFor,
  type TrackMode,
  trackMode,
  VANILLA,
} from "@/lib/audio";
import { useBusy } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { PlayButton } from "@/routes/settings/audio/play-button";
import {
  donorOf,
  draftOf,
  useDonors,
  useTrackPick,
} from "@/routes/settings/audio/track-pick";
import type { usePlayer } from "@/routes/settings/audio/use-player";

const TRACK_MODES: { id: TrackMode; label: string }[] = [
  { id: "pool", label: "Pool" },
  { id: "vanilla", label: "Vanilla" },
  { id: "pick", label: "Pick" },
];

/** Props for {@link TrackRow}. */
interface TrackRowProps {
  track: TrackView;
  catalog: TrackView[];
  /** Null without game assets: no play button. */
  player: ReturnType<typeof usePlayer> | null;
}

/** One track: its name, play, Pool, Vanilla or Pick, the picked song and
 * its length. Each part reads its own pick, so a pick redraws its row's
 * parts only. */
export const TrackRow = memo(function TrackRow({
  track,
  catalog,
  player,
}: TrackRowProps) {
  return (
    <li className="flex flex-col gap-2 px-3 py-2.5">
      <div className="flex flex-wrap items-center gap-3">
        <div className="flex min-w-40 flex-1 flex-col">
          <span className="font-medium text-sm">{track.label}</span>
          <span className="text-ink-muted text-xs">
            <TrackLength track={track} catalog={catalog} />
            {track.gives_none && (
              <Tip tip={track.gives_none}>
                <span className="ml-2 text-ink-faint">receives only</span>
              </Tip>
            )}
          </span>
        </div>
        {player && <PlayButton player={player} track={track} />}
        <ModeSwitch track={track} catalog={catalog} />
        <div className="w-52">
          <SongSelect track={track} catalog={catalog} />
        </div>
        <ResetTrack track={track} />
      </div>
      <TrackNote track={track} catalog={catalog} />
    </li>
  );
});

/** Props for the parts of a row that read its pick. */
interface PartProps {
  track: TrackView;
  catalog: TrackView[];
}

/** The track's length, or its picked song's. Subscribes to the pick. */
function TrackLength({ track, catalog }: PartProps) {
  const donor = donorOf(useDonors(catalog), track, useTrackPick(track.id));

  return <code>{length(donor ?? track)}</code>;
}

/** Pool, Vanilla or Pick. Subscribes to the pick and the request. */
function ModeSwitch({ track, catalog }: PartProps) {
  const store = useSaveDraft();
  const busy = useBusy();

  const mode = trackMode(draftOf(track.id, useTrackPick(track.id)), track.id);

  return (
    <Segmented
      options={TRACK_MODES}
      value={mode}
      onValueChange={(m) =>
        store(
          setTrack(
            track.id,
            m === "pool"
              ? undefined
              : m === "vanilla"
                ? VANILLA
                : songsFor(catalog, track)[0]?.id,
          ),
        )
      }
      disabled={busy}
      aria-label={`${track.label}: its pool, vanilla, or a picked song`}
    />
  );
}

/** The song picker, while the mode is Pick. Subscribes to the pick and the
 * request. */
function SongSelect({ track, catalog }: PartProps) {
  const store = useSaveDraft();
  const busy = useBusy();
  const pick = useTrackPick(track.id);

  if (trackMode(draftOf(track.id, pick), track.id) !== "pick") return null;

  return (
    <Select
      value={pick}
      disabled={busy}
      onValueChange={(id) => store(setTrack(track.id, id))}
    >
      <SelectTrigger className="w-full" aria-label={`${track.label}'s song`}>
        <SelectValue />
      </SelectTrigger>
      <SongOptions track={track} catalog={catalog} />
    </Select>
  );
}

/** The songs the track may pick: its pool's, the custom folder's among
 * them. Subscribes to the folder's songs. */
function SongOptions({ track, catalog }: PartProps) {
  const donors = useDonors(catalog);

  const songs = songsFor(donors, track);

  return (
    <SelectContent align="start">
      {songs.map((s) => (
        <SelectItem key={s.id} value={s.id}>
          {s.label}
          {s.custom && (
            <span className="ml-2 text-primary-ink text-xs">custom</span>
          )}
          <span className="ml-2 text-ink-faint text-xs">
            {length(s)}
            {bandNote(track, s) && " · other length"}
          </span>
        </SelectItem>
      ))}
    </SelectContent>
  );
}

/** Puts the track back to its pool's song. Subscribes to the pick and the
 * request. */
function ResetTrack({ track }: Pick<PartProps, "track">) {
  const store = useSaveDraft();
  const busy = useBusy();

  const mode = trackMode(draftOf(track.id, useTrackPick(track.id)), track.id);

  return (
    <TipButton
      label={`Reset ${track.label}`}
      tip="Back to its pool"
      size="icon"
      variant="ghost"
      disabled={busy || mode === "pool"}
      onClick={() => store(setTrack(track.id))}
    >
      <RotateCcw />
    </TipButton>
  );
}

/** What differs about the picked song's length, when anything does.
 * Subscribes to the pick. */
function TrackNote({ track, catalog }: PartProps) {
  const donor = donorOf(useDonors(catalog), track, useTrackPick(track.id));
  const note = donor && bandNote(track, donor);

  return note ? <p className="text-ink-muted text-xs">{note}</p> : null;
}
