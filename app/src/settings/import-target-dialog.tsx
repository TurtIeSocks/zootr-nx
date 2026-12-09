import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { FileUp, Upload } from "lucide-react";
import { useState } from "react";
import { commands, type Target } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link ImportDialog}. */
interface ImportDialogProps {
  open: boolean;
  onClose: () => void;
  /** Takes the target read from the pasted text. */
  onImport: (target: Target) => void;
}

/** An Import button that opens a dialog to paste a shared target in. */
export function ImportTargetDialog({
  onImport,
}: Pick<ImportDialogProps, "onImport">) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="secondary" onClick={() => setOpen(true)}>
        <Upload /> Import
      </Button>
      <ImportDialog
        open={open}
        onClose={() => setOpen(false)}
        onImport={onImport}
      />
    </>
  );
}

/** The dialog to paste a shared target in, or open its file. */
export function ImportDialog({ open, onClose, onImport }: ImportDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Import a Target"
      description="Paste a target someone shared, or open its file. It is added as a new target for you to check, then save."
    >
      <RequestProvider inline>
        <ImportForm
          onImport={(t) => {
            onImport(t);
            onClose();
          }}
        />
      </RequestProvider>
    </BasicDialog>
  );
}

/** The pasted or opened text and its request. It mounts with the dialog's
 * content, so each opening starts empty. */
function ImportForm({ onImport }: Pick<ImportDialogProps, "onImport">) {
  const [text, setText] = useState("");
  const { busy, run } = useRequest();
  const openFile = () =>
    run(async () => {
      const file = await pickFile({
        filters: [{ name: "Target", extensions: ["json"] }],
      });
      if (file) setText(await call(commands.readTargetFile(file)));
    });

  return (
    <RequestForm
      onSubmit={async () => onImport(await call(commands.importTarget(text)))}
      submit="Import"
      disabled={!text.trim()}
      start={
        <Button
          type="button"
          variant="ghost"
          className="sm:mr-auto"
          disabled={busy}
          onClick={openFile}
        >
          <FileUp /> Open a File
        </Button>
      }
    >
      <Textarea
        autoFocus
        aria-label="Target"
        className="type-mono"
        placeholder='{ "name": "...", "app": "...", "mod_dir": "..." }'
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
    </RequestForm>
  );
}
