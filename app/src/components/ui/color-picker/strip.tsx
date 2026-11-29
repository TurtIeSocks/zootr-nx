import { clamp01 } from "./color-picker.helpers";

/** Props for {@link Strip}. */
interface StripProps {
  /** Its `data-slot`. */
  slot: string;
  label: string;
  /** Where its thumb sits, from 0 at the left to 1 at the right. */
  fraction: number;
  /** The value at the right end, as a screen reader hears it; an arrow
   * key moves one of it. */
  max: number;
  /** A value as a screen reader hears it. */
  valueText: (value: number) => string;
  background: string;
  /** Takes the new fraction, 0 to 1. */
  onChange: (fraction: number) => void;
}

/** A horizontal slider strip: dragged, clicked or nudged with the arrow
 * keys, its thumb a white bar. */
export function Strip({
  slot,
  label,
  fraction,
  max,
  valueText,
  background,
  onChange,
}: StripProps) {
  const handlePointer = (event: React.PointerEvent<HTMLDivElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    onChange(clamp01((event.clientX - rect.left) / rect.width));
  };
  const now = Math.round(fraction * max);

  return (
    <div
      data-slot={slot}
      role="slider"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={max}
      aria-valuenow={now}
      aria-valuetext={valueText(now)}
      tabIndex={0}
      className="relative h-4 w-full cursor-pointer touch-none rounded-[3px]"
      style={{ background }}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        handlePointer(event);
      }}
      onPointerMove={(event) => {
        if (event.buttons) handlePointer(event);
      }}
      onKeyDown={(event) => {
        if (event.key === "ArrowLeft") onChange(clamp01(fraction - 1 / max));
        if (event.key === "ArrowRight") onChange(clamp01(fraction + 1 / max));
      }}
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute top-1/2 h-5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full border border-black/40 bg-white shadow"
        style={{ left: `${fraction * 100}%` }}
      />
    </div>
  );
}
