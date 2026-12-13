import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { FileUp, TriangleAlert, Upload } from "lucide-react";
import { useState } from "react";
import { commands, type Target } from "@/bindings";
import { Callout } from "@/components/callout";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { beyondForm } from "@/features/targets/targets-draft";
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
 * content, so each opening starts empty. A target that sets more than the
 * card's own fields is listed first, and only added once the player says
 * they've read it. */
function ImportForm({ onImport }: Pick<ImportDialogProps, "onImport">) {
  const [text, setText] = useState("");
  /** A target read from `text` that waits for the player's confirm. */
  const [held, setHeld] = useState<Target>();
  const [sure, setSure] = useState(false);
  const { busy, run } = useRequest();
  const extra = held ? beyondForm(held) : [];
  const openFile = () =>
    run(async () => {
      const file = await pickFile({
        filters: [{ name: "Target", extensions: ["json"] }],
      });
      if (file) edit(await call(commands.readTargetFile(file)));
    });
  const edit = (next: string) => {
    setText(next);
    setHeld(undefined);
    setSure(false);
  };
  const send = async () => {
    if (held) return onImport(held);
    const target = await call(commands.importTarget(text));
    if (beyondForm(target).length === 0) return onImport(target);
    setHeld(target);
  };

  return (
    <RequestForm
      onSubmit={send}
      submit={held ? "Add This Target" : "Import"}
      disabled={!text.trim() || (held !== undefined && !sure)}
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
        onChange={(e) => edit(e.target.value)}
      />
      {held && (
        <div className="flex flex-col gap-3">
          <Callout tone="gold" icon={TriangleAlert}>
            This target also sets the fields below. They can run commands and
            set the app's environment, so only add it if you trust where it came
            from.
          </Callout>
          <dl className="grid max-h-48 gap-2 overflow-auto text-[13px]">
            {extra.map((e) => (
              <div key={e.label}>
                <dt className="font-medium text-ink">{e.label}</dt>
                <dd className="type-mono whitespace-pre-wrap break-all text-ink-muted">
                  {e.value}
                </dd>
              </div>
            ))}
          </dl>
          <Label className="flex items-center gap-2 font-normal">
            <Checkbox
              checked={sure}
              onCheckedChange={(c) => setSure(c === true)}
            />
            I've read these and trust this target
          </Label>
        </div>
      )}
    </RequestForm>
  );
}
