import { BookmarkPlus } from "lucide-react";
import { useEffect } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { SaveFavoriteDialog } from "@/features/generate/save-favorite-dialog";
import { useShell } from "@/stores/shell";

/** Saves the run's settings, pins, colors and music as a favorite. */
export function SaveFavorite() {
  // The dialog closes with the button.
  useEffect(
    () => () => useShell.setPath("play.generate.favorite", undefined),
    [],
  );

  return (
    <>
      <GhostButton
        onClick={() => useShell.setPath("play.generate.favorite", true)}
      >
        <BookmarkPlus />
        Save as favorite
      </GhostButton>
      <SaveFavoriteDialog />
    </>
  );
}
