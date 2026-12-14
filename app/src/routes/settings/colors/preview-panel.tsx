import { type PropsWithChildren, type ReactNode, use, useState } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { Card } from "@/components/card";
import { SwitchField } from "@/components/toggle-field";
import { Segmented } from "@/components/ui/segmented";
import { previewUrl } from "@/lib/colors";
import { cn } from "@/lib/utils";
import { DrawFailed } from "@/routes/settings/colors/draw-failed";
import { ShotsContext } from "@/routes/settings/colors/shots-context";
import { type Ui, useUi } from "@/stores/ui";
import { ModelView } from "./model-view";
import { useLoadedImage } from "./use-loaded-image";

/** What the panel shows: the palette's textures, or its model. */
type Tab = Ui["colors"]["tab"];

const TABS: readonly { id: Tab; label: string }[] = [
  { id: "texture", label: "Texture" },
  { id: "model", label: "Model" },
];

/** A label over the preview: the wipe's sides, or a note. */
const TAG =
  "absolute top-2 rounded bg-black/60 px-1.5 py-0.5 text-white text-xs";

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
  const tab = useUi((s) => s.colors.tab);

  /** The divider, as a percent from the left: vanilla shows left of it,
   * the pick right of it. At 0 the pick fills the frame. */
  const [wipe, setWipe] = useState(0);

  const setTab = (t: Tab) => useUi.setPath("colors.tab", t);
  const onModel = tab === "model" && palette.views.length > 0;
  const tag = note && (
    <span className={cn(TAG, "inset-x-0 z-10 mx-auto w-fit")}>{note}</span>
  );

  return (
    <Card title={palette.label}>
      <ShotsProvider palette={palette} picked={picked}>
        {palette.views.length > 0 && (
          <div className="px-4 pt-4">
            <Segmented
              full
              options={TABS}
              value={onModel ? "model" : "texture"}
              onValueChange={setTab}
            />
          </div>
        )}
        {onModel ? (
          <div className="p-4">
            <ModelView palette={palette} picked={picked}>
              {tag}
            </ModelView>
          </div>
        ) : (
          <div className="flex flex-col gap-3 p-4">
            <Shots palette={palette} tag={tag} wipe={wipe} />
            <input
              type="range"
              min={0}
              max={100}
              value={wipe}
              aria-label="Uncover vanilla from the left"
              onChange={(e) => setWipe(Number(e.target.value))}
              className="w-full accent-primary"
            />
            <ChangesSwitch />
            {palette.sheets > 1 && (
              <fieldset className="grid grid-cols-6 gap-1">
                <legend className="sr-only">Texture</legend>
                {Array.from({ length: palette.sheets }, (_, i) => (
                  <SheetThumb
                    // biome-ignore lint/suspicious/noArrayIndexKey: sheets are numbered
                    key={i}
                    palette={palette}
                    sheet={i}
                    saved={saved}
                  />
                ))}
              </fieldset>
            )}
          </div>
        )}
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

/** Props for {@link Shots}. */
interface ShotsProps {
  palette: PaletteView;
  /** The note over the preview, if any. */
  tag: ReactNode;
  /** The divider, as a percent from the left. */
  wipe: number;
}

/** The palette's sheet painted in the pick over the sheet in vanilla,
 * with the wipe's divider between. Draws the textures loaded for the
 * panel. */
function Shots({ palette, tag, wipe }: ShotsProps) {
  const { after, before } = use(ShotsContext);

  return (
    <div className="relative aspect-square w-full overflow-hidden rounded-md border border-line bg-surface-sunken">
      {tag}
      {before.src && (
        <img
          src={before.src}
          alt={`${palette.label} in vanilla colors`}
          className="absolute inset-0 size-full object-contain"
        />
      )}
      {after.src && (
        <img
          src={after.src}
          alt={`${palette.label} in the picked color`}
          style={{ clipPath: `inset(0 0 0 ${wipe}%)` }}
          className="absolute inset-0 size-full object-contain"
        />
      )}
      {wipe > 0 && (
        <>
          <div
            aria-hidden
            className="absolute inset-y-0 w-0.5 bg-white/80 shadow"
            style={{ left: `${wipe}%` }}
          />
          <span className={cn(TAG, "left-2")}>Vanilla</span>
          {wipe < 100 && <span className={cn(TAG, "right-2")}>Picked</span>}
        </>
      )}
      {(after.failed || before.failed) && !after.src && (
        <DrawFailed what="preview" />
      )}
    </div>
  );
}

/** Whether the preview greys the texels the palette leaves alone.
 * Subscribes to it. */
function ChangesSwitch() {
  const changes = useUi((s) => s.colors.changes);

  return (
    <SwitchField
      id="colors-changes"
      label="What changes"
      checked={changes}
      onChange={(on) => useUi.setPath("colors.changes", on)}
    />
  );
}

/** Props for {@link SheetThumb}. */
interface SheetThumbProps {
  palette: PaletteView;
  /** Which of the palette's sheets it shows. */
  sheet: number;
  /** The color as saved, which the thumbnails show. */
  saved: Picked | null;
}

/** One of the palette's sheets, small, pressed while it's the one shown.
 * Subscribes to whether it is. */
function SheetThumb({ palette, sheet, saved }: SheetThumbProps) {
  const pressed = useUi(
    (s) =>
      sheet === Math.min(s.colors.sheets[palette.id] ?? 0, palette.sheets - 1),
  );

  return (
    <Thumb
      label={`Preview ${sheet + 1} of ${palette.sheets}`}
      url={previewUrl({ id: palette.id, sheet, picked: saved })}
      pressed={pressed}
      onPress={() =>
        useUi.setPath("colors.sheets", (s) => ({ ...s, [palette.id]: sheet }))
      }
    />
  );
}

/** Props for {@link Thumb}. */
interface ThumbProps {
  label: string;
  url: string;
  pressed: boolean;
  onPress: () => void;
}

/** One of a palette's sheets, small: pressing it shows it large. */
function Thumb({ label, url, pressed, onPress }: ThumbProps) {
  const { src } = useLoadedImage(url);

  return (
    <button
      type="button"
      aria-pressed={pressed}
      aria-label={label}
      onClick={onPress}
      className={cn(
        "aspect-square cursor-pointer overflow-hidden rounded border border-line bg-surface-sunken transition-colors hover:border-ink-muted",
        pressed && "border-primary ring-1 ring-primary",
      )}
    >
      {src && <img src={src} alt="" className="size-full object-contain" />}
    </button>
  );
}
