import { Heart } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { FolderTabs } from "@/components/folder-tabs";
import { Button } from "@/components/ui/button";
import { BuildOverview } from "@/play/build-overview";
import { NameDialog } from "@/play/label-dialog";
import { PLAY_FOLDERS } from "@/shell/nav";
import { saveFavorite } from "@/stores/favorites";

/** A standard run after its start: what it was built with, read only, and
 * where the Favorites folder was, a button that saves its settings as a
 * favorite. */
export function StartedTabs({ row }: { row: RunRow }) {
  return (
    <FolderTabs
      label="What the seed was built with"
      value="standard"
      onValueChange={() => {}}
      trailing={<SaveToFavorites />}
      tabs={[
        {
          id: "standard",
          ...PLAY_FOLDERS.standard,
          label: "Built With",
          panel: (
            <div className="p-4">
              <BuildOverview row={row} />
            </div>
          ),
        },
      ]}
    />
  );
}

/** Saves what the run was built with, under a name. */
function SaveToFavorites() {
  const [naming, setNaming] = useState(false);
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        className="mb-1 ml-1"
        onClick={() => setNaming(true)}
      >
        <Heart />
        Save to Favorites
      </Button>
      <NameDialog
        open={naming}
        onClose={() => setNaming(false)}
        heading="Save Favorite"
        description="Keeps this playthrough's settings, pins, colors and music under a name"
        formKey=""
        label={undefined}
        onSave={async (l) => {
          await saveFavorite(l);
        }}
      />
    </>
  );
}
