import { Upload } from "lucide-react";
import { useEffect } from "react";
import type { Target } from "@/bindings";
import { Button } from "@/components/ui/button";
import { ImportDialog } from "@/features/targets/import-dialog";
import { useShell } from "@/stores/shell";

/** Props for {@link ImportTargetDialog}. */
interface ImportTargetDialogProps {
  /** Takes the target read from the pasted text. */
  onImport: (target: Target) => void;
}

/** An Import button that opens a dialog to paste a shared target in. */
export function ImportTargetDialog({ onImport }: ImportTargetDialogProps) {
  // The dialog closes when the pane goes.
  useEffect(
    () => () => useShell.setPath("pages.targets.importing", undefined),
    [],
  );

  return (
    <>
      <Button
        variant="secondary"
        onClick={() => useShell.setPath("pages.targets.importing", true)}
      >
        <Upload /> Import
      </Button>
      <Importing onImport={onImport} />
    </>
  );
}

/** The dialog itself. Subscribes to whether it shows. */
function Importing({ onImport }: ImportTargetDialogProps) {
  const open = useShell((s) => s.pages?.targets?.importing ?? false);

  return (
    <ImportDialog
      open={open}
      onClose={() => useShell.setPath("pages.targets.importing", undefined)}
      onImport={onImport}
    />
  );
}
