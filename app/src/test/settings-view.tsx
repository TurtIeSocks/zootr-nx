/** The settings view's test kit: settings in the shapes the view takes,
 * and the view rendered over them with its stores set. */
import { render } from "@testing-library/react";
import { vi } from "vitest";
import { commands, type SettingDef, type Summary } from "@/bindings";
import { type FullConfig, full, type Settings } from "@/lib/config";
import { SettingsView } from "@/settings/settings-view";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { summary, toggleDef } from "@/test/fixtures";

// jsdom has none, and a number's slider measures its thumb with one.
globalThis.ResizeObserver = class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

export const toggle = (
  id: string,
  label: string,
  patch: Partial<SettingDef> = {},
) => toggleDef(id, { group: "General", label, ...patch });

export const choice = (
  id: string,
  label: string,
  options: string[],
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
      archipelago: { ap: "offered" },
    })),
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
  older = [],
  devTools = false,
  config = {},
}: {
  defs?: SettingDef[];
  settings?: Settings;
  section?: string;
  seed?: Summary | null;
  /** History's other seeds, newest first. */
  older?: Summary[];
  devTools?: boolean;
  /** The rest of the config: the panes' drafts. */
  config?: Parameters<typeof full>[0];
} = {}) {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  useConfig.setPath("schema", defs);
  useConfig.setPath(
    "config",
    full({ ...config, settings, dev_tools: devTools }),
  );
  useSeeds.setPath("status", { game: true, targets: [] });
  useSeeds.setPath("history", {
    installed: seed,
    entries: [...(seed ? [seed] : []), ...older],
  });
  useUi.setPath("section", section);
  render(<SettingsView />);
  return setConfig;
}

/** The settings last saved. */
export const saved = (setConfig: ReturnType<typeof show>) =>
  (setConfig.mock.lastCall?.[0] as FullConfig | undefined)?.settings;
