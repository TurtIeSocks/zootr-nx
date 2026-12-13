import { render } from "@testing-library/react";
import { vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { full } from "@/lib/config";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { PlayView } from "@/routes/play/play-view";
import { useConfig } from "@/stores/config";
import { type FullDraft, fullDraft, useRunDrafts } from "@/stores/draft";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { toggleDef } from "@/test/fixtures";

/** The target every run plays on. */
export const TARGET = { name: "Emu", app: "/a.app", mod_dir: "/m" };

/** What `show` sets up besides the run. */
interface Show {
  /** The run's draft. */
  draft?: Partial<FullDraft>;
  /** The rest of the config: the saved sets, the favorites. */
  config?: Parameters<typeof full>[0];
  devTools?: boolean;
}

/** Opens `row` on Play, with one toggle `x` in the schema and `draft` its
 * draft. The backend writes are spied on and answered. */
export function showRun(
  row: RunRow,
  { draft, config, devTools = false }: Show = {},
) {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  const saveDraft = vi
    .spyOn(commands, "runSaveDraft")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  // What an action's refresh reads back.
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  useConfig.setPath("schema", [toggleDef("x", { label: "X" })]);
  useConfig.setPath(
    "config",
    full({ targets: [TARGET], dev_tools: devTools, ...config }),
  );
  useSeeds.setPath("status", { game: true, targets: [] });
  useRunDrafts.setState({ drafts: { [row.run.id]: fullDraft(draft) } });
  useRuns.setState({ rows: [row], loaded: true });
  useRoute.setState({ ...ROUTE, tab: "Play", run: row.run.id });
  const view = render(
    <ScopeContext.Provider value={scopeOf(row.run.id)}>
      <PlayView />
    </ScopeContext.Provider>,
  );
  return { ...view, setConfig, saveDraft };
}
