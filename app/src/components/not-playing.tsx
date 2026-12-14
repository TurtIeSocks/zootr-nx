import { Gamepad2 } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { useRoute } from "@/stores/route";
import { go } from "@/stores/shell";
import { usePlaying } from "@/stores/tracked";

/** What a view of the running game shows in a run that isn't the one
 * playing: there's no save to fall back on. */
export function NotPlaying() {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 py-12 text-center">
      <Gamepad2 aria-hidden className="size-7 text-ink-muted" />
      <p className="text-[13px] text-ink-muted">
        Play this run to see it live.
      </p>
      <Button
        variant="secondary"
        className="mt-1"
        onClick={() => go({ tab: "Play" })}
      >
        Go to Play
      </Button>
    </div>
  );
}

/** `children` while the run open is the one playing, else
 * {@link NotPlaying}. Outside a run, `children` as they are. */
export function WhilePlaying({ children }: { children: ReactNode }) {
  const run = useRoute((s) => s.run);

  const playing = usePlaying();

  return run !== null && !playing ? <NotPlaying /> : children;
}
