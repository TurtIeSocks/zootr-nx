/** The settings view's test kit: settings in the shapes the view takes,
 * and the view rendered over them with its stores set. */
import { render } from "@testing-library/react";
import { type Mock, vi } from "vitest";
import {
  commands,
  type Playthrough,
  type RunRow,
  type SettingDef,
  type Summary,
} from "@/bindings";
import { type FullConfig, full, type Settings } from "@/lib/config";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { Settings as SettingsRoute } from "@/routes/settings/settings";
import { useConfig } from "@/stores/config";
import { fullDraft, useRunDrafts } from "@/stores/draft";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary, toggleDef } from "@/test/fixtures";

export const toggle = (
  id: string,
  label: string,
  patch: Partial<SettingDef> = {},
) => toggleDef(id, { group: "General", label, ...patch });

export const choice = (
  id: string,
  label: string,
  options: string[],
  off?: string,
): SettingDef => ({
  ...toggle(id, label),
  kind: {
    type: "choice",
    default: options[0]?.toLowerCase() ?? "",
    options: options.map((o) => ({
      id: o.toLowerCase(),
      label: o,
      forces: [],
      starts: [],
      requires: [],
      archipelago: { ap: "offered" },
    })),
    off: off?.toLowerCase() ?? null,
  },
});

export const schema: SettingDef[] = [
  toggle("open-forest", "Open forest", { description: "Mido moves" }),
  toggle("skip-intro", "Skip the intro", {
    kind: { type: "toggle", default: true },
  }),
  choice("chest-size", "Chest size", ["Vanilla", "All small"]),
  choice("hints", "Gossip stones", ["None", "Way", "Items", "Junk", "All"]),
  toggle("menus", "Menus open", { description: "Untested. Pop-ups go" }),
  toggle("elsewhere", "Not in this group", { group: "Cutscenes" }),
];

export const installed = (settings: Settings) =>
  summary({ settings, chests: 1 });

export function show({
  defs = schema,
  settings = {},
  section = "General",
  seed = null,
  state = "ready",
  run = {},
  older = [],
  devTools = false,
  config = {},
}: {
  defs?: SettingDef[];
  settings?: Settings;
  section?: string;
  /** The seed of the run the page is in: with none the page is Global's,
   * the defaults for new runs. */
  seed?: Summary | null;
  /** Where the run stands, with a seed. */
  state?: RunRow["state"];
  /** The run's own fields, such as its name and when it started. */
  run?: Partial<Playthrough>;
  /** History's other seeds, newest first. */
  older?: Summary[];
  devTools?: boolean;
  /** The rest of the config: the panes' drafts. */
  config?: Parameters<typeof full>[0];
} = {}): Mock<typeof commands.setConfig> {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  // What a draft change saved, whether the config or the run's draft.
  const onChange = vi.fn<(saved: unknown) => unknown>();
  const row = seed ? runRow(run, { state, seed }) : undefined;
  if (row) {
    vi.spyOn(commands, "runSaveDraft").mockImplementation(async (_, d) => {
      onChange(d);
      return { status: "ok", data: null };
    });
    useRuns.setState({ rows: [row], loaded: true });
    useRunDrafts.setState({
      drafts: {
        [row.run.id]: fullDraft({
          settings,
          ...(config.place && { place: config.place }),
          ...(config.colors && { colors: config.colors }),
          ...(config.audio && { audio: config.audio }),
          ...(config.overlays && { overlays: config.overlays }),
          ...(config.no_randomizer_tab !== undefined && {
            no_randomizer_tab: config.no_randomizer_tab,
          }),
        }),
      },
    });
    useRoute.setPath("run", row.run.id);
  }
  useConfig.setPath("schema", defs);
  useConfig.setPath(
    "config",
    full({ ...config, settings, dev_tools: devTools }),
  );
  useSeeds.setPath("status", { game: true, targets: [] });
  useSeeds.setPath("history", {
    ap_refresh: false,
    installed: seed,
    entries: [...(seed ? [seed] : []), ...older],
  });
  useRoute.setPath("section", section);
  render(
    <ScopeContext.Provider value={scopeOf(row?.run.id ?? null)}>
      <SettingsRoute />
    </ScopeContext.Provider>,
  );
  return row ? (onChange as unknown as typeof setConfig) : setConfig;
}

/** The settings last saved. */
export const saved = (onChange: ReturnType<typeof show>) =>
  (onChange.mock.lastCall?.[0] as FullConfig | undefined)?.settings;
