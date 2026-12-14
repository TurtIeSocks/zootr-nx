import { FolderInput } from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { Callout } from "@/components/callout";
import { Card } from "@/components/card";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { clean, patchWhere } from "@/features/onboarding/where";
import {
  BuildNote,
  FIELDS,
  problem,
  TargetField,
  TargetFindings,
  toTarget,
} from "@/features/targets";
import { call } from "@/lib/api";
import { useBusy, useRun } from "@/lib/request";
import { saveConfig, useConfig } from "@/stores/config";
import { START, useSetup } from "@/stores/setup";

/** The target's fields, saved and checked from one button, with what Check
 * found above them. */
export function WhereForm() {
  const [notes, setNotes] = useState<string[]>([]);

  /** Saves the target, in place of the one this form saved before. */
  const save = async () => {
    const { draft, added } = useSetup.getState().where;
    if (!draft) throw new Error("There is no target to save");
    const target = toTarget(draft);
    const { targets } = useConfig.getState().config;
    if (targets.some((t) => t.name === target.name && t.name !== added)) {
      throw new Error(`A target named ${target.name} already exists`);
    }
    setNotes(
      await saveConfig((c) => ({
        targets: [...c.targets.filter((t) => t.name !== added), target],
        picked: target.name,
      })),
    );
    return target;
  };
  const check = async () => {
    const target = await save();
    const findings = await call(commands.checkTarget(target));
    patchWhere({
      added: target.name,
      findings,
      done: useSetup.getState().where.done || clean(findings),
    });
  };
  const skip = async () => {
    const target = await save();
    patchWhere({ added: target.name, done: true });
  };

  return (
    <Card title="Your Target">
      <div className="grid gap-4 px-4 pt-2 pb-4">
        <WhereNote />
        {notes.map((n) => (
          <Callout key={n} tone="info" icon={FolderInput}>
            {n}
          </Callout>
        ))}
        <WhereBuild />
        <WhereFindings />
        {FIELDS.map((field) => (
          <WhereField key={field.key} field={field} />
        ))}
        <RequestError />
        <div className="flex items-center justify-between gap-2">
          <ChooseAnotherWay />
          <div className="flex gap-2">
            <SkipCheck onSkip={skip} />
            <CheckButton onCheck={check} />
          </div>
        </div>
      </div>
    </Card>
  );
}

/** What the folder pick couldn't tell. Subscribes to the note. */
function WhereNote() {
  const note = useSetup((s) => s.where.note);

  if (!note) return null;

  return (
    <Callout tone="info" icon={FolderInput}>
      {note}
    </Callout>
  );
}

/** How the saved target builds. Subscribes to its saved name. */
function WhereBuild() {
  const added = useSetup((s) => s.where.added);

  return added && <BuildNote name={added} />;
}

/** What Check found. Subscribes to the findings. */
function WhereFindings() {
  const findings = useSetup((s) => s.where.findings);

  return findings && <TargetFindings findings={findings} />;
}

/** One of the target's fields. Subscribes to its value. */
function WhereField({ field }: { field: (typeof FIELDS)[number] }) {
  const value = useSetup((s) => s.where.draft?.[field.key] ?? "");

  return (
    <TargetField
      id={`where-${field.key}`}
      field={field}
      value={value}
      onChange={(next) => {
        const draft = useSetup.getState().where.draft;
        if (draft)
          patchWhere({
            draft: { ...draft, [field.key]: next },
            findings: null,
          });
      }}
    />
  );
}

/** Back to the three ways to add a target. Waits while the step's request
 * runs, which it takes from the step. */
function ChooseAnotherWay() {
  const busy = useBusy();

  return (
    <Button
      variant="ghost"
      disabled={busy}
      onClick={() => {
        const { added, done } = useSetup.getState().where;
        patchWhere({ ...START, added, done });
      }}
    >
      Choose Another Way
    </Button>
  );
}

/** Saves the target without checking it. Runs in the step's request.
 * Subscribes to the draft, for why it can't be saved yet. */
function SkipCheck({ onSkip }: { onSkip: () => Promise<void> }) {
  const draft = useSetup((s) => s.where.draft);

  const busy = useBusy();
  const run = useRun();

  return (
    <WhyButton
      variant="secondary"
      disabled={busy}
      why={draft && problem([draft])}
      onClick={() => run(onSkip)}
    >
      Skip Check
    </WhyButton>
  );
}

/** Saves the target and checks it. Runs in the step's request. Subscribes
 * to the draft, for why it can't be saved yet, and whether it was saved. */
function CheckButton({ onCheck }: { onCheck: () => Promise<void> }) {
  const draft = useSetup((s) => s.where.draft);
  const added = useSetup((s) => s.where.added);

  const busy = useBusy();
  const run = useRun();

  return (
    <WhyButton
      disabled={busy}
      why={draft && problem([draft])}
      onClick={() => run(onCheck)}
    >
      {added ? "Check Again" : "Add and Check"}
    </WhyButton>
  );
}
