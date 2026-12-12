import {
  Heart,
  Lock,
  LockOpen,
  RotateCcw,
  Shirt,
  Sparkles,
  SplitSquareHorizontal,
  Sword,
} from "lucide-react";
import { memo, useCallback, useEffect, useRef, useState } from "react";
import {
  commands,
  type Group,
  type PaletteView,
  type Picked,
} from "@/bindings";
import { FolderTabs } from "@/components/folder-tabs";
import { SavedSets } from "@/components/saved-sets";
import { Tip } from "@/components/tip";
import { TipButton } from "@/components/tip-button";
import { Button } from "@/components/ui/button";
import { ColorPicker } from "@/components/ui/color-picker";
import { Segmented } from "@/components/ui/segmented";
import { call, message } from "@/lib/api";
import { palettes as kept, readPalettes, usePaletteKey } from "@/lib/catalogs";
import {
  type Mode,
  modeOf,
  PRESETS,
  setAll,
  setPick,
  swatchOf,
  toggleLock,
  withSlot,
} from "@/lib/colors";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { onMods } from "@/settings/mods";
import { PaneActions } from "@/settings/reset-button";
import { useSaveDraft } from "@/settings/use-save-config";
import { PageHeader } from "@/shell/page-header";
import { useConfig } from "@/stores/config";
import { saveDraft, useDraft } from "@/stores/draft";
import { HudPreview } from "./hud-preview";
import { Loading } from "./loading";
import { PreviewPanel } from "./preview-panel";

const GROUPS: { id: Group; label: string; icon: typeof Shirt }[] = [
  { id: "link", label: "Link", icon: Shirt },
  { id: "gear", label: "Gear", icon: Sword },
  { id: "effects", label: "Effects", icon: Sparkles },
  { id: "hud", label: "HUD", icon: Heart },
];

/** A palette's three-way switch. */
const MODES: { id: Mode; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "random", label: "Random" },
  { id: "color", label: "Color" },
];

const SWATCHES = PRESETS.map(([, hex]) => hex);

/** How long a dragged color waits before it saves: the preview follows
 * at once, the config file only once the hand rests. */
const SAVE_AFTER_MS = 250;

/** The palettes a seed can recolor, each set to Vanilla, Random or a
 * color, with a live preview of the selected one. */
export function ColorsPane() {
  const catalog = useCatalog();
  return (
    <RequestProvider>
      <PageHeader
        title="Colors"
        help="colors"
        description="Recolor Link, his gear, Navi and the HUD."
        actions={<Actions palettes={catalog.palettes} />}
      />
      <SavedSets
        kind="colors"
        id="colors-saved"
        words={{
          label: "Saved Color Sets",
          hint: "Picking one loads its colors below, replacing them. Save keeps the colors below under the name, replacing a set with that name",
          noun: "color set",
          unit: "color",
          empty: "Every palette is vanilla",
          unsaved: "Not saved. The next seed still gets these colors",
        }}
      />
      <Palettes {...catalog} />
    </RequestProvider>
  );
}

/** Every palette, and why the catalog couldn't be read. */
function useCatalog() {
  const key = usePaletteKey();
  const [palettes, setPalettes] = useState(() => kept.get(key));
  const [error, setError] = useState<string>();
  useEffect(() => {
    const read = kept.get(key);
    setPalettes(read);
    if (read) return;
    let live = true;
    readPalettes(key)
      .then((p) => live && setPalettes(p))
      .catch((e) => live && setError(message(e)));
    return () => {
      live = false;
    };
  }, [key]);
  return { palettes: palettes ?? [], loading: !palettes && !error, error };
}

/** A file's name, without its folders. */
const fileName = (path: string) => path.split("/").at(-1) ?? path;

/** The ids Randomize may change: every palette this
 * dump can paint. */
const paintable = (palettes: PaletteView[]) =>
  palettes.filter((p) => !p.problem).map((p) => p.id);

/** Randomize, and the page's resets. */
function Actions({ palettes }: { palettes: PaletteView[] }) {
  const { run } = useRequest();
  const ids = paintable(palettes);
  // One request: a save nested in `run` would be dropped as already running.
  const randomize = (drawNow: boolean) =>
    run(async () => {
      const drawn = drawNow ? await call(commands.colorsDraw(ids)) : {};
      await saveDraft(
        setAll(ids, (id) =>
          drawNow ? { hex: drawn[id] ?? "#808080" } : "random",
        ),
      );
    });
  return (
    <PaneActions
      pane="colors"
      tip="Every unlocked palette Random. Shift-click to draw the colors now, to see and tweak them"
      onRandomize={(e) => randomize(e.shiftKey)}
    />
  );
}

/** The palettes by group, and the preview beside them. */
function Palettes({ palettes, loading, error }: ReturnType<typeof useCatalog>) {
  const colors = useDraft((s) => s.config.colors);
  const [art] = useConfig.usePath("config.game_assets");
  const [game] = useConfig.usePath("config.game");
  const mods = useDraft((s) => s.config.overlays);
  /** The on mods: a change draws every preview again through them. */
  const modded = onMods(mods);
  const [group, setGroup] = useState<Group>("link");
  const [selected, setSelected] = useState<string>();
  /** Colors the pickers hold that haven't saved yet, by palette. */
  const [live, setLive] = useState<Record<string, Picked>>({});
  const store = useSaveDraft();
  // The row's callbacks hold still, so a pick redraws its own row only.
  const saves = useRef(store);
  saves.current = store;
  const timers = useRef<Record<string, number>>({});

  // A saved draft (a loaded set, a reset) wins over a held color.
  // biome-ignore lint/correctness/useExhaustiveDependencies: clears whenever the saved draft changes
  useEffect(() => setLive({}), [colors]);

  const pickLive = useCallback((id: string, picked: Picked) => {
    setLive((l) => ({ ...l, [id]: picked }));
    window.clearTimeout(timers.current[id]);
    timers.current[id] = window.setTimeout(
      () => void saves.current(setPick(id, picked)),
      SAVE_AFTER_MS,
    );
  }, []);

  const shown = palettes.filter((p) => p.group === group);
  const current =
    shown.find((p) => p.id === selected) ?? (shown[0] as PaletteView);
  const saved = (p: PaletteView): Picked | null => {
    const pick = colors[p.id];
    return typeof pick === "object" ? pick : null;
  };
  const picked = (p: PaletteView): Picked | null => live[p.id] ?? saved(p);
  const previews = art && game !== null;

  const panel = (
    <div className="grid gap-4 p-4 lg:grid-cols-[minmax(0,1fr)_320px]">
      <ul className="flex flex-col divide-y divide-line">
        {shown.map((p) => (
          <PaletteRow
            key={p.id}
            palette={p}
            live={live[p.id]}
            selected={p.id === current?.id}
            onSelect={setSelected}
            onLive={pickLive}
          />
        ))}
      </ul>
      {current && (
        <div className="lg:sticky lg:top-4 lg:self-start">
          {previews && group === "hud" ? (
            <HudPreview key={modded} palettes={shown} picked={picked} />
          ) : previews ? (
            <PreviewPanel
              key={modded}
              palette={current}
              picked={picked(current)}
              saved={saved(current)}
              note={
                colors[current.id] === "random"
                  ? `Random: drawn at build, shown ${modded ? "unpainted" : "in vanilla"}`
                  : undefined
              }
            />
          ) : (
            <p className="rounded-md border border-line border-dashed p-4 text-ink-muted text-sm">
              Turn on game assets in Settings to preview each palette on its
              game texture.
            </p>
          )}
        </div>
      )}
    </div>
  );

  if (error) return <p className="text-danger text-sm">{error}</p>;
  if (loading)
    return (
      <div className="relative h-48">
        <Loading label="Reading the palettes from the game" />
      </div>
    );
  return (
    <FolderTabs
      label="Palette groups"
      value={group}
      onValueChange={setGroup}
      tabs={GROUPS.map((g) => ({ ...g, panel }))}
    />
  );
}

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
 * each. Hovering or focusing it shows it in the preview. */
const PaletteRow = memo(function PaletteRow({
  palette,
  live,
  selected,
  onSelect,
  onLive,
}: PaletteRowProps) {
  const store = useSaveDraft();
  const pick = useDraft((s) => s.config.colors[palette.id]);
  const { busy, run } = useRequest();
  const locked = useConfig((s) => s.config.color_locks.includes(palette.id));
  const mode = live ? "color" : modeOf(pick);
  const picked: Picked =
    live ??
    (typeof pick === "object" ? pick : { hex: swatchOf(palette, pick) });
  const split = !!picked.split?.length;
  const off = busy || !!palette.problem;
  const setMode = (m: Mode) =>
    store(setPick(palette.id, m === "color" ? { hex: picked.hex } : m));
  // Split starts from where the slots stood, following the first.
  const toggleSplit = () =>
    run(async () => {
      const slots = split
        ? []
        : (await call(commands.colorsFollow(palette.id, picked.hex))).slice(1);
      await saveDraft(setPick(palette.id, { hex: picked.hex, split: slots }));
    });
  const slots = split ? [picked.hex, ...(picked.split ?? [])] : [picked.hex];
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
        <TipButton
          label={`Reset ${palette.label}`}
          tip="Back to vanilla"
          size="icon"
          variant="ghost"
          disabled={off || mode === "vanilla"}
          onClick={() => store(setPick(palette.id, "vanilla"))}
        >
          <RotateCcw />
        </TipButton>
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <Segmented
          options={MODES}
          value={mode}
          onValueChange={setMode}
          disabled={off}
          aria-label={`${palette.label}: vanilla, random or a color`}
        />
        {mode === "random" ? (
          <span className="text-ink-muted text-xs">Drawn at build</span>
        ) : (
          slots.map((hex, i) => (
            <Swatch
              // biome-ignore lint/suspicious/noArrayIndexKey: slots are numbered
              key={i}
              hex={hex}
              name={split ? palette.names[i] : undefined}
              label={`${palette.label} ${split ? palette.names[i] : "color"}`}
              onChange={(h) => onLive(palette.id, withSlot(picked, i, h))}
            />
          ))
        )}
        {palette.names.length > 1 && mode === "color" && (
          <Tip
            tip={
              split
                ? "One color, the rest following it"
                : `A color for each: ${palette.names.join(", ")}`
            }
          >
            <Button
              size="sm"
              variant="ghost"
              aria-pressed={split}
              disabled={off}
              onClick={toggleSplit}
            >
              <SplitSquareHorizontal />
              Split
            </Button>
          </Tip>
        )}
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

/** Props for {@link Swatch}. */
interface SwatchProps {
  hex: string;
  /** The slot's name, shown over it when the palette is split. */
  name?: string;
  label: string;
  onChange: (hex: string) => void;
}

/** One color: the picker with its presets and recent colors, and its
 * code. */
function Swatch({ hex, name, label, onChange }: SwatchProps) {
  const store = useSaveDraft();
  const [recents] = useConfig.usePath("config.color_recents");
  return (
    <div className="flex flex-col gap-0.5">
      {name && <span className="text-ink-muted text-xs">{name}</span>}
      <div className="flex w-32 items-center gap-2">
        <ColorPicker
          mode="hex"
          alpha={false}
          value={hex}
          onChange={onChange}
          presets={SWATCHES}
          history={recents as `#${string}`[]}
          onHistoryChange={(h) => store({ color_recents: h })}
          aria-label={label}
        />
        <code className="text-ink-muted text-xs">{hex}</code>
      </div>
    </div>
  );
}
