import { NoSeed } from "@/components/no-seed";
import { PanelPage } from "@/components/page-header";
import { CoveredSpoiler } from "@/routes/spoiler/spoiler-sheet";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useRunSeed } from "@/stores/tracked";

/** The open run's seed's spoiler (outside a run, the installed seed's),
 * inline in a card the way Checks draws its table, or where to make the
 * seed when there's none. */
export function SpoilerView() {
  const inRun = useRoute((s) => s.run !== null);
  const seed = useRunSeed();
  const installed = useSeeds((s) => s.history.installed?.id);
  const id = inRun ? seed : installed;
  if (id === undefined) return <NoSeed />;
  return (
    <PanelPage>
      <CoveredSpoiler id={id} />
    </PanelPage>
  );
}
