import { useState } from "react";
import type { Row } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Input } from "@/components/ui/input";
import { type Edit, nameOf } from "@/lib/checks/rows";
import { RequestProvider } from "@/lib/request-provider";
import { mark, useChecks } from "@/stores/checks";
import { label } from "@/stores/live";
import { closeCheckText, useShell } from "@/stores/shell";

/** Props for {@link TextDialog}. */
interface TextDialogProps {
  edit: Edit;
  row: Row;
}

/** The check text dialog, while a check's note or name is edited and its
 * row is still there. */
export function EditingText() {
  const editing = useShell((s) => s.checkText);
  const row = useChecks((s) =>
    editing ? s.rows.find((r) => r.spot.hash === editing.hash) : undefined,
  );

  if (!editing || !row) return null;

  // Another check or field starts a fresh form.
  return (
    <TextDialog
      key={`${editing.edit} ${editing.hash}`}
      edit={editing.edit}
      row={row}
    />
  );
}

/** One line of text on a check. Saving it blank clears it. */
function TextDialog({ edit, row }: TextDialogProps) {
  return (
    <BasicDialog
      open
      onClose={closeCheckText}
      title={`${edit === "Name" ? "Rename" : "Note on"} ${nameOf(row)}`}
    >
      <RequestProvider inline>
        <TextForm edit={edit} row={row} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** Saves a name as the flag's label, as the Live tab does, or a note as
 * the row's mark. */
function saveText(edit: Edit, row: Row, text: string) {
  if (edit === "Note")
    return mark(row.spot.hash, text ? { kind: "Note", text } : null);
  return row.flag === null ? Promise.resolve() : label(row.flag, text);
}

/** The text dialog's form, saving through the request around it. */
function TextForm({ edit, row }: TextDialogProps) {
  const [text, setText] = useState(
    edit === "Name"
      ? (row.label ?? "")
      : row.mark?.kind === "Note"
        ? row.mark.text
        : "",
  );

  return (
    <RequestForm
      onSubmit={async () => {
        await saveText(edit, row, text.trim());
        closeCheckText();
      }}
    >
      <Input
        clearable={false}
        autoFocus
        aria-label={edit}
        placeholder={edit}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
    </RequestForm>
  );
}
