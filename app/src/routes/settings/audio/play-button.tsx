import { Loader2, Play, Square } from "lucide-react";
import type { TrackView } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { heard } from "@/lib/audio";
import { draftOf, useTrackPick } from "@/routes/settings/audio/track-pick";
import type { usePlayer } from "@/routes/settings/audio/use-player";

/** Props for {@link PlayButton}. */
interface PlayButtonProps {
  player: ReturnType<typeof usePlayer>;
  track: TrackView;
}

/** Plays or stops the song a row would play. Disabled when it has none to
 * play: vanilla music in sections. Subscribes to the track's pick. */
export function PlayButton({ player, track }: PlayButtonProps) {
  const id = heard(draftOf(track.id, useTrackPick(track.id)), track);
  const on = id !== null && player.playing === id;
  const loading = id !== null && player.loading === id;

  return (
    <Tip
      tip={
        id === null
          ? "It gives no song of its own: pick one to listen"
          : on
            ? "Stop"
            : "Listen"
      }
      wrap
    >
      <Button
        size="icon"
        variant="ghost"
        aria-label={`${on ? "Stop" : "Play"} ${track.label}`}
        aria-pressed={on}
        disabled={id === null}
        onClick={() => id && void player.toggle(id)}
      >
        {loading ? (
          <Loader2 className="animate-spin" />
        ) : on ? (
          <Square />
        ) : (
          <Play />
        )}
      </Button>
    </Tip>
  );
}
