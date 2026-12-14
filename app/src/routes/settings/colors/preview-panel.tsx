import type { PropsWithChildren } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { Card } from "@/components/card";
import { previewUrl } from "@/lib/colors";
import { ShotsContext } from "@/routes/settings/colors/shots-context";
import { useUi } from "@/stores/ui";
import { PanelBody } from "./panel-body";
import { PanelTabs } from "./panel-tabs";
import { useLoadedImage } from "./use-loaded-image";

/** Props for {@link PreviewPanel}. */
interface PreviewPanelProps {
  palette: PaletteView;
  /** The color to paint, as the picker has it now, or null for vanilla. */
  picked: Picked | null;
  /** The color as saved, which the thumbnails show: they skip the
   * drag's steps, so several sheets don't flood the backend. */
  saved: Picked | null;
  /** Why the preview shows vanilla, say. Laid over it, so its coming and
   * going moves nothing. */
  note?: string;
}

/** The selected palette's game texture, painted by the seed's own code as
 * the picker moves, or a sphere lit with a material's colors where it
 * writes params. A wipe slides between vanilla and the pick, What Changes
 * greys the texels the palette leaves alone, and a palette with several
 * sheets shows each. */
export function PreviewPanel({
  palette,
  picked,
  saved,
  note,
}: PreviewPanelProps) {
  return (
    <Card title={palette.label}>
      <ShotsProvider palette={palette} picked={picked}>
        {palette.views.length > 0 && <PanelTabs />}
        <PanelBody
          palette={palette}
          picked={picked}
          saved={saved}
          note={note}
        />
      </ShotsProvider>
    </Card>
  );
}

/** Props for {@link ShotsProvider}. */
interface ShotsProviderProps extends PropsWithChildren {
  palette: PaletteView;
  /** The color to paint, as the picker has it now, or null for vanilla. */
  picked: Picked | null;
}

/** Loads the palette's sheet in the pick and in vanilla for the panel's
 * parts, and keeps them across its tabs. Subscribes to the sheet shown and
 * to What changes, which the textures are painted with. */
function ShotsProvider({ palette, picked, children }: ShotsProviderProps) {
  const sheet = useUi((s) => s.colors.sheets[palette.id] ?? 0);
  const changes = useUi((s) => s.colors.changes);

  const shot = {
    id: palette.id,
    sheet: Math.min(sheet, palette.sheets - 1),
    changes,
  };

  const after = useLoadedImage(previewUrl({ ...shot, picked }));
  const before = useLoadedImage(previewUrl({ ...shot, picked: null }));

  return <ShotsContext value={{ after, before }}>{children}</ShotsContext>;
}
