import { Shuffle, Undo2 } from "lucide-react";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { rollPatch, undoPatch } from "@/lib/randomize";
import { useBusy, useRun } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import { patched } from "@/lib/settings";
import { useConfig } from "@/stores/config";
import { changeDraft, draftNow, loadDraft, useLoadDraft } from "@/stores/draft";
import { dropRoll, keepRoll, undoable, useRollUndo } from "@/stores/roll-undo";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";

/** What Randomize rolls and what it leaves. */
const RANDOMIZE_TIP =
  "Rolls the shuffles and logic to random values. Leaves time savers, starting items, tricks, the plando, colors and audio alone.";

/** Randomize beside Reset, and an Undo while the draft is still the
 * roll's. Held off while a request runs or a seed is generating. Call it
 * inside a request. */
export function RandomizeButton() {
  const scope = runOf(useScope());

  useLoadDraft(scope);

  return (
    <>
      <Roll />
      <Undo />
    </>
  );
}

/** Rolls the settings. Subscribes to the request and to whether a seed is
 * generating. */
function Roll() {
  const generating = useSeeds((s) => s.generating);

  const busy = useBusy();
  const run = useRun();

  const scope = runOf(useScope());
  const roll = () =>
    run(async () => {
      if (scope !== null) await loadDraft(scope);
      const before = draftNow().settings;
      const ap =
        useRuns.getState().rows.find((r) => r.run.id === scope)?.run.kind
          .type === "ap";
      const patch = rollPatch({
        schema: useConfig.getState().schema,
        settings: before,
        random: Math.random,
        target: ap ? "archipelago" : "seed",
        experimental: useConfig.getState().config.dev_tools,
      });
      await changeDraft(patch);
      keepRoll({
        run: scope,
        before: undoPatch(before, patch),
        after: patched(before, patch),
      });
    });

  return (
    <Tip tip={RANDOMIZE_TIP}>
      <Button variant="ghost" disabled={busy || generating} onClick={roll}>
        <Shuffle />
        Randomize settings
      </Button>
    </Tip>
  );
}

/** Puts the settings back to before the roll, while there is one. Subscribes
 * to whether there is a roll to undo, to the request and to whether a seed
 * is generating. */
function Undo() {
  const generating = useSeeds((s) => s.generating);

  const busy = useBusy();
  const run = useRun();

  const scope = runOf(useScope());

  const back = useRollUndo((s) => s.back && s.snapshot?.run === scope);

  const undo = () =>
    run(async () => {
      const last = undoable(
        useRollUndo.getState().snapshot,
        scope,
        draftNow().settings,
      );
      if (!last) return;
      dropRoll();
      await changeDraft(last.before);
    });

  if (!back) return null;

  return (
    <Button variant="ghost" disabled={busy || generating} onClick={undo}>
      <Undo2 />
      Undo
    </Button>
  );
}
