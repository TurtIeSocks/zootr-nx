import { type ReactNode, useLayoutEffect } from "react";
import type { Label } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { NameBox } from "@/features/generate/name-box";
import { NoteBox } from "@/features/generate/note-box";
import { RequestProvider } from "@/lib/request-provider";
import { useShell } from "@/stores/shell";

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

/** The name dialog's form, saving through the request around it. Its
 * drafts start from `label` as it opens and clear as it closes. */
function NameForm({ label, onSave, onSaved }: NameFormProps) {
  // biome-ignore lint/correctness/useExhaustiveDependencies: seeds once, as the form opens: a `label` that changes while it's open must not wipe what's typed
  useLayoutEffect(() => {
    useShell.setPath("play.generate.name", {
      name: label?.name ?? "",
      note: label?.note ?? "",
    });
    return () => useShell.setPath("play.generate.name", undefined);
  }, []);

  return (
    <RequestForm
      onSubmit={async () => {
        const { name = "", note = "" } =
          useShell.getState().play?.generate?.name ?? {};
        await onSave({ name: name.trim(), note: note.trim() });
        onSaved();
      }}
    >
      <NameBox />
      <NoteBox />
    </RequestForm>
  );
}
