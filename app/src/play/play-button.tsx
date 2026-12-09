import { Loader2, Play } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { WhyButton } from "@/components/why-button";
import { playBlocked } from "@/lib/config";
import { useRequest } from "@/lib/request";
import { PendingDialog } from "@/play/pending-dialog";
import { RebuildDialog } from "@/play/rebuild-dialog";
import { useRunDrift } from "@/play/run-drift";
import { generateRun, launchRun } from "@/stores/run-play";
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

/** Launches the run on its target. A ready run whose settings changed
 * since its seed asks first, and so does a game whose build lacks the
 * installed hook patch. Runs in the request around it, which tells it
 * apart from another job. */
export function PlayButton({ row, label = "Play" }: PlayButtonProps) {
  const { id, target: name } = row.run;
  const play = useRequest();
  const build = useBuild(name);
  const running = useTargetRunning(name);
  const [busy] = useSeeds.usePath("busy");
  const [asking, setAsking] = useState<string>();
  const [pending, setPending] = useState<number>();
  const drift = useRunDrift(row);
  const changes = drift.changes.length + drift.panes.length;
  const start = () => play.run(() => launchRun(id));
  const launch = () => (stale(build) ? setAsking(name) : start());
  const why = playBlocked(name, running);
  return (
    <>
      <WhyButton
        size="lg"
        disabled={busy || play.busy}
        why={why}
        onWhy={() => fix(why)}
        onClick={() =>
          row.state === "ready" && changes > 0 ? setPending(changes) : launch()
        }
      >
        {play.busy ? <Loader2 className="animate-spin" /> : <Play />}
        {label}
      </WhyButton>
      <PendingDialog
        changes={pending}
        onClose={() => setPending(undefined)}
        onPlay={launch}
        onGenerate={() => void generateRun(id, null)}
      />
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
