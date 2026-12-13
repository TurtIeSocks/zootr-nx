import { Gamepad2, Play } from "lucide-react";
import { WhyButton } from "@/components/why-button";
import { play } from "@/routes/dev/requests";
import { useDev } from "@/stores/dev";

/** What the body shows while the game can't be read: how to start it. */
export function NotRunning() {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center">
      <Gamepad2 aria-hidden className="size-7 text-ink-muted" />
      <h2 className="font-semibold text-[15px]">
        Start the game to use the dev panel
      </h2>
      <p className="text-[13px] text-ink-muted">
        Warps, gives and values wait until the game can be read. The tabs above
        still show their lists.
      </p>
      <NotRunningButton />
    </div>
  );
}

function NotRunningButton() {
  const target = useDev((s) => s.target);
  const running = useDev((s) => s.activity.running?.what);

  if (!target) return null;

  return (
    <WhyButton
      variant="secondary"
      className="mt-1"
      why={running && `Wait for ${running} to finish`}
      onClick={() => void play(target)}
    >
      <Play />
      Play {target}
    </WhyButton>
  );
}
