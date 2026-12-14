import { type RefObject, useEffect, useState } from "react";
import type { PaletteView } from "@/bindings";
import { DrawFailed } from "@/routes/settings/colors/draw-failed";
import { drop, loadModel, type Model } from "./model-mesh";
import { type Stage, show } from "./model-stage";
import { useView } from "./use-view";

/** Props for {@link ModelLoader}. */
interface ModelLoaderProps {
  /** The palette whose model loads. */
  palette: PaletteView;
  /** The stage the model is drawn into. */
  at: RefObject<Stage | null>;
  /** Takes the model once it's drawn. */
  setModel: (model: Model | null) => void;
}

/** Loads the palette's model for its view into the stage, and says so when
 * it can't. */
export function ModelLoader({ palette, at, setModel }: ModelLoaderProps) {
  const v = useView(palette);

  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    setFailed(false);
    loadModel(palette.id, v)
      .then((next) => {
        const s = at.current;
        if (alive && s) setModel(show(s, next));
        else drop(next);
      })
      .catch(() => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [palette.id, v, at, setModel]);

  return failed ? <DrawFailed what="model" /> : null;
}
