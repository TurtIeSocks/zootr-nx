import type { RunRow } from "@/bindings";
import { playBlocked } from "@/lib/config";
import { type RequestController, useRun } from "@/lib/request";
import { scopeOf } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { draftNow, loadDraft } from "@/stores/draft";
import { launchRun } from "@/stores/run-play";
import { measure } from "@/stores/scope-drift";
import { type PlayAsk, stale, useSeeds } from "@/stores/seeds";

/** Which Play a run has: the button on its card or the item in its menu.
 * Each keeps its own asks, so the one clicked shows its dialogs alone. */
export type PlayOwner = "button" | "menu";

/** The key a run's Play of `owner` keeps its asks under. */
export const askKey = (row: RunRow, owner: PlayOwner) =>
  `${row.run.id}:${owner}`;

/** The asks with `at` set to `ask`, or without it when `ask` is undefined.
 * `at` is a plain key, never a path: it holds whatever a run's id does. */
function withAsk(
  asks: Record<string, PlayAsk>,
  at: string,
  ask: PlayAsk | undefined,
) {
  const { [at]: _, ...rest } = asks;
  return ask ? { ...rest, [at]: ask } : rest;
}

/** The Plays whose dialogs are on screen, by key. Kept here and not in
 * `useSeeds.asks`, where a key absent and a key holding `{}` mean the same:
 * a row mounting writes no store. */
const open = new Set<string>();

/** Opens the asks of the Play keyed `at`: its dialogs are on screen. Writes
 * nothing, as it asks nothing yet. */
export const openAsks = (at: string) => void open.add(at);

/** Closes the asks of the Play keyed `at`: its dialogs are gone. */
export function closeAsks(at: string) {
  open.delete(at);
  if (Object.hasOwn(useSeeds.getState().asks, at))
    useSeeds.setState((s) => ({ asks: withAsk(s.asks, at, undefined) }));
}

/** Sets what the Play keyed `at` asks, or `{}` for nothing, unless its
 * dialogs are gone: an answer that comes late asks nobody. */
export function setAsk(at: string, ask: PlayAsk) {
  if (!open.has(at)) return;
  useSeeds.setState((s) => ({ asks: withAsk(s.asks, at, ask) }));
}

/** Why run `row` can't launch now, or "". Subscribes to whether its target
 * runs. */
export const usePlayBlocked = (row: RunRow) =>
  useSeeds((s) =>
    playBlocked(
      row.run.target,
      s.status.targets.some((t) => t.name === row.run.target && t.running),
    ),
  );

/** Starts the launch of run `id` in `play`'s request, its failure a toast. */
export const startLaunch = (id: string, run: RequestController["run"]) =>
  run(() => launchRun(id));

/** Launches run `row`, unless its target's game build lacks the installed
 * hook patch: that asks first, under `at`. */
export function launchOrAsk(
  row: RunRow,
  run: RequestController["run"],
  at: string,
) {
  const { target } = row.run;
  const build = useSeeds
    .getState()
    .status.targets.find((t) => t.name === target)?.build;
  if (stale(build)) setAsk(at, { target });
  else void startLaunch(row.run.id, run);
}

/** How many settings and pane entries run `row`'s draft changed since its
 * seed, by its draft as kept now. */
function driftCount(row: RunRow): number {
  const config = draftNow(scopeOf(row.run.id));
  const drift = measure(useConfig.getState().schema, config, row);
  return drift.changes.length + drift.panes.length;
}

/** Starts the launch of run `row` for its Play button or menu item,
 * after the asks it owes: settings changed since the seed, a game build
 * without the installed hook patch. The dialogs of those asks are
 * `PlayDialogs` of the same `owner`. Gives the click, which reads nothing it
 * doesn't need when it happens. */
export function usePlay(row: RunRow, owner: PlayOwner): () => void {
  const run = useRun();

  const at = askKey(row, owner);

  return () => {
    if (row.state !== "ready") return launchOrAsk(row, run, at);
    // Measured on the click, not on each render: a Home with every row's
    // menu holding Continue read every run's draft as it opened.
    void loadDraft(row.run.id)
      .catch(() => {})
      .then(() => {
        const changes = driftCount(row);
        return changes > 0
          ? setAsk(at, { changes })
          : launchOrAsk(row, run, at);
      });
  };
}
