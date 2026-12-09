import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import {
  FileUp,
  FolderInput,
  FolderOpen,
  type LucideIcon,
  Pencil,
} from "lucide-react";
import { type Dispatch, type SetStateAction, useState } from "react";
import { commands, type Target } from "@/bindings";
import { Callout } from "@/components/callout";
import { Card } from "@/components/card";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { clean, START, type Where } from "@/onboarding/where";
import { BuildNote } from "@/settings/build-note";
import { ImportDialog } from "@/settings/import-target-dialog";
import { TargetFindings } from "@/settings/target-findings";
import {
  BLANK,
  FIELDS,
  importedDraft,
  problem,
  toDraft,
  toTarget,
} from "@/settings/targets-draft";
import { TargetField } from "@/settings/targets-pane";
import { saveConfig, useConfig } from "@/stores/config";

/** What a folder that isn't recognized is told. */
const UNKNOWN = "Couldn't tell what this folder holds.";

/** Props for {@link WhereStep}. */
interface WhereStepProps {
  where: Where;
  setWhere: Dispatch<SetStateAction<Where>>;
}

/** The second step: three ways to add a target, then the target's form with
 * Check. Call it inside a request. */
export function WhereStep({ where, setWhere }: WhereStepProps) {
  return where.draft === null ? (
    <Choices setWhere={setWhere} />
  ) : (
    <TargetForm where={where} draft={where.draft} setWhere={setWhere} />
  );
}

/** The saved targets as drafts, to number a new name past. */
const savedDrafts = () => useConfig.getState().config.targets.map(toDraft);

/** Props for {@link Choice}. */
interface ChoiceProps {
  icon: LucideIcon;
  heading: string;
  text: string;
  onClick: () => void;
}

/** One way to add a target. */
function Choice({ icon: Icon, heading, text, onClick }: ChoiceProps) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex cursor-pointer flex-col items-start gap-1.5 rounded-lg border border-line bg-surface p-4 text-left shadow-xs transition-colors duration-(--duration-fast) ease-out hover:border-ink-muted"
    >
      <Icon aria-hidden className="size-5 text-primary-ink" />
      <span className="font-semibold text-[15px] text-ink">{heading}</span>
      <span className="text-[13px] text-ink-muted">{text}</span>
    </button>
  );
}

/** The three ways to add a target. */
function Choices({ setWhere }: Pick<WhereStepProps, "setWhere">) {
  const { run } = useRequest();
  const [importing, setImporting] = useState(false);
  const fill = (target: Target, note = "") =>
    setWhere((w) => ({
      ...w,
      draft: importedDraft(savedDrafts(), target),
      note,
      added: null,
      findings: null,
    }));
  const folder = () =>
    run(async () => {
      const path = await pickFolder({ directory: true });
      if (!path) return;
      const found = await call(commands.detectTarget(path));
      fill(found.target, found.shape === null ? UNKNOWN : "");
    });
  return (
    <>
      <div className="grid gap-3 sm:grid-cols-3">
        <Choice
          icon={FolderOpen}
          heading="Choose Your Game Folder"
          text="Fills the target in from what the folder holds. For a game with a launcher, pick its version folder or your profile."
          onClick={folder}
        />
        <Choice
          icon={FileUp}
          heading="Open a Shared Target File"
          text="Paste a target someone shared, or open its file."
          onClick={() => setImporting(true)}
        />
        <Choice
          icon={Pencil}
          heading="Fill It In Yourself"
          text="Type in the app and the folder the game loads mods from."
          onClick={() => fill(toTarget(BLANK))}
        />
      </div>
      <RequestError />
      <ImportDialog
        open={importing}
        onClose={() => setImporting(false)}
        onImport={fill}
      />
    </>
  );
}

/** Props for {@link TargetForm}. */
interface TargetFormProps extends WhereStepProps {
  draft: NonNullable<Where["draft"]>;
}

/** The target's fields, saved and checked from one button, with what Check
 * found above them. */
function TargetForm({ where, draft, setWhere }: TargetFormProps) {
  const { busy, run } = useRequest();
  const [notes, setNotes] = useState<string[]>([]);
  const why = problem([draft]);
  const patch = (p: Partial<Where>) => setWhere((w) => ({ ...w, ...p }));

  /** Saves the target, in place of the one this form saved before. */
  const save = async () => {
    const target = toTarget(draft);
    const { targets } = useConfig.getState().config;
    if (targets.some((t) => t.name === target.name && t.name !== where.added)) {
      throw new Error(`A target named ${target.name} already exists`);
    }
    setNotes(
      await saveConfig((c) => ({
        targets: [...c.targets.filter((t) => t.name !== where.added), target],
        picked: target.name,
      })),
    );
    return target;
  };
  const check = () =>
    run(async () => {
      const target = await save();
      const findings = await call(commands.checkTarget(target));
      patch({
        added: target.name,
        findings,
        done: where.done || clean(findings),
      });
    });
  const skip = () =>
    run(async () => {
      const target = await save();
      patch({ added: target.name, done: true });
    });

  return (
    <Card title="Your Target">
      <div className="grid gap-4 px-4 pt-2 pb-4">
        {where.note && (
          <Callout tone="info" icon={FolderInput}>
            {where.note}
          </Callout>
        )}
        {notes.map((n) => (
          <Callout key={n} tone="info" icon={FolderInput}>
            {n}
          </Callout>
        ))}
        {where.added && <BuildNote name={where.added} />}
        {where.findings && <TargetFindings findings={where.findings} />}
        {FIELDS.map((field) => (
          <TargetField
            key={field.key}
            id={`where-${field.key}`}
            field={field}
            value={draft[field.key]}
            onChange={(value) =>
              patch({
                draft: { ...draft, [field.key]: value },
                findings: null,
              })
            }
          />
        ))}
        <RequestError />
        <div className="flex items-center justify-between gap-2">
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() =>
              patch({ ...START, added: where.added, done: where.done })
            }
          >
            Choose Another Way
          </Button>
          <div className="flex gap-2">
            <WhyButton
              variant="secondary"
              disabled={busy}
              why={why}
              onClick={skip}
            >
              Skip Check
            </WhyButton>
            <WhyButton disabled={busy} why={why} onClick={check}>
              {where.added ? "Check Again" : "Add and Check"}
            </WhyButton>
          </div>
        </div>
      </div>
    </Card>
  );
}
