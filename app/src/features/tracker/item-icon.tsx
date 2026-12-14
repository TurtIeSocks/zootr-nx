import { type ReactNode, useState } from "react";
import type { Glyph } from "@/bindings";
import { fallbackIcon } from "@/features/tracker/fallback-icons";
import { iconUrl } from "@/features/tracker/icons";
import { cn } from "@/lib/utils";
import { useItems } from "@/stores/items";

/** A color laid over an icon's own pixels, `layers` times. */
interface Veil {
  color: string;
  layers: number;
}

/** Props for {@link ItemIcon}. */
interface ItemIconProps {
  /** The dump's name for it. */
  icon: string;
  glyph: Glyph;
  ink: string;
  /** Greys the icon and lays this over it. Its parent must be positioned. */
  veil?: Veil;
}

/** `veil`'s layers, each drawn by `layer` over the whole parent. */
const layers = (veil: Veil | undefined, layer: (color: string) => ReactNode) =>
  Array.from({ length: veil?.layers ?? 0 }, (_, i) => (
    <span
      // biome-ignore lint/suspicious/noArrayIndexKey: layers are only positions
      key={i}
      aria-hidden
      className="absolute inset-0 flex items-center justify-center"
    >
      {veil && layer(veil.color)}
    </span>
  ));

/** The dump's icon, a pulse while those build, or zootr-nx's own when
 * game assets are off or the icon won't load. Fills its parent. */
export function ItemIcon({ icon, glyph, ink, veil }: ItemIconProps) {
  const art = useItems((s) => s.art);

  if (art === "building") {
    return (
      <span
        className={cn("size-full animate-pulse rounded-sm bg-current/15", ink)}
      />
    );
  }

  if (art === "game") {
    return (
      <GameIcon key={icon} icon={icon} glyph={glyph} ink={ink} veil={veil} />
    );
  }

  return <FallbackIcon glyph={glyph} ink={ink} veil={veil} />;
}

/** The dump's icon, or zootr-nx's own once it won't load. Keyed by the
 * icon, and gone during a build, so a new icon or build tries again. */
function GameIcon({ icon, glyph, ink, veil }: ItemIconProps) {
  const [broken, setBroken] = useState(false);

  if (broken) return <FallbackIcon glyph={glyph} ink={ink} veil={veil} />;

  const src = iconUrl(icon);
  // The mask keeps the veil to the icon's own pixels.
  const mask = `url("${src}") center / contain no-repeat`;

  return (
    <>
      <img
        src={src}
        alt=""
        draggable={false}
        className={cn("size-full object-contain", veil && "grayscale")}
        onError={() => setBroken(true)}
      />
      {layers(veil, (background) => (
        <span
          className="size-full"
          style={{ background, mask, WebkitMask: mask }}
        />
      ))}
    </>
  );
}

/** zootr-nx's own icon for a cell, in the grid's ink, so a missing item's
 * faded icon still shows. */
function FallbackIcon({ glyph, ink, veil }: Omit<ItemIconProps, "icon">) {
  const Icon = fallbackIcon(glyph);
  const cls = "size-[65%] stroke-[1.5]";

  return (
    <>
      <Icon className={cn(cls, ink)} />
      {layers(veil, (color) => (
        <Icon className={cls} style={{ color }} />
      ))}
    </>
  );
}
