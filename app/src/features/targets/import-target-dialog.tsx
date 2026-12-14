import { Upload } from "lucide-react";
import { useState } from "react";
import type { Target } from "@/bindings";
import { Button } from "@/components/ui/button";
import { ImportDialog } from "@/features/targets/import-dialog";

/** An Import button that opens a dialog to paste a shared target in. */
export function ImportTargetDialog({
  onImport,
}: {
  /** Takes the target read from the pasted text. */
  onImport: (target: Target) => void;
}) {
  // biome-ignore lint/plugin/subscriptionLands: the button opens it and the dialog shows it; they are siblings, so the state lives in the fragment above them.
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
