import type { PaletteView } from "@/bindings";
import { useUi } from "@/stores/ui";

/** The palette's model view as picked, kept to the views it has. */
export function useView(palette: PaletteView) {
  return useUi((s) =>
    Math.min(s.colors.views[palette.id] ?? 0, palette.views.length - 1),
  );
}
