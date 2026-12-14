import type { Spoiler } from "@/bindings";
import { Help } from "@/components/help";
import { CheckboxField } from "@/components/toggle-field";
import { Segmented } from "@/components/ui/segmented";
import { hasLogic, type SpoilerTab } from "@/lib/spoiler/rows";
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

/** The tabs, and Spheres' hero filter; or, for a seed without logic, why
 * only its checks show. */
export function TabBar() {
  const { spoiler } = useSpoiler();
  const tab = useShownTab();

  if (!hasLogic(spoiler))
    return (
      <p className="text-[13px] text-ink-muted">
        This seed predates the rounds, the Way of the Hero and the rules, or
        logic didn't place it, so only its checks show.
      </p>
    );

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <div className="flex items-center gap-2">
        <Segmented
          options={tabsFor(spoiler)}
          value={tab}
          onValueChange={(next) => useUi.setPath("spoiler.tab", next)}
        />
        <Help topic="spoiler" />
      </div>
      {tab === "spheres" && <HeroOnlyField />}
    </div>
  );
}

/** Narrows Spheres to the Way of the Hero. Subscribes to the filter. */
function HeroOnlyField() {
  const [heroOnly, setHeroOnly] = useUi.usePath("spoiler.heroOnly");

  return (
    <CheckboxField
      label="Way of the Hero Only"
      checked={heroOnly}
      onChange={setHeroOnly}
      className="ml-auto"
    />
  );
}
