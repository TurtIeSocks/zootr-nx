import { useId, useState } from "react";
import type { RunKind } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Field } from "@/components/field";
import { PathInput } from "@/components/path-input";
import { Segmented } from "@/components/ui/segmented";
import { RequestProvider } from "@/lib/request-provider";
import { type RunDraft, useTargetNames } from "@/playthroughs/run-draft";
import { RunFields } from "@/playthroughs/run-fields";
import { useDevTools } from "@/stores/config";
import { createRun, listed, useRuns } from "@/stores/runs";
import { go } from "@/stores/shell";

const KINDS = [
  { id: "standard", label: "Standard" },
  { id: "ap", label: "Archipelago" },
] as const;

/** Props for {@link NewRunDialog}. */
interface NewRunDialogProps {
  open: boolean;
  onClose: () => void;
}

/** Asks for a new playthrough's target, name and description, makes it, and opens
 * its Play page. */
export function NewRunDialog({ open, onClose }: NewRunDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="New Playthrough"
      description="A seed with its own save."
    >
      <RequestProvider inline>
        <NewRunForm onMade={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** The dialog's form. Standard or Archipelago is asked only once there is
 * a run to compare with: the first is Standard. */
function NewRunForm({ onMade }: { onMade: () => void }) {
  const id = useId();
  const names = useTargetNames();
  const [rows] = useRuns.usePath("rows");
  const devTools = useDevTools();
  const shown = listed(rows, devTools);
  const [draft, setDraft] = useState<RunDraft>({
    target: names[0] ?? "",
    name: "",
    note: "",
  });
  const [ap, setAp] = useState(false);
  const [file, setFile] = useState("");
  const kind: RunKind = ap ? { type: "ap", file } : { type: "standard" };
  return (
    <RequestForm
      submit="Create"
      disabled={!draft.target || (ap && !file.trim())}
      onSubmit={async () => {
        const made = await createRun(
          draft.target,
          draft.name.trim(),
          draft.note.trim(),
          kind,
        );
        onMade();
        go({ tab: "Play", run: made.id });
      }}
    >
      <RunFields
        draft={draft}
        onChange={(patch) => setDraft((d) => ({ ...d, ...patch }))}
      />
      {shown.length > 0 && (
        <Segmented
          aria-label="Kind"
          options={KINDS}
          value={ap ? "ap" : "standard"}
          onValueChange={(k) => setAp(k === "ap")}
        />
      )}
      {ap && (
        <Field
          id={`${id}-file`}
          label="Slot File"
          hint="Its settings come from the slot's .apznx."
        >
          <PathInput
            id={`${id}-file`}
            pick="file"
            extensions={["apznx"]}
            value={file}
            onChange={setFile}
          />
        </Field>
      )}
    </RequestForm>
  );
}
