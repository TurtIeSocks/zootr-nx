import { useEffect, useRef } from "react";
import { toast } from "@/lib/toast";
import { type Steps, stepName, useSeeds } from "@/stores/seeds";
import { go } from "@/stores/shell";

/** The one toast a run uses, so its result takes its place. */
const ID = "generate";

/** Where a run started, for a click on its toast: its playthrough's Play
 * page, if it ran for one. */
function open(steps: Steps, rebuilt: string | null) {
  if (rebuilt) go({ section: "targets" });
  else go({ tab: "Play", run: steps.of?.run });
}

/** The progress line: "Placing items (3/7)", or just the step. */
function stepLine(steps: Steps) {
  const last = steps.rows.at(-1);
  if (!last) return undefined;
  const of = steps.total ? ` (${steps.rows.length}/${steps.total})` : "";
  return `${stepName(last.step)}${of}`;
}

/** Toasts a run's progress and its result while the page that shows its
 * steps (`GenerateSteps`) isn't on screen. On that page the step list says
 * it all. A failure is toasted by the action that ran it. Mount it once,
 * in the main window. */
export function GenerationToasts() {
  const [steps] = useSeeds.usePath("steps");
  const [generating] = useSeeds.usePath("generating");
  const [rebuilt] = useSeeds.usePath("rebuilt");
  const [listed] = useSeeds.usePath("listed");
  const onPage = !!steps && listed[steps.ap ? "ap" : "standard"] > 0;
  const was = useRef(false);

  useEffect(() => {
    if (!steps) return;
    const noun = rebuilt ? "Rebuilding" : (steps.of?.working ?? "Generating");
    if (generating && !onPage) {
      const done = steps.rows.filter((r) => r.secs !== null).length;
      toast.progress({
        id: ID,
        text: noun,
        step: stepLine(steps),
        fraction: steps.total ? done / steps.total : undefined,
        onOpen: () => open(steps, rebuilt),
      });
    } else if (was.current && !generating && !onPage) {
      if (steps.end?.kind === "done") {
        const text = rebuilt
          ? `${rebuilt} rebuilt`
          : (steps.of?.done ?? (steps.ap ? "Slot installed" : "Seed ready"));
        if (text) {
          toast.success(text, { id: ID, onOpen: () => open(steps, rebuilt) });
        } else toast.dismiss(ID);
      } else if (steps.stopped) {
        toast.info(steps.stopped, { id: ID });
      } else toast.dismiss(ID);
    } else toast.dismiss(ID);
    was.current = generating;
  }, [steps, generating, rebuilt, onPage]);
  return null;
}
