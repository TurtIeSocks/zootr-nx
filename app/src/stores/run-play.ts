import type { Channel } from "@tauri-apps/api/core";
import { commands, STEPS, type StepEvent } from "@/bindings";
import { call } from "@/lib/api";
import { load, useRuns } from "@/stores/runs";
import { run, stepping, useSeeds } from "@/stores/seeds";

/** What a run's command sends its steps down. */
type Send = (steps: Channel<StepEvent>) => Promise<unknown>;

/** How many steps a run that builds a seed and installs it takes: every
 * step up to installing. */
const built = () => STEPS.findIndex((s) => s.step === "installing") + 1;

/** The row of run `id`, as the list last read it. */
const rowOf = (id: string) =>
  useRuns.getState().rows.find((r) => r.run.id === id);

/** What a run's action says in its toast, when it isn't making a seed. */
interface Words {
  working: string;
  /** Blank for no toast once it's done. */
  done: string;
}

/** Runs run `id`'s command `send` with its steps, then reads the runs
 * again, whether it worked or not: a failed build can leave the run
 * changed. Says whether it finished. A failure is a toast. */
function act(id: string, total: number, send: Send, words?: Words) {
  const ap = rowOf(id)?.run.kind.type === "ap";
  return run(() =>
    stepping(
      async (steps) => {
        useSeeds.setPath("steps.of", { run: id, ...words });
        try {
          await send(steps);
        } finally {
          await load();
        }
      },
      { total, ap },
    ),
  );
}

/** Says what the run's new seed lost to its mods, once it's built. */
const noteMods = (id: string) =>
  useSeeds.setPath("modNotes", rowOf(id)?.seed?.custom_files ?? []);

/** Generates run `id`'s seed from its draft and installs it on its target.
 * `seed` is typed in, or null for a random one. */
export async function generateRun(id: string, seed: string | null) {
  const done = await act(id, built(), (steps) =>
    call(commands.runGenerate(id, seed, steps)),
  );
  noteMods(id);
  return done;
}

/** Rerolls run `id`: the same draft, a new seed, its save and tracker
 * wiped once the seed is built. */
export async function rerollRun(id: string) {
  const done = await act(id, built(), (steps) =>
    call(commands.runReroll(id, steps)),
  );
  noteMods(id);
  return done;
}

/** Installs run `id`'s seed again in its draft's colors and audio. */
export const restyleRun = (id: string) =>
  act(id, 1, (steps) => call(commands.runRestyle(id, steps)), {
    working: "Applying",
    done: "Colors and music applied",
  });

/** Launches run `id` on its target. Its seed goes onto the target first
 * when the target holds another one. */
export const launchRun = (id: string) =>
  act(id, 1, (steps) => call(commands.runLaunch(id, steps)), {
    working: "Starting",
    done: "",
  });
