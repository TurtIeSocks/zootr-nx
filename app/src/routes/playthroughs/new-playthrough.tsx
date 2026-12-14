import { NewRunDialog } from "@/features/runs";
import { useShell } from "@/stores/shell";

/** The dialog that makes a playthrough. Subscribes to whether it's open. */
export function NewPlaythrough() {
  const open = useShell((s) => s.play?.playthroughs?.creating ?? false);

  return (
    <NewRunDialog
      open={open}
      onClose={() => useShell.setPath("play.playthroughs.creating", false)}
    />
  );
}
