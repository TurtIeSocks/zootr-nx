import { type ReactNode, useState } from "react";
import type { RunRow } from "@/bindings";
import { playBlocked } from "@/lib/config";
import type { RequestController } from "@/lib/request";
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

/** What launching a run takes, for a button or a menu item to use. */
export interface Play {
  /** Starts the launch, after the asks it owes: settings changed since
   * the seed, a game build without the installed hook patch. */
  click: () => void;
  /** Why it can't launch now, or "". */
  why: string;
  /** Another job runs, or this launch does. */
  disabled: boolean;
  /** This launch runs. */
  busy: boolean;
  /** The dialogs those asks open: render them beside whatever calls
   * `click`. */
  dialogs: ReactNode;
}

/** Launches run `row` on its target through `play`, the request its
 * failure belongs to. A ready run whose settings changed since its seed
 * asks first, and so does a game whose build lacks the installed hook
 * patch. */
export function usePlay(row: RunRow, play: RequestController): Play {
  const { id, target: name } = row.run;
  const build = useBuild(name);
  const running = useTargetRunning(name);
  const [busy] = useSeeds.usePath("busy");
  const [asking, setAsking] = useState<string>();
  const [pending, setPending] = useState<number>();
  const drift = useRunDrift(row);
  const changes = drift.changes.length + drift.panes.length;
  const start = () => play.run(() => launchRun(id));
  const launch = () => (stale(build) ? setAsking(name) : start());
  return {
    click: () =>
      row.state === "ready" && changes > 0 ? setPending(changes) : launch(),
    why: playBlocked(name, running),
    disabled: busy || play.busy,
    busy: play.busy,
    dialogs: (
      <>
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
    ),
  };
}
