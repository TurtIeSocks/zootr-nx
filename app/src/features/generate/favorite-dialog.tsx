import { NameDialog } from "@/features/generate/name-dialog";
import { saveFavorite } from "@/stores/favorites";

/** Names the run's settings as a new favorite. */
export function FavoriteDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  return (
    <NameDialog
      open={open}
      onClose={onClose}
      heading="Save as favorite"
      description="Keeps this playthrough's settings, pins, colors and music under a name"
      formKey=""
      label={undefined}
      onSave={async (l) => {
        await saveFavorite(l);
      }}
    />
  );
}
