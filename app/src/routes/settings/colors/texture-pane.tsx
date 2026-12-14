import { type ReactNode, use } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { SwitchField } from "@/components/toggle-field";
import { previewUrl } from "@/lib/colors";
import { cn } from "@/lib/utils";
import { DrawFailed } from "@/routes/settings/colors/draw-failed";
import { ShotsContext } from "@/routes/settings/colors/shots-context";
import { useShell } from "@/stores/shell";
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

/** The palette's textures: its sheet painted in the pick over the sheet in
 * vanilla with the wipe's divider between (the textures loaded for the
 * panel), the slider that moves it, What changes, and a thumbnail for each
 * of several sheets. */
export function TexturePane({ palette, saved, tag }: TexturePaneProps) {
  const { after, before } = use(ShotsContext);

  return (
    <div className="flex flex-col gap-3 p-4">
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
          <AfterShot
            src={after.src}
            alt={`${palette.label} in the picked color`}
          />
        )}
        <WipeMarks />
        {(after.failed || before.failed) && !after.src && (
          <DrawFailed what="preview" />
        )}
      </div>
      <WipeSlider />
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

/** The slider that moves the wipe's divider: vanilla shows left of it, the
 * pick right of it. At 0 the pick fills the frame. It lives in the shell
 * store for the session, so a visit to the Model tab and back keeps it.
 * Subscribes to it. */
function WipeSlider() {
  const wipe = useShell((s) => s.settings?.colors?.wipe ?? 0);

  return (
    <input
      type="range"
      min={0}
      max={100}
      value={wipe}
      aria-label="Uncover vanilla from the left"
      onChange={(e) =>
        useShell.setPath("settings.colors.wipe", Number(e.target.value))
      }
      className="w-full accent-primary"
    />
  );
}

/** Props for {@link AfterShot}. */
interface AfterShotProps {
  src: string;
  alt: string;
}

/** The sheet in the pick, cut off left of the divider. Subscribes to the
 * divider. */
function AfterShot({ src, alt }: AfterShotProps) {
  const wipe = useShell((s) => s.settings?.colors?.wipe ?? 0);

  return (
    <img
      src={src}
      alt={alt}
      style={{ clipPath: `inset(0 0 0 ${wipe}%)` }}
      className="absolute inset-0 size-full object-contain"
    />
  );
}

/** The divider and the labels of the two sides, once it's moved off 0.
 * Subscribes to the divider. */
function WipeMarks() {
  const wipe = useShell((s) => s.settings?.colors?.wipe ?? 0);

  return (
    wipe > 0 && (
      <>
        <div
          aria-hidden
          className="absolute inset-y-0 w-0.5 bg-white/80 shadow"
          style={{ left: `${wipe}%` }}
        />
        <span className={cn(TAG, "left-2")}>Vanilla</span>
        {wipe < 100 && <span className={cn(TAG, "right-2")}>Picked</span>}
      </>
    )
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
