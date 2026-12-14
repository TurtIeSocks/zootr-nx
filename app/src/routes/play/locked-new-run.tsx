import { NewRunDialog } from "@/features/runs";
import { useShell } from "@/stores/shell";

/** The dialog that makes a playthrough from the locked settings.
 * Subscribes to whether it's open. */
export function LockedNewRun({ from }: { from: string }) {
  const open = useShell((s) => s.play?.play?.locked?.creating ?? false);

  return (
    <NewRunDialog
      open={open}
      onClose={() => useShell.setPath("play.play.locked.creating", false)}
      from={from}
    />
  );
}
