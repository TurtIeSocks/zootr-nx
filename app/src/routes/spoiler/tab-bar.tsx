import { Help } from "@/components/help";
import { CheckboxField } from "@/components/toggle-field";
import { hasLogic } from "@/lib/spoiler/rows";
import { ShownTabs } from "@/routes/spoiler/shown-tabs";
import { useShownTab, useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useUi } from "@/stores/ui";

/** The tabs, and Spheres' hero filter; or, for a seed without logic, why
 * only its checks show. */
export function TabBar() {
  const { spoiler } = useSpoiler();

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
        <ShownTabs />
        <Help topic="spoiler" />
      </div>
      <HeroOnlyField />
    </div>
  );
}

/** Narrows Spheres to the Way of the Hero, on that tab only. Subscribes to
 * the tab and the filter. */
function HeroOnlyField() {
  const [heroOnly, setHeroOnly] = useUi.usePath("spoiler.heroOnly");

  const tab = useShownTab();

  if (tab !== "spheres") return null;

  return (
    <CheckboxField
      label="Way of the Hero Only"
      checked={heroOnly}
      onChange={setHeroOnly}
      className="ml-auto"
    />
  );
}
