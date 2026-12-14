import type { PaletteView, Picked } from "@/bindings";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";
import { ModelView } from "./model-view";
import { TAG } from "./preview-tag";
import { TexturePane } from "./texture-pane";

/** Props for {@link PanelBody}. */
interface PanelBodyProps {
  palette: PaletteView;
  /** The color to paint, as the picker has it now, or null for vanilla. */
  picked: Picked | null;
  /** The color as saved, which the thumbnails show. */
  saved: Picked | null;
  /** Why the preview shows vanilla, say. Laid over it. */
  note?: string;
}

/** What the panel's tab shows: the palette's model, or its textures.
 * Subscribes to the tab shown. */
export function PanelBody({ palette, picked, saved, note }: PanelBodyProps) {
  const tab = useUi((s) => s.colors.tab);

  const onModel = tab === "model" && palette.views.length > 0;
  const tag = note && (
    <span className={cn(TAG, "inset-x-0 z-10 mx-auto w-fit")}>{note}</span>
  );

  return onModel ? (
    <div className="p-4">
      <ModelView palette={palette} picked={picked}>
        {tag}
      </ModelView>
    </div>
  ) : (
    <TexturePane palette={palette} saved={saved} tag={tag} />
  );
}
