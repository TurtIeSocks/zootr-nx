import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { useKept } from "@/features/generate/use-kept";
import { count } from "@/lib/format";

/** Props for {@link PendingDialog}. */
interface PendingDialogProps {
  /** How many changes the seed lacks; the dialog is open while it's set. */
  changes: number | undefined;
  onClose: () => void;
  onPlay: () => void;
  onGenerate: () => void;
}

/** Asked before a ready run's first Play while its settings changed since
 * its seed: those changes won't be in it, and settings lock once it
 * starts. */
export function PendingDialog({
  changes,
  onClose,
  onPlay,
  onGenerate,
}: PendingDialogProps) {
  // It keeps its count while it fades out.
  const shown = useKept(changes) ?? 0;

  const then = (f: () => void) => () => {
    onClose();
    f();
  };

  return (
    <BasicDialog
      open={changes !== undefined}
      onClose={onClose}
      title="Play this seed?"
      description={`${count(shown, "change")} won't be in it, and settings lock once you start`}
    >
      <CancelFooter>
        <Button variant="secondary" onClick={then(onGenerate)}>
          Generate again first
        </Button>
        <Button onClick={then(onPlay)}>Play anyway</Button>
      </CancelFooter>
    </BasicDialog>
  );
}
