import {
  Backpack,
  CloudSun,
  Dog,
  Heart,
  PawPrint,
  Shirt,
  Sparkles,
  Sword,
  VenetianMask,
} from "lucide-react";
import { use, useCallback, useEffect, useRef, useState } from "react";
import {
  commands,
  type Group,
  type PaletteView,
  type Picked,
} from "@/bindings";
import { FolderTabs } from "@/components/folder-tabs";
import { PageHeader } from "@/components/page-header";
import { SavedSets } from "@/components/saved-sets";
import { call } from "@/lib/api";
import { setAll, setPick } from "@/lib/colors";
import { onMods } from "@/lib/mods";
import { useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { drawSeason, randomizeSeason } from "@/lib/season";
import { useSaveDraft } from "@/lib/use-save-config";
import { CatalogContext } from "@/routes/settings/colors/catalog-context";
import { CatalogProvider } from "@/routes/settings/colors/catalog-provider";
import { HudPreview } from "@/routes/settings/colors/hud-preview";
import { LightsRow } from "@/routes/settings/colors/lights-row";
import { Loading } from "@/routes/settings/colors/loading";
import { PaletteRow } from "@/routes/settings/colors/palette-row";
import { PreviewPanel } from "@/routes/settings/colors/preview-panel";
import { SeasonRow } from "@/routes/settings/colors/season-row";
import { SlotsPanel } from "@/routes/settings/colors/slots-panel";
import { PaneActions } from "@/routes/settings/shared/pane-actions";
import { useConfig } from "@/stores/config";
import { draftNow, saveDraft, useDraft } from "@/stores/draft";

const GROUPS: { id: Group; label: string; icon: typeof Shirt }[] = [
  { id: "link", label: "Link", icon: Shirt },
  { id: "gear", label: "Gear", icon: Sword },
  { id: "masks", label: "Masks", icon: VenetianMask },
  { id: "bags", label: "Bags", icon: Backpack },
  { id: "epona", label: "Epona", icon: PawPrint },
  { id: "dogs", label: "Dogs", icon: Dog },
  { id: "effects", label: "Effects", icon: Sparkles },
  { id: "world", label: "World", icon: CloudSun },
  { id: "hud", label: "HUD", icon: Heart },
];

/** How long a dragged color waits before it saves: the preview follows
 * at once, the config file only once the hand rests. */
const SAVE_AFTER_MS = 250;

/** The palettes a seed can recolor, each set to Vanilla, Random or a
 * color, with a live preview of the selected one. */
export function Colors() {
  return (
    <RequestProvider>
      <CatalogProvider>
        <PageHeader
          title="Colors"
          help="colors"
          description="Recolor Link, his gear, masks and bags, Epona, the dogs, Navi, sword slashes, the sky and the HUD, put the world in a season, and hang Christmas lights."
          actions={<Actions />}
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
        <Palettes />
      </CatalogProvider>
    </RequestProvider>
  );
}

/** The ids Randomize may change: every palette this
 * dump can paint. */
const paintable = (palettes: PaletteView[]) =>
  palettes.filter((p) => !p.problem).map((p) => p.id);

/** A color drawn now for each unlocked palette of `ids`. */
const draw = (ids: string[]) => {
  const { colors, color_locks } = draftNow();
  const unlocked = ids.filter((id) => !color_locks.includes(id));
  return call(commands.colorsDraw(unlocked, colors));
};

/** Randomize, the season with the palettes, and the page's resets. */
function Actions() {
  const run = useRun();
  const { palettes } = use(CatalogContext);

  const ids = paintable(palettes);
  // One request: a save nested in `run` would be dropped as already running.
  const randomize = (drawNow: boolean) =>
    run(async () => {
      const drawn = drawNow ? await draw(ids) : {};
      const colors = setAll(ids, (id) =>
        drawNow ? (drawn[id] ?? "random") : "random",
      );
      const season = randomizeSeason(drawNow ? drawSeason() : "random");
      await saveDraft((c) => ({ ...colors(c), ...season(c) }));
    });

  return (
    <PaneActions
      pane="colors"
      tip="Every unlocked palette and the season Random. Shift-click to draw them now, to see and tweak them"
      onRandomize={(e) => randomize(e.shiftKey)}
    />
  );
}

/** The palettes by group, and the preview beside them. */
function Palettes() {
  const art = useConfig((s) => s.config.game_assets);
  const game = useConfig((s) => s.config.game);

  const { palettes, loading, error } = use(CatalogContext);
  const colors = useDraft((s) => s.config.colors);

  const mods = useDraft((s) => s.config.overlays);
  const store = useSaveDraft();
  // The row's callbacks hold still, so a pick redraws its own row only.
  const saves = useRef(store);

  const [group, setGroup] = useState<Group>("link");
  const [selected, setSelected] = useState<string>();
  /** Colors the pickers hold that haven't saved yet, by palette. */
  const [live, setLive] = useState<Record<string, Picked>>({});

  /** The on mods: a change draws every preview again through them. */
  const modded = onMods(mods);

  saves.current = store;

  const timers = useRef<Record<string, number>>({});

  const shown = palettes.filter((p) => p.group === group);
  const current =
    shown.find((p) => p.id === selected) ?? (shown[0] as PaletteView);
  const saved = (p: PaletteView): Picked | null => {
    const pick = colors[p.id];
    return typeof pick === "object" ? pick : null;
  };
  const picked = (p: PaletteView): Picked | null => live[p.id] ?? saved(p);
  const previews = art && game !== null;
  const modeNote =
    colors[current?.id] === "random"
      ? `Random: drawn at build, shown ${modded ? "unpainted" : "in vanilla"}`
      : undefined;

  const pickLive = useCallback((id: string, picked: Picked) => {
    setLive((l) => ({ ...l, [id]: picked }));
    window.clearTimeout(timers.current[id]);
    timers.current[id] = window.setTimeout(
      () => void saves.current(setPick(id, picked)),
      SAVE_AFTER_MS,
    );
  }, []);

  const panel = (
    <div className="grid gap-4 p-4 lg:grid-cols-[minmax(0,1fr)_320px]">
      <ul className="flex flex-col divide-y divide-line">
        {group === "world" && <SeasonRow />}
        {group === "world" && <LightsRow />}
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
          {current.sheets === 0 && current.views.length === 0 ? (
            <SlotsPanel
              palette={current}
              picked={picked(current)}
              note={modeNote}
            />
          ) : previews && group === "hud" ? (
            <HudPreview key={modded} palettes={shown} picked={picked} />
          ) : previews ? (
            <PreviewPanel
              key={modded}
              palette={current}
              picked={picked(current)}
              saved={saved(current)}
              note={modeNote}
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

  // A saved draft (a loaded set, a reset) wins over a held color.
  // biome-ignore lint/correctness/useExhaustiveDependencies: clears whenever the saved draft changes
  useEffect(() => setLive({}), [colors]);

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
