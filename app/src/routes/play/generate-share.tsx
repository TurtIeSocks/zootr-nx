import { ShareDialog } from "@/routes/play/share-dialog";
import { useShell } from "@/stores/shell";

/** The Generate menu's share code dialog. Subscribes to whether it's open. */
export function GenerateShare({ id }: { id: string }) {
  const open = useShell((s) => s.play?.play?.generate === "share");

  return (
    <ShareDialog
      id={id}
      open={open}
      onClose={() => useShell.setPath("play.play.generate", undefined)}
    />
  );
}
