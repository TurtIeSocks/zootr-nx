import { type ReactNode, use, useState } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { SwitchField } from "@/components/toggle-field";
import { previewUrl } from "@/lib/colors";
import { cn } from "@/lib/utils";
import { DrawFailed } from "@/routes/settings/colors/draw-failed";
import { ShotsContext } from "@/routes/settings/colors/shots-context";
import { useUi } from "@/stores/ui";
import { TAG } from "./preview-tag";
import { useLoadedImage } from "./use-loaded-image";

/** Props for {@link TexturePane}. */
interface TexturePaneProps {
  palette: PaletteView;
  /** The color as saved, which the thumbnails show. */
  saved: Picked | null;
  /** The note over the preview, if any. */
  tag: ReactNode;
}

/** The palette's textures: the wipe over its sheet, the slider that moves
 * it, What changes, and a thumbnail for each of several sheets. */
export function TexturePane({ palette, saved, tag }: TexturePaneProps) {
  /** The divider, as a percent from the left: vanilla shows left of it,
   * the pick right of it. At 0 the pick fills the frame. The shots read it
   * and the slider writes it, so it lives above both. */
  // biome-ignore lint/plugin: the shots and the slider beside them both read and write the divider
  const [wipe, setWipe] = useState(0);

  return (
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
  );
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
