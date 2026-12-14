"use client";

import { use, useEffect, useRef, useState } from "react";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { AlphaStrip } from "./alpha-strip";
import { MAX_RECENTS } from "./color-picker.constants";
import {
  formatColor,
  formatHex,
  parseColor,
  parseHex,
  pickFromScreen,
  presetEntries,
  pushRecent,
  resolveCssColor,
  srgbToOklch,
} from "./color-picker.helpers";
import { SetRecentsContext } from "./color-picker.recents";
import type { ColorMode, ColorPickerProps, Oklch } from "./color-picker.types";
import { HueStrip } from "./hue-strip";
import { LcPad } from "./lc-pad";
import { ModeButtonGroup } from "./mode-button-group";
import { PresetRow } from "./preset-row";
import { RecentSwatches } from "./recent-swatches";
import { Recents } from "./recents";

export function ColorPicker<TMode extends ColorMode | undefined>({
  history,
  defaultHistory,
  onHistoryChange,
  ...props
}: ColorPickerProps<TMode>) {
  // History is held as string[]; every ColorValue<TMode> member is a string,
  // so the single boundary cast below is sound.
  return (
    <Recents
      history={history}
      defaultHistory={defaultHistory}
      onHistoryChange={
        onHistoryChange as ((next: readonly string[]) => void) | undefined
      }
    >
      <PickerBody {...props} />
    </Recents>
  );
}

/** The picker: its trigger and the popover of controls. Reads the recents
 * around it, to commit a color on close. */
function PickerBody<TMode extends ColorMode | undefined>({
  value,
  onChange,
  mode: modeProp,
  native = false,
  className,
  "aria-label": ariaLabel = "Pick a color",
  presets,
  alpha = true,
}: Omit<
  ColorPickerProps<TMode>,
  "history" | "defaultHistory" | "onHistoryChange"
>) {
  const lastEmittedRef = useRef<string | null>(null);
  const probeRef = useRef<HTMLSpanElement>(null);
  const pendingRef = useRef<string | null>(null);
  const setRecents = use(SetRecentsContext);

  const [open, setOpen] = useState(false);

  const parsedFromValue = parseColor(value);

  // Internal canonical oklch is the source of truth for the L×C pad / sliders.
  // We do NOT derive marker position from each re-parse of `value`, because
  // round-tripping through sRGB-bound modes (hex/rgb/hsl/hwb) gamut-clamps the
  // oklch — the marker would refuse to follow the cursor into out-of-sRGB area.
  // Instead: track internal oklch + the user's mode selection, and only resync
  // from `value` when it changes from outside (not from our own emit).
  // biome-ignore lint/plugin/subscriptionLands: kept here, not in the popover's controls, which unmount on close: reopening would re-parse `value` and lose the out-of-sRGB oklch the pad holds (emit also reads it)
  const [internal, setInternal] = useState<Oklch>(
    () => parsedFromValue?.oklch ?? { l: 0, c: 0, h: 0, a: 1 },
  );
  // biome-ignore lint/plugin/subscriptionLands: kept here for the same reason as `internal`: the popover's controls unmount on close, and emit reads it
  const [internalMode, setInternalMode] = useState<ColorMode>(
    () => modeProp ?? parsedFromValue?.mode ?? "oklch",
  );

  useEffect(() => {
    if (value === lastEmittedRef.current) return;
    const parsed = parseColor(value);
    if (parsed) {
      setInternal(parsed.oklch);
      if (modeProp == null) setInternalMode(parsed.mode);
    }
  }, [value, modeProp]);

  if (native) {
    const hex = parsedFromValue
      ? formatHex(parsedFromValue.oklch, false)
      : "#000000";
    return (
      <span
        className={cn(
          "relative inline-block h-5 w-5 shrink-0 cursor-pointer rounded border outline-hidden focus-within:ring-2 focus-within:ring-ring",
          className,
        )}
        style={{ backgroundColor: value }}
      >
        <input
          type="color"
          value={hex}
          onChange={(event) => {
            const next = parseHex(event.target.value);
            if (!next) return;
            const oklch = srgbToOklch(next.r, next.g, next.b, next.a);
            const formatted = formatColor(oklch, modeProp ?? "hex");
            lastEmittedRef.current = formatted;
            onChange(formatted as Parameters<typeof onChange>[0]);
          }}
          aria-label={ariaLabel}
          data-slot="color-picker-native"
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        />
      </span>
    );
  }

  if (!parsedFromValue) {
    return (
      <span
        aria-hidden="true"
        className={cn("inline-block h-5 w-5 rounded border", className)}
        style={{ backgroundColor: value }}
        data-slot="color-picker-fallback"
      />
    );
  }

  const activeMode: ColorMode = modeProp ?? internalMode;
  const showModeGroup = modeProp == null;

  const emit = (next: Oklch, mode: ColorMode = activeMode) => {
    setInternal(next);
    if (modeProp == null && mode !== internalMode) setInternalMode(mode);
    const formatted = formatColor(next, mode);
    lastEmittedRef.current = formatted;
    pendingRef.current = formatted;
    onChange(formatted as Parameters<typeof onChange>[0]);
  };

  const commitRecent = (formatted: string) => {
    setRecents((prev) => pushRecent(prev, formatted, MAX_RECENTS));
  };

  const handleOpenChange = (next: boolean) => {
    setOpen(next);
    if (next) {
      pendingRef.current = null; // start a fresh session
      return;
    }
    if (pendingRef.current) {
      commitRecent(pendingRef.current);
      pendingRef.current = null;
    }
  };

  const handlePickString = (raw: string) => {
    const result = resolveCssColor(raw, probeRef.current);
    if (result) emit(result.oklch);
  };

  const entries = presetEntries(presets);

  const handleEyeDropper = () => pickFromScreen(emit);

  return (
    <Popover open={open} onOpenChange={handleOpenChange}>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={ariaLabel}
          className={cn(
            "shrink-0 cursor-pointer rounded outline-hidden focus-visible:ring-2 focus-visible:ring-ring",
            className,
          )}
          data-slot="color-picker-trigger"
        >
          <span
            aria-hidden="true"
            className="block h-5 w-5 rounded border"
            style={{ backgroundColor: value }}
          />
        </button>
      </PopoverTrigger>
      <PopoverContent
        className="w-fit min-w-65 p-3"
        align="start"
        data-slot="color-picker"
      >
        <div className="flex flex-col gap-3">
          {showModeGroup && (
            <ModeButtonGroup
              mode={activeMode}
              onChange={(next) => emit(internal, next)}
            />
          )}
          <PresetRow
            entries={entries}
            onPick={handlePickString}
            onEyeDrop={handleEyeDropper}
          />
          <RecentSwatches onPick={handlePickString} />
          <LcPad
            l={internal.l}
            c={internal.c}
            h={internal.h}
            onChange={(l, c) => emit({ ...internal, l, c })}
          />
          <HueStrip h={internal.h} onChange={(h) => emit({ ...internal, h })} />
          {alpha && (
            <AlphaStrip
              a={internal.a}
              l={internal.l}
              c={internal.c}
              h={internal.h}
              onChange={(a) => emit({ ...internal, a })}
            />
          )}
          <span
            ref={probeRef}
            aria-hidden="true"
            style={{
              position: "absolute",
              height: 0,
              width: 0,
              overflow: "hidden",
            }}
          />
        </div>
      </PopoverContent>
    </Popover>
  );
}
