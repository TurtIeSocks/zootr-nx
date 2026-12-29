import { Segmented } from "@/components/ui/segmented";
import { tabsFor } from "@/lib/spoiler/rows";
import { useShownTab, useSpoiler } from "@/routes/spoiler/spoiler-context";
import { useUi } from "@/stores/ui";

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
