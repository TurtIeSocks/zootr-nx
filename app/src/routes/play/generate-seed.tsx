import { SeedDialog } from "@/routes/play/seed-dialog";
import { useShell } from "@/stores/shell";

/** The Generate menu's seed dialog. Subscribes to whether it's open. */
export function GenerateSeed({ id }: { id: string }) {
  const open = useShell((s) => s.play?.play?.generate === "seed");

  return (
    <SeedDialog
      id={id}
      open={open}
      onClose={() => useShell.setPath("play.play.generate", undefined)}
    />
  );
}
