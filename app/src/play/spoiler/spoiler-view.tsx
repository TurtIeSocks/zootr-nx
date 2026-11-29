import { NoSeed } from "@/components/no-seed";
import { CoveredSpoiler } from "@/play/spoiler/spoiler-sheet";
import { PanelPage } from "@/shell/page-header";
import { useSeeds } from "@/stores/seeds";

/** The installed seed's spoiler, inline in a card the way Checks draws its
 * table, or where to make one when none is installed. */
export function SpoilerView() {
  const id = useSeeds((s) => s.history.installed?.id);
  if (id === undefined) return <NoSeed />;
  return (
    <PanelPage>
      <CoveredSpoiler id={id} />
    </PanelPage>
  );
}
