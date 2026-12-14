import { Loader2 } from "lucide-react";
import type { FormEvent } from "react";
import { Card } from "@/components/card";
import { RequestError } from "@/components/request-error";
import { WhyButton } from "@/components/why-button";
import { RunFields, useTargetNames } from "@/features/runs";
import { useRequest } from "@/lib/request";
import { createRun } from "@/stores/runs";
import { leaveSetup, useSetup } from "@/stores/setup";
import { openSettings } from "@/stores/shell";
import { pickedTarget, resolveTarget } from "./first-run-target";

/** The third step: the first playthrough's target, name and description, in the
 * New Playthrough dialog's fields. It is Standard, with no choice. Create
 * makes it and opens its Randomizer pages. Call it inside a request. */
export function FirstRunStep() {
  const { run } = useRequest();

  const send = (e: FormEvent) => {
    e.preventDefault();
    const draft = useSetup.getState().run;
    const target = pickedTarget(draft.target);
    if (!target) return;
    run(async () => {
      const made = await createRun(
        target,
        draft.name.trim(),
        draft.note.trim(),
        { type: "standard" },
      );
      useSetup.setState({ firstRun: made.id });
      leaveSetup();
      openSettings(undefined, made.id);
    });
  };

  return (
    <Card
      title="Make Your First Playthrough"
      description="A seed with its own save."
    >
      <form className="grid gap-4 px-4 pt-2 pb-4" onSubmit={send}>
        <FirstRunFields />
        <RequestError />
        <div className="flex justify-end">
          <CreateButton />
        </div>
      </form>
    </Card>
  );
}

/** The run's fields, its target the draft's if it is still a target, else
 * the first. Subscribes to the draft and the target names. */
function FirstRunFields() {
  const draft = useSetup((s) => s.run);

  const names = useTargetNames();

  const target = resolveTarget(names, draft.target);

  return (
    <RunFields
      draft={{ ...draft, target }}
      onChange={(patch) =>
        useSetup.setState((s) => ({ run: { ...s.run, ...patch } }))
      }
    />
  );
}

/** The Create button, waiting on the request and on a target to make the
 * run for. Subscribes to the draft's target, the target names and the request. */
function CreateButton() {
  const chosen = useSetup((s) => s.run.target);

  const { busy } = useRequest();
  const names = useTargetNames();

  const target = resolveTarget(names, chosen);

  return (
    <WhyButton
      type="submit"
      disabled={busy}
      why={!target && "Add a target first"}
    >
      {busy && <Loader2 className="animate-spin" />}
      Create
    </WhyButton>
  );
}
