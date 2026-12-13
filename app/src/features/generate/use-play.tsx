import { type ReactNode, useState } from "react";
import type { RunRow } from "@/bindings";
import { PendingDialog } from "@/features/generate/pending-dialog";
import { RebuildDialog } from "@/features/generate/rebuild-dialog";
import { playBlocked } from "@/lib/config";
import type { RequestController } from "@/lib/request";
import { scopeOf } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { draftNow, loadDraft } from "@/stores/draft";
import { generateRun, launchRun } from "@/stores/run-play";
import { measure } from "@/stores/scope-drift";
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
  const busy = useSeeds((s) => s.busy);
  const [asking, setAsking] = useState<string>();
  const [pending, setPending] = useState<number>();
  const start = () => play.run(() => launchRun(id));
  const launch = () => (stale(build) ? setAsking(name) : start());
  return {
    click: () => {
      if (row.state !== "ready") return launch();
      // Measured on the click, not on each render: a Home with every row's
      // menu holding Continue read every run's draft as it opened.
      void loadDraft(id)
        .catch(() => {})
        .then(() => {
          const changes = driftCount(row);
          return changes > 0 ? setPending(changes) : launch();
        });
    },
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

/** How many settings and pane entries run `row`'s draft changed since its
 * seed, by its draft as kept now. */
function driftCount(row: RunRow): number {
  const config = draftNow(scopeOf(row.run.id));
  const drift = measure(useConfig.getState().schema, config, row);
  return drift.changes.length + drift.panes.length;
}
