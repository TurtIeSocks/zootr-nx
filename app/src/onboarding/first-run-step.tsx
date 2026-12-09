import { Loader2 } from "lucide-react";
import type { FormEvent } from "react";
import { Card } from "@/components/card";
import { RequestError } from "@/components/request-error";
import { WhyButton } from "@/components/why-button";
import { useRequest } from "@/lib/request";
import { type RunDraft, useTargetNames } from "@/playthroughs/run-draft";
import { RunFields } from "@/playthroughs/run-fields";
import { createRun } from "@/stores/runs";
import { leaveSetup, useSetup } from "@/stores/setup";
import { openSettings } from "@/stores/shell";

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
  const { busy, run } = useRequest();
  const names = useTargetNames();
  const target = names.includes(draft.target) ? draft.target : (names[0] ?? "");
  const send = (e: FormEvent) => {
    e.preventDefault();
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
        <RunFields draft={{ ...draft, target }} onChange={onChange} />
        <RequestError />
        <div className="flex justify-end">
          <WhyButton
            type="submit"
            disabled={busy}
            why={!target && "Add a target first"}
          >
            {busy && <Loader2 className="animate-spin" />}
            Create
          </WhyButton>
        </div>
      </form>
    </Card>
  );
}
