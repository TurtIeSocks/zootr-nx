import type { Channel } from "@tauri-apps/api/core";
import { commands, type StepEvent } from "@/bindings";
import { call } from "@/lib/api";
import { isShareCode } from "@/lib/format";
import { refreshDraft } from "@/stores/draft";
import { load, useRuns } from "@/stores/runs";
import { installed, run, stepping, useSeeds } from "@/stores/seeds";

/** What a run's command sends its steps down. */
type Send = (steps: Channel<StepEvent>) => Promise<unknown>;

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

/** Reads run `id`'s draft again when `seed` is a share string: the build
 * put the string's settings in it. */
async function followShare(id: string, seed: string | null) {
  if (seed && isShareCode(seed)) await refreshDraft(id);
}

/** Generates run `id`'s seed from its draft and installs it on its target.
 * `seed` is a number or a share string typed in (its seed, settings and
 * plando become the run's), or null for a random one. */
export async function generateRun(id: string, seed: string | null) {
  const done = await act(id, installed(), (steps) =>
    call(commands.runGenerate(id, seed, steps)),
  );
  noteMods(id);
  await followShare(id, seed);
  return done;
}

/** Changes run `id`'s seed, started or not: a random one from the same
 * draft, or `seed`, a number or a share string. The save and tracker are
 * wiped once the seed is built. */
export async function rerollRun(id: string, seed: string | null = null) {
  const done = await act(id, installed(), (steps) =>
    call(commands.runReroll(id, seed, steps)),
  );
  noteMods(id);
  await followShare(id, seed);
  return done;
}

/** Installs run `id`'s seed again in its draft's colors and audio: the
 * same steps as building it. */
export const restyleRun = (id: string) =>
  act(id, installed(), (steps) => call(commands.runRestyle(id, steps)), {
    working: "Applying",
    done: "Colors and music applied",
  });

/** Builds run `id`'s seed again with this app, from its stored report with
 * every item where it was, whatever its target holds: the same steps as
 * building it. */
export const reinstallRun = (id: string) =>
  act(id, installed(), (steps) => call(commands.runReinstall(id, steps)), {
    working: "Reinstalling",
    done: "Reinstalled with this app",
  });

/** Launches run `id` on its target. Its seed goes onto the target first,
 * in every build step, when the target holds another one. */
export const launchRun = (id: string) =>
  act(id, installed(), (steps) => call(commands.runLaunch(id, steps)), {
    working: "Starting",
    done: "",
  });
