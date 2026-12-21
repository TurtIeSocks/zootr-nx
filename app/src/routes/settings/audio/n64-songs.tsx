import type { SongView } from "@/bindings";
import type { ShownPool } from "@/lib/audio";
import { useCustomSongs } from "@/stores/custom-songs";
import { useDraft } from "@/stores/draft";
import { PlayButton } from "./play-button";
import { PoolsSelect } from "./pools-select";
import { SongLength } from "./song-length";
import type { usePlayer } from "./use-player";

/** Props for {@link N64Songs}. */
interface N64SongsProps {
  pool: ShownPool;
  /** Null without game assets: no play button. */
  player: ReturnType<typeof usePlayer> | null;
}

/** The N64 game's songs that join `pool`, with N64 music on: donors its
 * shuffle and picks draw from. */
export function N64Songs({ pool, player }: N64SongsProps) {
  const folder = useDraft((s) => s.config.music) ?? "";

  const all = useCustomSongs((s) => s.folders[folder]?.songs);

  const n64 = useDraft((s) => s.config.audio.n64);

  const songs = n64
    ? (all ?? []).filter((s) => s.n64 && s.pools.includes(pool))
    : [];

  if (songs.length === 0) return null;

  return (
    <section className="flex flex-col gap-2">
      <div className="flex flex-col">
        <h3 className="font-semibold text-sm">N64 songs</h3>
        <span className="text-ink-muted text-xs">
          Played from your N64 ROM wherever this pool shuffles or a track picks
          one.
        </span>
      </div>
      <ul className="flex flex-col divide-y divide-line">
        {songs.map((song) => (
          <N64SongRow key={song.path} song={song} pool={pool} player={player} />
        ))}
      </ul>
    </section>
  );
}

/** Props for {@link N64SongRow}. */
interface N64SongRowProps {
  song: SongView;
  pool: ShownPool;
  player: ReturnType<typeof usePlayer> | null;
}

/** One N64 song: its title, length and loop, play, and its pools while
 * there's a music folder to keep them in. */
function N64SongRow({ song, pool, player }: N64SongRowProps) {
  return (
    <li className="flex flex-wrap items-center gap-3 px-3 py-2.5">
      <div className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">{song.title}</span>
        <span className="text-ink-muted text-xs">
          <SongLength song={song} />
        </span>
      </div>
      {player && <N64Play song={song} pool={pool} player={player} />}
      <PoolsSelect song={song} />
    </li>
  );
}

/** Props for {@link N64Play}. */
interface N64PlayProps {
  song: SongView;
  pool: ShownPool;
  player: ReturnType<typeof usePlayer>;
}

/** Plays the song as this pool's donor. */
function N64Play({ song, pool, player }: N64PlayProps) {
  const folder = useDraft((s) => s.config.music) ?? "";

  const tracks = useCustomSongs((s) => s.folders[folder]?.tracks);

  const track = tracks?.find((t) => t.id === song.donor && t.pool === pool);

  if (!track) return null;

  return <PlayButton player={player} track={track} />;
}
