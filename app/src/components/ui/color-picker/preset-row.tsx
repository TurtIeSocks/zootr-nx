import { useState } from "react";
import { type SwatchEntry, SwatchRow } from "./swatch-row";

/** Props for {@link PresetRow}. */
interface PresetRowProps {
  entries: ReadonlyArray<SwatchEntry>;
  onPick: (value: string) => void;
  /** The eye dropper was clicked. */
  onEyeDrop: () => void;
}

/** The eye dropper, where the browser has one, and the preset swatches.
 * Shows nothing when it has neither. */
export function PresetRow({ entries, onPick, onEyeDrop }: PresetRowProps) {
  const [hasEyeDropper] = useState(
    () => typeof window !== "undefined" && "EyeDropper" in window,
  );

  if (!hasEyeDropper && entries.length === 0) return null;

  return (
    <div className="flex items-center gap-1.5">
      {hasEyeDropper && (
        <button
          type="button"
          onClick={onEyeDrop}
          aria-label="Pick color from screen"
          data-slot="color-picker-eyedropper"
          className="flex h-5 w-5 shrink-0 cursor-pointer items-center justify-center rounded border bg-muted/40 text-muted-foreground transition hover:bg-muted hover:text-foreground"
        >
          <svg
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="h-3 w-3"
            aria-hidden="true"
          >
            <path d="m11.5 1.5 3 3-2 2-3-3z" />
            <path d="m9.5 3.5-7 7v3h3l7-7" />
          </svg>
        </button>
      )}
      <SwatchRow
        entries={entries}
        onPick={onPick}
        ariaLabelPrefix="preset"
        dataSlot="color-picker-presets"
      />
    </div>
  );
}
