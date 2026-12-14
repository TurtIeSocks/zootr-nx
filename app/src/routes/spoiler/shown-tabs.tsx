import type { Spoiler } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import type { SpoilerTab } from "@/lib/spoiler/rows";
import { useShownTab, useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useUi } from "@/stores/ui";

/** The tabs a seed with logic shows, in order. */
const TABS: { id: SpoilerTab; label: string }[] = [
  { id: "spheres", label: "Spheres" },
  { id: "hero", label: "Way of the Hero" },
  { id: "checks", label: "All Checks" },
];

/** The tab a seed with shuffled doors adds. */
const ENTRANCES = { id: "entrances", label: "Entrances" } as const;

/** The tabs `spoiler` shows: each extra one only when the seed has it. */
const tabsFor = (spoiler: Spoiler): { id: SpoilerTab; label: string }[] => [
  ...TABS,
  ...(spoiler.entrances.length ? [ENTRANCES] : []),
];

/** The tabs to pick between. It subscribes to the tab shown. */
export function ShownTabs() {
  const { spoiler } = useSpoiler();
  const tab = useShownTab();

  return (
    <Segmented
      options={tabsFor(spoiler)}
      value={tab}
      onValueChange={(next) => useUi.setPath("spoiler.tab", next)}
    />
  );
}
