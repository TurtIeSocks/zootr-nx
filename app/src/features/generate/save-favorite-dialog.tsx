import { FavoriteDialog } from "@/features/generate/favorite-dialog";
import { useShell } from "@/stores/shell";

/** The Save as favorite dialog. Subscribes to whether it's open. */
export function SaveFavoriteDialog() {
  const open = useShell((s) => s.play?.generate?.favorite ?? false);

  return (
    <FavoriteDialog
      open={open}
      onClose={() => useShell.setPath("play.generate.favorite", false)}
    />
  );
}
