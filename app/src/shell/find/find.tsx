import { useCallback, useMemo, useState } from "react";
import { Palette } from "@/components/palette/palette";
import type { PaletteGroup } from "@/components/palette/palette.types";
import { usePaletteKey } from "@/components/palette/use-palette-key";
import { generateTyped } from "@/features/generate";
import { playBlocked } from "@/lib/config";
import { toggleMapDev } from "@/lib/map/dev-mode";
import {
  actions,
  checks,
  GROUPS,
  type Hit,
  pages,
  recents,
  search,
  settings,
} from "@/shell/find/sources";
import { useMode } from "@/shell/hooks";
import { useChecks } from "@/stores/checks";
import { useConfig, useDevTools } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { launchRun } from "@/stores/run-play";
import { useRunRow } from "@/stores/runs";
import {
  stale,
  stopGenerate,
  useBuild,
  useSeeds,
  useTargetRunning,
} from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { nextTheme, remember, useUi } from "@/stores/ui";
import { type Checked, checkNow } from "@/stores/update";

/** How many recent picks it keeps. */
const RECENT = 5;
/** The most results each group shows. */
const PER_GROUP = 5;

/** The recent picks list first, before anything is typed. */
const ALL_GROUPS = [{ id: "recent", title: "Recent" }, ...GROUPS];

/** What a check you asked for found, in words. */
const CHECKED: Record<Checked, string> = {
  newer: "A newer release is out: the sidebar has it",
  current: "Up to date",
  failed: "Couldn't check",
};

/** The pages, kept until the groups, dev tools or an install change. */
function usePageHits(): Hit[] {
  const groups = useConfig((s) => s.groups);

  const devTools = useDevTools();
  const mode = useMode();

  return useMemo(
    () =>
      pages(
        groups.map((g) => g.name),
        devTools,
        mode,
      ),
    [groups, devTools, mode],
  );
}

/** The settings, kept until the schema or dev tools change. */
function useSettingHits(): Hit[] {
  const schema = useConfig((s) => s.schema);

  const devTools = useDevTools();
  const mode = useMode();

  return useMemo(
    () => settings(schema, devTools, mode),
    [schema, devTools, mode],
  );
}

/** The actions, kept until what they say or can do changes. */
function useActionHits(): Hit[] {
  const run = useRoute((s) => s.run);
  const blocked = useSeeds((s) => s.blocked);
  const busy = useSeeds((s) => s.busy);
  const generating = useSeeds((s) => s.generating);
  const theme = useUi((s) => s.theme);
  const mapDev = useUi((s) => s.mapDev);

  const row = useRunRow(run);
  const devTools = useDevTools();

  const target = row?.run.target;

  const build = useBuild(target);
  const running = useTargetRunning(target);

  return useMemo(
    () =>
      actions({
        run: row,
        blocked,
        generating,
        busy,
        cantPlay: playBlocked(target, running),
        stale: stale(build),
        theme,
        generate: () => run && generateTyped(run, blocked),
        stop: () => void stopGenerate(),
        play: async () => {
          if (run) await launchRun(run);
          return undefined;
        },
        nextTheme,
        checkNow: async () =>
          CHECKED[await checkNow().catch(() => "failed" as const)],
        devTools,
        mapDev,
        toggleMapDev,
      }),
    [
      run,
      row,
      blocked,
      generating,
      busy,
      target,
      running,
      build,
      theme,
      devTools,
      mapDev,
    ],
  );
}

/** The checks of the run or agent's run open, kept until they change. */
function useCheckHits(): Hit[] {
  const seeded = useChecks((s) => s.id !== null);
  const rows = useChecks((s) => s.rows);

  const mode = useMode();

  const tracks = mode === "started" || mode === "boot";

  return useMemo(
    () => (seeded && tracks ? checks(rows) : []),
    [seeded, tracks, rows],
  );
}

const open = () => useShell.setPath("find", true);
const close = () => useShell.setPath("find", false);

/** The search over the whole app: pages, settings, actions and checks. Opens on ⌘K (Ctrl+K) or the top bar's button. */
export function Find() {
  const shown = useShell((s) => s.find);

  usePaletteKey(open);

  if (!shown) return null;

  return <FindDialog />;
}

function FindDialog() {
  const recent = useUi((s) => s.find.recent);

  const pageHits = usePageHits();
  const settingHits = useSettingHits();
  const actionHits = useActionHits();
  const checkHits = useCheckHits();

  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<PaletteGroup>();
  /** What a run that's still open says, by hit id. */
  const [said, setSaid] = useState<Record<string, string>>({});

  // Holds still, so a row that didn't change skips its redraw.
  const run = useCallback((h: Hit) => {
    if (h.muted) return;
    useUi.setPath("find.recent", (r) =>
      remember(
        r,
        h.found,
        RECENT,
        (a, b) => a.group === b.group && a.key === b.key,
      ),
    );
    const out = h.run();
    if (!out) return close();
    const say = (words: string) => setSaid((s) => ({ ...s, [h.id]: words }));
    say(h.pending ?? "…");
    void out.then((words) => (words ? say(words) : close()));
  }, []);

  // Each source is kept apart, so a change rebuilds only its own hits and
  // the rest keep theirs; the query and the scope draw this beside them.
  const hits = useMemo(
    () => [...pageHits, ...settingHits, ...actionHits, ...checkHits],
    [pageHits, settingHits, actionHits, checkHits],
  );

  // A scope with nothing typed lists its whole group.
  const found = query.trim()
    ? search(hits, query)
    : scope
      ? hits
      : recents(hits, recent);
  const items = found.map((h) => (said[h.id] ? { ...h, body: said[h.id] } : h));

  return (
    <Palette
      where="find"
      label="Search"
      placeholder="Find a page, setting, seed, check or action"
      hint="Type to find a page, setting, seed, check or action"
      query={query}
      onQuery={setQuery}
      scope={scope}
      onScope={setScope}
      groups={ALL_GROUPS}
      items={items}
      cap={PER_GROUP}
      runLabel="open"
      onRun={run}
      onClose={close}
      className="fixed inset-0 flex justify-center px-4 pt-[12vh]"
      panelClassName="h-fit w-full max-w-[600px]"
    />
  );
}
