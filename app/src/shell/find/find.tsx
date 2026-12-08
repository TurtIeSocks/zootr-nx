import { useCallback, useMemo, useState } from "react";
import { commands } from "@/bindings";
import { Palette, type PaletteGroup } from "@/components/palette/palette";
import { usePaletteKey } from "@/components/palette/use-palette-key";
import { message } from "@/lib/api";
import { playBlocked } from "@/lib/config";
import { toggleMapDev } from "@/map/dev-mode";
import { generateTyped } from "@/play/generate";
import {
  actions,
  checks,
  GROUPS,
  type Hit,
  pages,
  recents,
  search,
  seeds,
  settings,
} from "@/shell/find/sources";
import { useMode } from "@/shell/hooks";
import { useChecks } from "@/stores/checks";
import { useConfig, useDevTools } from "@/stores/config";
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

/** Starts the picked target's game, saying why it failed. */
async function playTarget(name: string | undefined) {
  if (!name) return;
  const result = await commands.play(name);
  return result.status === "error" ? message(result.error) : undefined;
}

/** The pages, kept until the groups, dev tools or an install change. */
function usePageHits(): Hit[] {
  const [groups] = useConfig.usePath("groups");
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
  const [schema] = useConfig.usePath("schema");
  const devTools = useDevTools();
  const mode = useMode();
  return useMemo(
    () => settings(schema, devTools, mode),
    [schema, devTools, mode],
  );
}

/** The actions, kept until what they say or can do changes. */
function useActionHits(): Hit[] {
  const [targets] = useConfig.usePath("config.targets");
  const [choice] = useConfig.usePath("config.picked");
  const devTools = useDevTools();
  const [blocked] = useSeeds.usePath("blocked");
  const [unbuildable] = useSeeds.usePath("unbuildable");
  const [busy] = useSeeds.usePath("busy");
  const [generating] = useSeeds.usePath("generating");
  const [theme] = useUi.usePath("theme");
  const [mapDev] = useUi.usePath("mapDev");
  const picked = choice ?? targets[0]?.name;
  const build = useBuild(picked);
  const running = useTargetRunning(picked);
  return useMemo(
    () =>
      actions({
        blocked,
        unbuildable,
        generating,
        busy,
        picked,
        cantPlay: playBlocked(picked, running),
        stale: stale(build),
        theme,
        generate: (install) =>
          generateTyped(install, install ? blocked : unbuildable),
        stop: () => void stopGenerate(),
        play: () => playTarget(picked),
        nextTheme,
        checkNow: async () =>
          CHECKED[await checkNow().catch(() => "failed" as const)],
        devTools,
        mapDev,
        toggleMapDev,
      }),
    [
      blocked,
      unbuildable,
      generating,
      busy,
      picked,
      running,
      build,
      theme,
      devTools,
      mapDev,
    ],
  );
}

/** The seeds in history, kept until it changes. */
function useSeedHits(): Hit[] {
  const [entries] = useSeeds.usePath("history.entries");
  const mode = useMode();
  // History is a folder of a run's Play page.
  return useMemo(
    () => (mode === "outside" ? [] : seeds(entries)),
    [entries, mode],
  );
}

/** The installed seed's checks, kept until they change. */
function useCheckHits(): Hit[] {
  const installed = useSeeds((s) => !!s.history.installed);
  const started = useMode() === "started";
  const [rows] = useChecks.usePath("rows");
  return useMemo(
    () => (installed && started ? checks(rows) : []),
    [installed, started, rows],
  );
}

/** Every hit, each source read and kept apart, so a change rebuilds only
 * its own source's hits and the rest keep theirs. */
function useHits(): Hit[] {
  const pageHits = usePageHits();
  const settingHits = useSettingHits();
  const actionHits = useActionHits();
  const seedHits = useSeedHits();
  const checkHits = useCheckHits();
  return useMemo(
    () => [
      ...pageHits,
      ...settingHits,
      ...actionHits,
      ...seedHits,
      ...checkHits,
    ],
    [pageHits, settingHits, actionHits, seedHits, checkHits],
  );
}

const open = () => useShell.setPath("find", true);
const close = () => useShell.setPath("find", false);

/** The search over the whole app: pages, settings, actions, seeds and
 * checks. Opens on ⌘K (Ctrl+K) or the top bar's button. */
export function Find() {
  const [shown] = useShell.usePath("find");
  usePaletteKey(open);
  if (!shown) return null;
  return <FindDialog />;
}

function FindDialog() {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<PaletteGroup>();
  /** What a run that's still open says, by hit id. */
  const [said, setSaid] = useState<Record<string, string>>({});
  const hits = useHits();
  const [recent] = useUi.usePath("find.recent");
  // A scope with nothing typed lists its whole group.
  const found = query.trim()
    ? search(hits, query)
    : scope
      ? hits
      : recents(hits, recent);
  const items = found.map((h) => (said[h.id] ? { ...h, body: said[h.id] } : h));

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

  return (
    <Palette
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
