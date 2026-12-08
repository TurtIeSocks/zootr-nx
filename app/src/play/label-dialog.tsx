import { type ReactNode, useState } from "react";
import type { Label } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { RequestProvider } from "@/lib/request-provider";
import { useKept } from "@/play/use-kept";
import { label } from "@/stores/seeds";
import { closeLabel, useShell } from "@/stores/shell";

/** Names a history seed and notes what it's for. */
export function LabelDialog() {
  const [labeling] = useShell.usePath("labeling");
  // The form keeps its seed while the dialog fades out.
  const entry = useKept(labeling);
  return (
    <NameDialog
      open={labeling !== undefined}
      onClose={closeLabel}
      heading="Label Seed"
      description={
        <>
          Seed <span className="font-mono text-ink">{entry?.seed}</span>
        </>
      }
      formKey={entry?.id}
      label={entry?.label}
      onSave={(l) => (entry ? label(entry.id, l) : Promise.resolve())}
    />
  );
}

/** Props for {@link NameDialog}. */
export interface NameDialogProps {
  open: boolean;
  onClose: () => void;
  heading: string;
  description: ReactNode;
  /** What the form starts from. A new key starts a fresh form. */
  formKey: string | number | undefined;
  label: Label | undefined;
  /** Saves the trimmed name and note, throwing why it couldn't. */
  onSave: (label: Label) => Promise<void>;
}

/** A dialog that asks for a name and a note, and closes once they save. */
export function NameDialog({
  open,
  onClose,
  heading,
  description,
  formKey,
  label,
  onSave,
}: NameDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title={heading}
      description={description}
    >
      <RequestProvider key={formKey} inline>
        <NameForm label={label} onSave={onSave} onSaved={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** Props for {@link NameForm}. */
interface NameFormProps {
  label: Label | undefined;
  onSave: (label: Label) => Promise<void>;
  onSaved: () => void;
}

/** The name dialog's form, saving through the request around it. */
function NameForm({ label, onSave, onSaved }: NameFormProps) {
  const [name, setName] = useState(label?.name ?? "");
  const [note, setNote] = useState(label?.note ?? "");
  return (
    <RequestForm
      onSubmit={async () => {
        await onSave({ name: name.trim(), note: note.trim() });
        onSaved();
      }}
    >
      <Input
        clearable={false}
        autoFocus
        aria-label="Name"
        placeholder="Name"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <Textarea
        aria-label="Note"
        placeholder="Note"
        value={note}
        onChange={(e) => setNote(e.target.value)}
      />
    </RequestForm>
  );
}
