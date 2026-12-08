import { useId, useState } from "react";
import type { RunKind } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { PathInput } from "@/components/path-input";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { Textarea } from "@/components/ui/textarea";
import { RequestProvider } from "@/lib/request-provider";
import { useConfig, useDevTools } from "@/stores/config";
import { createRun, listed, nextName, useRuns } from "@/stores/runs";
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

/** Asks for a new playthrough's target, name and note, makes it, and opens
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

/** The targets by name, the picked one first. */
function useTargetNames() {
  const [targets] = useConfig.usePath("config.targets");
  const [picked] = useConfig.usePath("config.picked");
  const names = targets.map((t) => t.name);
  return picked && names.includes(picked)
    ? [picked, ...names.filter((n) => n !== picked)]
    : names;
}

/** The dialog's form. Standard or Archipelago is asked only once there is
 * a run to compare with: the first is Standard. */
function NewRunForm({ onMade }: { onMade: () => void }) {
  const id = useId();
  const names = useTargetNames();
  const [rows] = useRuns.usePath("rows");
  const devTools = useDevTools();
  const shown = listed(rows, devTools);
  const [target, setTarget] = useState(names[0] ?? "");
  const [name, setName] = useState("");
  const [note, setNote] = useState("");
  const [ap, setAp] = useState(false);
  const [file, setFile] = useState("");
  const kind: RunKind = ap ? { type: "ap", file } : { type: "standard" };
  return (
    <RequestForm
      submit="Create"
      disabled={!target || (ap && !file.trim())}
      onSubmit={async () => {
        const made = await createRun(target, name.trim(), note.trim(), kind);
        onMade();
        go({ tab: "Play", run: made.id });
      }}
    >
      <Field
        id={`${id}-target`}
        label="Target"
        hint={
          names.length === 0 ? "Add a target in Settings first." : undefined
        }
      >
        <NativeSelect
          id={`${id}-target`}
          value={target}
          onChange={(e) => setTarget(e.target.value)}
        >
          {names.map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </NativeSelect>
      </Field>
      <Field id={`${id}-name`} label="Name">
        <Input
          id={`${id}-name`}
          clearable={false}
          autoFocus
          placeholder={nextName(rows)}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </Field>
      <Field id={`${id}-note`} label="Note">
        <Textarea
          id={`${id}-note`}
          value={note}
          onChange={(e) => setNote(e.target.value)}
        />
      </Field>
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
