import { Dices, Loader2, Paintbrush } from "lucide-react";
import { DriftReview } from "@/components/drift-review";
import { FloatingBar } from "@/components/floating-bar";
import { Help } from "@/components/help";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { runOf, useScope } from "@/lib/scope";
import { generateRun, restyleRun } from "@/stores/run-play";
import { useRuns } from "@/stores/runs";
import { driftWords, paneWords, useScopeDrift } from "@/stores/scope-drift";
import { useSeeds } from "@/stores/seeds";
import { fix, useShell } from "@/stores/shell";

/** Floats at the foot of a run's settings pages while its draft differs
 * from its seed's, with what differs and a way to use it: a new seed
 * before the run starts, its colors and music applied after. Outside a
 * run there is no seed to differ from, so no bar. A page's own unsaved
 * bar takes its place while it shows. */
export function DriftBar() {
  const id = runOf(useScope());
  const found = useRuns((s) => s.rows.some((r) => r.run.id === id));
  const { changes, panes } = useScopeDrift();
  const unsaved = useShell((s) => (s.unsaved ?? 0) > 0);
  const drifted = changes.length + panes.length > 0;
  return id !== null && found && drifted && !unsaved && <Bar id={id} />;
}

/** The bar itself: Review and the run's way to use the changes. */
function Bar({ id }: { id: string }) {
  const { changes, panes, from } = useScopeDrift();
  const [blocked] = useSeeds.usePath("blocked");
  const [busy] = useSeeds.usePath("busy");
  const started = useRuns(
    (s) => s.rows.find((r) => r.run.id === id)?.state === "started",
  );
  return (
    <FloatingBar
      message={
        <p>
          <b className="font-semibold">
            {started
              ? `${paneWords(panes)} changed`
              : driftWords(changes.length + panes.length, from)}
          </b>{" "}
          <Help topic="drift" />
        </p>
      }
    >
      <DriftReview side="top">
        <Button variant="ghost">Review</Button>
      </DriftReview>
      <WhyButton
        disabled={busy}
        why={blocked}
        onWhy={() => fix(blocked)}
        onClick={() => void (started ? restyleRun(id) : generateRun(id, null))}
      >
        {busy ? (
          <Loader2 className="animate-spin" />
        ) : started ? (
          <Paintbrush />
        ) : (
          <Dices />
        )}
        {started ? "Apply to This Run" : "Generate Again"}
      </WhyButton>
    </FloatingBar>
  );
}
