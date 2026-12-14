import { type ReactNode, useEffect, useRef, useState } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { ModelFailed } from "./model-failed";
import { loadAlbedo, type Model, type Part, setAlbedo } from "./model-mesh";
import type { Stage } from "./model-stage";
import { Turntable } from "./turntable";
import { ViewTabs } from "./view-tabs";

/** Props for {@link ModelView}. */
interface ModelViewProps {
  palette: PaletteView;
  /** The color to paint, as the picker has it now, or null for vanilla. */
  picked: Picked | null;
  /** Laid over the model: a note. */
  children?: ReactNode;
}

/** The palette's model in the bind pose, turning, with its albedos as the
 * seed paints them: drag to orbit, scroll to zoom. Another palette's
 * model swaps in only the shapes that differ. No game shaders. */
export function ModelView({ palette, picked, children }: ModelViewProps) {
  const box = useRef<HTMLDivElement>(null);
  const at = useRef<Stage | null>(null);

  const [model, setModel] = useState<Model | null>(null);

  // Vanilla albedos load once a part; painted ones again as the pick
  // moves, the newest pick only, one round in flight.
  useAlbedos(palette.id, model, false, null);
  useAlbedos(palette.id, model, true, picked);

  return (
    <div className="flex flex-col gap-3">
      <div
        ref={box}
        role="img"
        aria-label={`${palette.label} on its model`}
        className="relative aspect-square w-full cursor-grab overflow-hidden rounded-md border border-line bg-surface-sunken active:cursor-grabbing"
      >
        {children}
        <span className="pointer-events-none absolute bottom-2 left-2 rounded bg-black/60 px-1.5 py-0.5 text-white text-xs">
          Drag to turn, scroll to zoom
        </span>
        <Turntable box={box} at={at} setModel={setModel} />
        <ModelFailed palette={palette} at={at} setModel={setModel} />
      </div>
      <ViewTabs palette={palette} />
    </div>
  );
}

/** Keeps `model`'s albedos drawn: those the palette paints (`painted`)
 * with `picked`, or the rest as they are, once each. */
function useAlbedos(
  id: string,
  model: Model | null,
  painted: boolean,
  picked: Picked | null,
) {
  // Outlives renders, so a round in flight sees the newest pick and model.
  const at = useRef({ model, picked, loading: false });

  const drawn = painted ? "painted" : "vanilla";

  useEffect(() => {
    const s = at.current;
    Object.assign(s, { model, picked });
    const next = () => {
      const { model: m, picked: asked } = s;
      if (s.loading || !m) return;
      const parts: Part[] = m.parts.filter(
        (p) =>
          p.head.albedo &&
          p.head.painted === painted &&
          (painted || p.drawn !== "vanilla"),
      );
      if (!parts.length) return;
      s.loading = true;
      Promise.all(parts.map((p) => loadAlbedo(id, p, asked).catch(() => null)))
        .then((textures) =>
          textures.forEach((t, i) => {
            const part = parts[i];
            // Skip a part the next model dropped, or painted the other way.
            if (
              part &&
              part.head.painted === painted &&
              s.model?.parts.includes(part)
            ) {
              setAlbedo(part, t);
              part.drawn = drawn;
            } else t?.dispose();
          }),
        )
        .finally(() => {
          s.loading = false;
          if (s.model !== m || s.picked !== asked) next();
        });
    };
    next();
  }, [id, model, painted, picked, drawn]);
}
