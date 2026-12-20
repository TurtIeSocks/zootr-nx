import type { SongView } from "@/bindings";
import { clock } from "@/lib/audio";

/** Props for {@link SongLength}. */
interface SongLengthProps {
  song: SongView;
}

/** A custom song's length, and where it loops or that it plays once. */
export function SongLength({ song }: SongLengthProps) {
  const loop =
    song.loop_ms === null
      ? "loops whole"
      : `loops from ${clock(song.loop_ms / 1000)}`;

  return (
    <>
      <code>{clock(song.ms / 1000)}</code>
      {song.looping ? ` ${loop}` : " once"}
    </>
  );
}
