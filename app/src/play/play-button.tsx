import { Loader2, Play } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { WhyButton } from "@/components/why-button";
import { playBlocked } from "@/lib/config";
import { useRequest } from "@/lib/request";
import { RebuildDialog } from "@/play/rebuild-dialog";
import { launchRun } from "@/stores/run-play";
import {
  rebuild,
  stale,
  useBuild,
  useSeeds,
  useTargetRunning,
} from "@/stores/seeds";
import { fix } from "@/stores/shell";

/** Props for {@link PlayButton}. */
interface PlayButtonProps {
  row: RunRow;
  /** What the button says. */
  label?: string;
}

/** Launches the run on its target. A game whose build lacks the installed
 * hook patch asks first. Runs in the request around it, which tells it
 * apart from another job. */
export function PlayButton({ row, label = "Play" }: PlayButtonProps) {
  const { id, target: name } = row.run;
  const play = useRequest();
  const build = useBuild(name);
  const running = useTargetRunning(name);
  const [busy] = useSeeds.usePath("busy");
  const [asking, setAsking] = useState<string>();
  const start = () => play.run(() => launchRun(id));
  const why = playBlocked(name, running);
  return (
    <>
      <WhyButton
        size="lg"
        disabled={busy || play.busy}
        why={why}
        onWhy={() => fix(why)}
        onClick={() => (stale(build) ? setAsking(name) : start())}
      >
        {play.busy ? <Loader2 className="animate-spin" /> : <Play />}
        {label}
      </WhyButton>
      <RebuildDialog
        name={asking}
        build={build}
        onClose={() => setAsking(undefined)}
        onPlay={start}
        onRebuild={() =>
          play.run(async () => {
            // A rebuild that ends without the build current throws.
            if (await rebuild(name)) await launchRun(id);
          })
        }
      />
    </>
  );
}
