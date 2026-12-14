import type { PaletteView } from "@/bindings";
import { Segmented } from "@/components/ui/segmented";
import { useUi } from "@/stores/ui";
import { useView } from "./use-view";

/** Props for {@link ViewTabs}. */
interface ViewTabsProps {
  palette: PaletteView;
}

/** The tabs between a palette's model views, when it has several.
 * Subscribes to the view shown. */
export function ViewTabs({ palette }: ViewTabsProps) {
  const v = useView(palette);

  const setView = (i: number) =>
    useUi.setPath("colors.views", (s) => ({ ...s, [palette.id]: i }));

  if (palette.views.length < 2) return null;

  return (
    <Segmented
      full
      options={palette.views.map((label, id) => ({ id, label }))}
      value={v}
      onValueChange={setView}
    />
  );
}
