import { Lock, LockOpen, RotateCcw, SplitSquareHorizontal } from "lucide-react";
import { memo } from "react";
import { commands, type PaletteView, type Picked } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Segmented } from "@/components/ui/segmented";
import { call } from "@/lib/api";
import {
  type Mode,
  modeOf,
  setPick,
  swatchOf,
  toggleLock,
  withSlot,
} from "@/lib/colors";
import { useRequest } from "@/lib/request";
import { useSaveDraft } from "@/lib/use-save-config";
import { cn } from "@/lib/utils";
import { Swatch } from "@/routes/settings/colors/swatch";
import { useConfig } from "@/stores/config";
import { saveDraft, useDraft } from "@/stores/draft";

/** A palette's three-way switch. */
const MODES: { id: Mode; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "random", label: "Random" },
  { id: "color", label: "Color" },
];

/** A file's name, without its folders. */
const fileName = (path: string) => path.split("/").at(-1) ?? path;

/** Props for {@link PaletteRow}. */
interface PaletteRowProps {
  palette: PaletteView;
  /** The colors the pickers hold before they save. */
  live?: Picked;
  selected: boolean;
  /** Both callbacks hold still: the row is memoized on them. */
  onSelect: (id: string) => void;
  onLive: (id: string, picked: Picked) => void;
}

/** One palette: its name, Vanilla, Random or a color, the picker, its
 * lock and reset. A palette with several slots can Split them, a picker
 * each. Hovering or focusing it shows it in the preview. Each part reads
 * the palette's pick itself. */
export const PaletteRow = memo(function PaletteRow({
  palette,
  live,
  selected,
  onSelect,
  onLive,
}: PaletteRowProps) {
  return (
    <li
      onMouseEnter={() => onSelect(palette.id)}
      onFocusCapture={() => onSelect(palette.id)}
      className={cn(
        "flex flex-col gap-2 rounded-md px-3 py-2.5 transition-colors",
        selected && "bg-surface-hover",
        palette.problem && "opacity-60",
      )}
    >
      <div className="flex items-center gap-1">
        <span className="flex-1 font-medium text-sm">{palette.label}</span>
        <LockPalette palette={palette} />
        <ResetPalette palette={palette} live={live} />
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <ModeSwitch palette={palette} live={live} />
        <Swatches palette={palette} live={live} onLive={onLive} />
        <SplitButton palette={palette} live={live} />
      </div>
      {palette.problem && (
        <p className="w-full text-danger text-xs">
          This dump can't be painted here: {palette.problem}
        </p>
      )}
      {palette.unpainted.length > 0 && (
        <p className="w-full text-ink-muted text-xs">
          Seeds leave {palette.unpainted.map(fileName).join(", ")} as your mod
          has it: its version can't take the color.
        </p>
      )}
    </li>
  );
});

/** Props for the parts of a row that read its pick. */
interface PartProps {
  palette: PaletteView;
  live?: Picked;
}

/** The palette's color as the row shows it: the one held, else the saved
 * one, else its vanilla's. */
const pickedOf = (
  palette: PaletteView,
  pick: ReturnType<typeof usePick>,
  live?: Picked,
): Picked =>
  live ?? (typeof pick === "object" ? pick : { hex: swatchOf(palette, pick) });

/** The palette's saved pick. */
const usePick = (id: string) => useDraft((s) => s.config.colors[id]);

/** Locks the palette against Randomize and Reset. Subscribes to the lock
 * and the request. */
function LockPalette({ palette }: Pick<PartProps, "palette">) {
  const locked = useConfig((s) => s.config.color_locks.includes(palette.id));

  const store = useSaveDraft();
  const { busy } = useRequest();

  return (
    <TipButton
      label={`Lock ${palette.label}`}
      tip={locked ? "Unlock" : "Lock against Randomize and Reset"}
      size="icon"
      variant="ghost"
      pressed={locked}
      disabled={busy}
      onClick={() => store(toggleLock(palette.id))}
    >
      {locked ? <Lock /> : <LockOpen className="text-ink-faint" />}
    </TipButton>
  );
}

/** Puts the palette back to vanilla. Subscribes to its pick and the
 * request. */
function ResetPalette({ palette, live }: PartProps) {
  const store = useSaveDraft();
  const { busy } = useRequest();
  const pick = usePick(palette.id);

  const mode = live ? "color" : modeOf(pick);

  return (
    <TipButton
      label={`Reset ${palette.label}`}
      tip="Back to vanilla"
      size="icon"
      variant="ghost"
      disabled={busy || !!palette.problem || mode === "vanilla"}
      onClick={() => store(setPick(palette.id, "vanilla"))}
    >
      <RotateCcw />
    </TipButton>
  );
}

/** Vanilla, Random or a color. Subscribes to the palette's pick and the
 * request. */
function ModeSwitch({ palette, live }: PartProps) {
  const store = useSaveDraft();
  const { busy } = useRequest();
  const pick = usePick(palette.id);

  const mode = live ? "color" : modeOf(pick);

  return (
    <Segmented
      options={MODES}
      value={mode}
      onValueChange={(m: Mode) =>
        store(
          setPick(
            palette.id,
            m === "color" ? { hex: pickedOf(palette, pick, live).hex } : m,
          ),
        )
      }
      disabled={busy || !!palette.problem}
      aria-label={`${palette.label}: vanilla, random or a color`}
    />
  );
}

/** The pickers, one for each color the palette holds, or a note that the
 * colors are drawn at build. Subscribes to the palette's pick. */
function Swatches({
  palette,
  live,
  onLive,
}: PartProps & { onLive: PaletteRowProps["onLive"] }) {
  const pick = usePick(palette.id);

  if (!live && modeOf(pick) === "random")
    return <span className="text-ink-muted text-xs">Drawn at build</span>;

  const picked = pickedOf(palette, pick, live);
  const split = !!picked.split?.length;
  const slots = split ? [picked.hex, ...(picked.split ?? [])] : [picked.hex];

  return slots.map((hex, i) => (
    <Swatch
      // biome-ignore lint/suspicious/noArrayIndexKey: slots are numbered
      key={i}
      hex={hex}
      name={split ? palette.names[i] : undefined}
      label={`${palette.label} ${split ? palette.names[i] : "color"}`}
      onChange={(h) => onLive(palette.id, withSlot(picked, i, h))}
    />
  ));
}

/** Splits a color into one for each of the palette's slots, or joins them
 * again, while its mode is a color. Subscribes to the palette's pick and
 * the request. */
function SplitButton({ palette, live }: PartProps) {
  const { busy, run } = useRequest();
  const pick = usePick(palette.id);

  const picked = pickedOf(palette, pick, live);
  const split = !!picked.split?.length;
  // Split starts from where the slots stood, following the first.
  const toggleSplit = () =>
    run(async () => {
      const slots = split
        ? []
        : (await call(commands.colorsFollow(palette.id, picked.hex))).slice(1);
      await saveDraft(setPick(palette.id, { hex: picked.hex, split: slots }));
    });

  if (palette.names.length <= 1 || (live ? "color" : modeOf(pick)) !== "color")
    return null;

  return (
    <Tip
      tip={
        split
          ? "One color, the rest following it"
          : `A color for each: ${palette.names.join(", ")}`
      }
    >
      <GhostButton
        aria-pressed={split}
        disabled={busy || !!palette.problem}
        onClick={toggleSplit}
      >
        <SplitSquareHorizontal />
        Split
      </GhostButton>
    </Tip>
  );
}
