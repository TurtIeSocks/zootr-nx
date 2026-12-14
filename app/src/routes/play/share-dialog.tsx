import { useState } from "react";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Input } from "@/components/ui/input";
import { isShareCode } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import type { SeedDialogProps } from "@/routes/play/dialog-props";
import { generateRun } from "@/stores/run-play";

/** Generates run `id`'s seed from a share code: its seed, its settings and
 * its plando, which the run takes once it's built. */
export function ShareDialog({ id, open, onClose }: SeedDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Paste a share code"
      description="Its seed and settings replace this playthrough's"
    >
      <RequestProvider inline>
        <ShareForm id={id} onDone={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

function ShareForm({ id, onDone }: { id: string; onDone: () => void }) {
  const [code, setCode] = useState("");

  return (
    <RequestForm
      submit="Generate"
      disabled={!isShareCode(code)}
      onSubmit={async () => {
        onDone();
        await generateRun(id, code.trim());
      }}
    >
      <Input
        autoFocus
        className="font-mono"
        placeholder="ZR2-…"
        aria-label="Share code"
        value={code}
        onChange={(e) => setCode(e.target.value)}
      />
    </RequestForm>
  );
}
