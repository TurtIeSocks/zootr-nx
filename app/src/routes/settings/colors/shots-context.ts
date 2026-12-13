import { createContext } from "react";
import type { useLoadedImage } from "@/routes/settings/colors/use-loaded-image";

/** The palette's sheet painted in the pick, and in vanilla, as loaded. */
export interface ShotsLoaded {
  after: ReturnType<typeof useLoadedImage>;
  before: ReturnType<typeof useLoadedImage>;
}

/** The textures around the preview's parts, which draw them. */
export const ShotsContext = createContext<ShotsLoaded>({
  after: { src: null, failed: false },
  before: { src: null, failed: false },
});
