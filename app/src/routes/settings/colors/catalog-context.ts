import { createContext } from "react";
import type { PaletteView } from "@/bindings";

/** Every palette, whether they're still being read, and why they couldn't
 * be. */
export interface Catalog {
  palettes: PaletteView[];
  loading: boolean;
  error: string | undefined;
}

/** The palette catalog around the pane's parts, which each take what they
 * draw from it. */
export const CatalogContext = createContext<Catalog>({
  palettes: [],
  loading: true,
  error: undefined,
});
