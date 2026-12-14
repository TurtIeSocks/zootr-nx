import { useEffect, useState } from "react";
import { commands, type PaletteView, type Picked } from "@/bindings";
import { Card } from "@/components/card";
import { SwitchField } from "@/components/toggle-field";
import { call } from "@/lib/api";
import { previewUrl } from "@/lib/colors";
import { useShell } from "@/stores/shell";
import { useLoadedImage } from "./use-loaded-image";

/** Props for {@link HudPreview}. */
interface HudPreviewProps {
  /** The HUD group's palettes. */
  palettes: PaletteView[];
  /** A palette's color as the picker has it now, or null for vanilla. */
  picked: (palette: PaletteView) => Picked | null;
}

/** The HUD assembled: hearts, the magic meter, the rupee counter, the
 * pause menu's header and a line of Navi's, each texture painted by the
 * seed's own code and each layout color laid on as the game tints it.
 * Low health pulses the hearts, Using magic lights the meter's glow. */
export function HudPreview({ palettes, picked }: HudPreviewProps) {
  const slots = (id: string) => {
    const palette = palettes.find((p) => p.id === id);
    return { palette, picked: palette ? picked(palette) : null };
  };

  const text = useSlots(slots("ui-text"))[0];
  const navi = useSlots(slots("navi-prompt"))[0];

  const hearts = slots("hearts");

  const pulse = useSlots(hearts)[1];

  const meter = slots("magic-meter");

  // The switches start off again each time the preview is drawn.
  useEffect(() => () => useShell.setPath("settings.colors.hud", undefined), []);

  return (
    <Card title="HUD" description="Every HUD palette at once, as picked">
      <div className="flex flex-col gap-3 p-4">
        <div
          role="img"
          aria-label="The HUD in the picked colors"
          className="relative aspect-video w-full overflow-hidden rounded-md border border-line bg-[radial-gradient(circle_at_50%_30%,#3b4a2a,#141a10)]"
        >
          <HudHeader picked={slots("pause-backdrop").picked} text={text} />
          <div className="absolute top-[30%] left-3 flex flex-col gap-1">
            <div className="flex -space-x-1">
              <Hearts picked={hearts.picked} pulse={pulse} />
            </div>
            <div className="relative h-2 w-28">
              <MeterGlow picked={meter.picked} />
              <MeterFill picked={meter.picked} />
            </div>
          </div>
          <div className="absolute top-[30%] right-3 flex items-center gap-1">
            <RupeeIcon picked={slots("rupee-icon").picked} />
            <span className="font-semibold text-sm" style={{ color: text }}>
              0/200
            </span>
          </div>
          <div
            className="absolute inset-x-6 bottom-3 rounded-2xl bg-black/70 px-4 py-2 text-white text-xs"
            style={{ boxShadow: `0 0 10px ${navi}66` }}
          >
            This <span style={{ color: navi }}>Deku Baba</span>... looks kinda
            wilted.
          </div>
        </div>
        <div className="flex flex-wrap gap-4">
          <HudSwitch field="low" id="hud-low" label="Low health" />
          <HudSwitch field="magic" id="hud-magic" label="Using magic" />
        </div>
      </div>
    </Card>
  );
}

/** Props for the parts of the HUD that paint a sheet. */
interface SheetProps {
  /** The color of the palette it paints, or null for vanilla. */
  picked: Picked | null;
}

/** Props for {@link HudSwitch}. */
interface HudSwitchProps {
  /** Which of the preview's switches it is. */
  field: "low" | "magic";
  id: string;
  label: string;
}

/** One of the preview's switches. Subscribes to whether it's on. */
function HudSwitch({ field, id, label }: HudSwitchProps) {
  const on = useShell((s) => s.settings?.colors?.hud?.[field] ?? false);

  return (
    <SwitchField
      id={id}
      label={label}
      checked={on}
      onChange={(next) =>
        useShell.setPath(`settings.colors.hud.${field}`, next)
      }
    />
  );
}

/** The pause menu's header, with its title. Loads the header's sheet. */
function HudHeader({ picked, text }: SheetProps & { text?: string }) {
  const header = useSheet("pause-backdrop", 0, picked);

  if (!header) return null;

  return (
    <div className="absolute inset-x-0 top-0 h-1/4">
      <img src={header} alt="" className="size-full object-cover" />
      <span
        className="absolute inset-x-0 top-1 text-center font-semibold text-xs"
        style={{ color: text }}
      >
        Items
      </span>
    </div>
  );
}

/** The three hearts, and over each, at low health, its pulse in `pulse`.
 * Loads the hearts' sheet once for all three. */
function Hearts({ picked, pulse }: SheetProps & { pulse?: string }) {
  const src = useSheet("hearts", 0, picked);

  return [0, 1, 2].map((i) =>
    src ? (
      <span key={i} className="relative size-8">
        <img src={src} alt="" className="size-full" />
        {pulse && <Pulse src={src} pulse={pulse} />}
      </span>
    ) : (
      <span key={i} className="size-8" />
    ),
  );
}

/** A heart's pulse laid over it, while health is low. Subscribes to low
 * health. */
function Pulse({ src, pulse }: { src: string; pulse: string }) {
  const low = useShell((s) => s.settings?.colors?.hud?.low ?? false);

  return (
    low && (
      <span
        aria-hidden
        className="absolute inset-0 animate-pulse mix-blend-screen motion-reduce:animate-none"
        style={{
          maskImage: `url("${src}")`,
          maskSize: "contain",
          WebkitMaskImage: `url("${src}")`,
          background: pulse,
        }}
      />
    )
  );
}

/** The magic meter's glow, while magic is in use. Loads the glow's sheet.
 * Subscribes to whether it is. */
function MeterGlow({ picked }: SheetProps) {
  const magic = useShell((s) => s.settings?.colors?.hud?.magic ?? false);

  const glow = useSheet("magic-meter", 1, picked);

  if (!magic || !glow) return null;

  return (
    <img
      src={glow}
      alt=""
      className="absolute inset-0 size-full scale-y-[2.5] blur-[3px]"
    />
  );
}

/** The magic meter. Loads the meter's sheet. */
function MeterFill({ picked }: SheetProps) {
  const fill = useSheet("magic-meter", 0, picked);

  if (!fill) return null;

  return (
    <img src={fill} alt="" className="absolute inset-0 size-full rounded-sm" />
  );
}

/** The rupee counter's icon. Loads the icon's sheet. */
function RupeeIcon({ picked }: SheetProps) {
  const rupee = useSheet("rupee-icon", 0, picked);

  if (!rupee) return null;

  return <img src={rupee} alt="" className="size-6" />;
}

/** A palette's sheet, painted with `picked`, once loaded. */
function useSheet(id: string, sheet: number, picked: Picked | null) {
  return useLoadedImage(previewUrl({ id, sheet, picked })).src;
}

/** Each slot's color: vanilla without a pick, the split colors when
 * split, else the pick and what the others follow it to. */
function useSlots({
  palette,
  picked,
}: {
  palette?: PaletteView;
  picked: Picked | null;
}): string[] {
  const [followed, setFollowed] = useState<string[]>([]);

  const hex = picked && !picked.split?.length ? picked.hex : null;
  const id = palette?.id;

  useEffect(() => {
    if (!id || !hex) return;
    let live = true;
    call(commands.colorsFollow(id, hex)).then((s) => live && setFollowed(s));
    return () => {
      live = false;
    };
  }, [id, hex]);

  if (!palette) return [];

  if (!picked) return palette.vanilla;

  if (picked.split?.length) return [picked.hex, ...picked.split];

  return followed[0] === picked.hex
    ? followed
    : palette.vanilla.map(() => picked.hex);
}
