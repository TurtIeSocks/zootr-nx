import { useEffect, useMemo } from "react";
import type { RunRow } from "@/bindings";
import { audioView, colorsView } from "@/features/generate/cosmetic-views";
import { OverviewDefaults } from "@/features/generate/overview-defaults";
import { OverviewSearch } from "@/features/generate/overview-search";
import { type ExtraView, Tiles } from "@/features/generate/tiles";
import { MOD_FIELDS } from "@/lib/app-fields";
import { count } from "@/lib/format";
import { modName } from "@/lib/mods";
import { savedAs } from "@/lib/plando";
import { useDraft } from "@/stores/draft";
import type { OverviewPlace } from "@/stores/moments-play";
import { useShell } from "@/stores/shell";

/** Props for {@link BuildOverview}. */
interface BuildOverviewProps {
  row: RunRow;
  /** Where it's drawn, which keeps its search apart. */
  spot: OverviewPlace;
}

/** What the run builds with, or built with once it started: a tile per
 * settings group, then Plando, Mods and the cosmetics. Unstarted, a tile
 * opens its page, and once there's a seed its chips mark what changed
 * since. Started, nothing can change, so the tiles open in place and can
 * be searched. */
export function BuildOverview({ row, spot }: BuildOverviewProps) {
  const started = row.state === "started";

  // The search and the switch start over as the overview goes.
  useEffect(
    () => () => useShell.setPath(`play.generate.overview.${spot}`, undefined),
    [spot],
  );

  return (
    <div className="flex flex-col gap-2.5">
      {started && (
        <div className="flex items-center gap-3">
          <OverviewSearch spot={spot} />
          <OverviewDefaults spot={spot} />
        </div>
      )}
      <DraftTiles row={row} spot={spot} />
    </div>
  );
}

/** Props for {@link DraftTiles}. */
interface DraftTilesProps {
  row: RunRow;
  spot: OverviewPlace;
}

/** The tiles of the run's draft: {@link Tiles} stays a plain view, and this
 * is the one place that reads the draft, so a settings change redraws the
 * tiles and not the search above them. Each extra's tile is worked out once
 * per change of what it reads. */
function DraftTiles({ row, spot }: DraftTilesProps) {
  const defaults = useShell(
    (s) => s.play?.generate?.overview?.[spot]?.defaults ?? false,
  );
  const query = useShell(
    (s) => s.play?.generate?.overview?.[spot]?.query ?? "",
  );

  const settings = useDraft((s) => s.config.settings);
  const place = useDraft((s) => s.config.place);
  const name = useDraft((s) => savedAs(s.config));
  const mods = useDraft((s) => s.config.overlays);
  const noTab = useDraft((s) => s.config.no_randomizer_tab);
  const colors = useDraft((s) => s.config.colors);
  const season = useDraft((s) => s.config.season);
  const lights = useDraft((s) => s.config.christmas_lights);
  const audio = useDraft((s) => s.config.audio);

  const started = row.state === "started";

  const plando = useMemo(
    () => plandoView(Object.keys(place).length, name),
    [place, name],
  );
  const modTile = useMemo(() => modsView(mods, noTab), [mods, noTab]);
  const colorTile = useMemo(
    () => colorsView(colors, season, lights),
    [colors, season, lights],
  );
  const audioTile = useMemo(() => audioView(audio), [audio]);

  return (
    <Tiles
      settings={settings}
      base={started ? null : (row.seed?.settings ?? null)}
      plando={plando}
      mods={modTile}
      colors={colorTile}
      audio={audioTile}
      expanded={started}
      defaults={defaults}
      query={query}
    />
  );
}

/** The plando's tile: its saved name and how many checks it pins. Null
 * when it pins none. */
const plandoView = (pins: number, name: string | null): ExtraView | null =>
  pins === 0
    ? null
    : {
        meta: `${pins} pinned`,
        chips: [...(name ? [name] : []), `${count(pins, "check")} pinned`],
      };

/** The mods' tile: the mods that are on, and whether the in-game Randomizer
 * tab is. */
const modsView = (
  mods: { path: string; on: boolean }[],
  noTab: boolean,
): ExtraView => {
  const on = mods.filter((m) => m.on);
  return {
    meta: on.length > 0 ? `${on.length} on` : "None",
    chips: [
      ...on.map((m) => modName(m.path)),
      `${MOD_FIELDS.randomizerTab.label}: ${noTab ? "off" : "on"}`,
    ],
  };
};
