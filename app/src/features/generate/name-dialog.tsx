import { type ReactNode, useState } from "react";
import type { Label } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link NameDialog}. */
export interface NameDialogProps {
  open: boolean;
  onClose: () => void;
  heading: string;
  description: ReactNode;
  /** What the form starts from. A new key starts a fresh form. */
  formKey: string | number | undefined;
  label: Label | undefined;
  /** Saves the trimmed name and description, throwing why it couldn't. */
  onSave: (label: Label) => Promise<void>;
}

/** A dialog that asks for a name and a description, and closes once they save. */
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
  // biome-ignore lint/plugin: the field writes the name and the submit reads it.
  const [name, setName] = useState(label?.name ?? "");
  // biome-ignore lint/plugin: the field writes the note and the submit reads it.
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
        aria-label="Description"
        placeholder="Description"
        value={note}
        onChange={(e) => setNote(e.target.value)}
      />
    </RequestForm>
  );
}
