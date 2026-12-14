import { Loader2 } from "lucide-react";
import type { FormEvent } from "react";
import { Card } from "@/components/card";
import { RequestError } from "@/components/request-error";
import { WhyButton } from "@/components/why-button";
import { type RunDraft, RunFields, useTargetNames } from "@/features/runs";
import { useRequest } from "@/lib/request";
import { createRun } from "@/stores/runs";
import { leaveSetup, useSetup } from "@/stores/setup";
import { openSettings } from "@/stores/shell";
import { pickedTarget, resolveTarget } from "./first-run-target";

/** Props for {@link FirstRunStep}. */
interface FirstRunStepProps {
  /** Its name and description, kept while the player goes back. */
  draft: RunDraft;
  onChange: (patch: Partial<RunDraft>) => void;
}

/** The third step: the first playthrough's target, name and description, in the
 * New Playthrough dialog's fields. It is Standard, with no choice. Create
 * makes it and opens its Randomizer pages. Call it inside a request. */
export function FirstRunStep({ draft, onChange }: FirstRunStepProps) {
  const { run } = useRequest();

  const send = (e: FormEvent) => {
    e.preventDefault();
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
        <FirstRunFields draft={draft} onChange={onChange} />
        <RequestError />
        <div className="flex justify-end">
          <CreateButton draft={draft} />
        </div>
      </form>
    </Card>
  );
}

/** The run's fields, its target the draft's if it is still a target, else
 * the first. Subscribes to the target names. */
function FirstRunFields({ draft, onChange }: FirstRunStepProps) {
  const names = useTargetNames();

  const target = resolveTarget(names, draft.target);

  return <RunFields draft={{ ...draft, target }} onChange={onChange} />;
}

/** The Create button, waiting on the request and on a target to make the
 * run for. Subscribes to the target names and the request. */
function CreateButton({ draft }: { draft: RunDraft }) {
  const { busy } = useRequest();
  const names = useTargetNames();

  const target = resolveTarget(names, draft.target);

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
