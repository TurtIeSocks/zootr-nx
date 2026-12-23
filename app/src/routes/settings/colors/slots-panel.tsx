import type { CSSProperties } from "react";
import type { PaletteView, Picked } from "@/bindings";
import { Card } from "@/components/card";
import { noteClass } from "@/components/styles";
import { cn } from "@/lib/utils";
import { useSlots } from "./use-slots";

/** Props for {@link SlotsPanel}. */
interface SlotsPanelProps {
  palette: PaletteView;
  /** The color as the picker has it now, or null for vanilla. */
  picked: Picked | null;
  /** Why the colors shown are vanilla's, say. */
  note?: string;
}

/** The selected palette's colors by name, for one with no texture and no
 * model to paint: the game lays its color on an effect or the sky as it
 * plays. */
export function SlotsPanel({ palette, picked, note }: SlotsPanelProps) {
  return (
    <Card title={palette.label}>
      <SlotList palette={palette} picked={picked} />
      <p className={cn(noteClass, "px-4 pb-4")}>
        {note ??
          (palette.group === "world"
            ? "The game's own light mixes in, so each sky comes out close to its color, not exactly it. The land picks up some of it too."
            : "The game mixes these with its own light, so the result only shows in the game.")}
      </p>
    </Card>
  );
}

/** Each of the palette's colors beside its name, a sky's fading to the
 * horizon. */
function SlotList({ palette, picked }: Omit<SlotsPanelProps, "note">) {
  const slots = useSlots({ palette, picked });

  return (
    <ul
      aria-label={`${palette.label} colors`}
      className="flex flex-col gap-2 px-4 pb-3"
    >
      {slots.map((hex, i) => (
        <li key={palette.names[i]} className="flex items-center gap-3 text-sm">
          {palette.group === "world" ? (
            <span
              aria-hidden
              className="h-10 w-16 shrink-0 rounded border border-line bg-linear-to-t from-[color-mix(in_oklab,var(--sky),white_50%)] to-(--sky)"
              style={{ "--sky": hex } as CSSProperties}
            />
          ) : (
            <span
              aria-hidden
              className="h-6 w-16 shrink-0 rounded border border-line"
              style={{ background: hex }}
            />
          )}
          <span className="flex-1">{palette.names[i]}</span>
          <span className="text-ink-muted text-xs tabular-nums">{hex}</span>
        </li>
      ))}
    </ul>
  );
}
