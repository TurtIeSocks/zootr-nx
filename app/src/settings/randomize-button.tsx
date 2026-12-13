import { Shuffle, Undo2 } from "lucide-react";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { rollPatch, undoPatch } from "@/lib/randomize";
import { useRequest } from "@/lib/request";
import { runOf, useScope } from "@/lib/scope";
import { patched } from "@/lib/settings";
import { useConfig, useDevTools } from "@/stores/config";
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
  const { busy, run } = useRequest();
  const [generating] = useSeeds.usePath("generating");
  const scope = runOf(useScope());
  const ap = useRuns(
    (s) => s.rows.find((r) => r.run.id === scope)?.run.kind.type === "ap",
  );
  useLoadDraft(scope);
  const experimental = useDevTools();
  const back = useRollUndo((s) => s.back && s.snapshot?.run === scope);
  const off = busy || generating;
  const roll = () =>
    run(async () => {
      if (scope !== null) await loadDraft(scope);
      const before = draftNow().settings;
      const patch = rollPatch({
        schema: useConfig.getState().schema,
        settings: before,
        random: Math.random,
        target: ap ? "archipelago" : "seed",
        experimental,
      });
      await changeDraft(patch);
      keepRoll({
        run: scope,
        before: undoPatch(before, patch),
        after: patched(before, patch),
      });
    });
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
  return (
    <>
      <Tip tip={RANDOMIZE_TIP}>
        <Button variant="ghost" disabled={off} onClick={roll}>
          <Shuffle />
          Randomize settings
        </Button>
      </Tip>
      {back && (
        <Button variant="ghost" disabled={off} onClick={undo}>
          <Undo2 />
          Undo
        </Button>
      )}
    </>
  );
}
