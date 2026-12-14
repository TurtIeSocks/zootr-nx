import { Segmented } from "@/components/ui/segmented";
import { type Ui, useUi } from "@/stores/ui";

/** What the panel shows: the palette's textures, or its model. */
type Tab = Ui["colors"]["tab"];

const TABS: readonly { id: Tab; label: string }[] = [
  { id: "texture", label: "Texture" },
  { id: "model", label: "Model" },
];

/** The tabs over the panel: textures or the model. Subscribes to the tab
 * shown. */
export function PanelTabs() {
  const tab = useUi((s) => s.colors.tab);

  const setTab = (t: Tab) => useUi.setPath("colors.tab", t);

  return (
    <div className="px-4 pt-4">
      <Segmented
        full
        options={TABS}
        value={tab === "model" ? "model" : "texture"}
        onValueChange={setTab}
      />
    </div>
  );
}
