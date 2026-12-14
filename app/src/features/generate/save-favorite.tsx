import { BookmarkPlus } from "lucide-react";
import { useState } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { FavoriteDialog } from "@/features/generate/favorite-dialog";

/** Saves the run's settings, pins, colors and music as a favorite. */
export function SaveFavorite() {
  const [naming, setNaming] = useState(false);

  return (
    <>
      <GhostButton onClick={() => setNaming(true)}>
        <BookmarkPlus />
        Save as favorite
      </GhostButton>
      <FavoriteDialog open={naming} onClose={() => setNaming(false)} />
    </>
  );
}
