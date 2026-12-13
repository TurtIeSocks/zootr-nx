import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { expect, test } from "vitest";
import { full } from "@/lib/config";
import { ScopeContext } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { fullDraft, useRunDrafts } from "@/stores/draft";
import { useRuns } from "@/stores/runs";
import { measure, paneWords, useDrifting } from "@/stores/scope-drift";
import { runRow, summary, toggleDef } from "@/test/fixtures";

const schema = [toggleDef("x")];
const seed = summary({ settings: {}, colors: {}, place: {} });
const config = (c: Parameters<typeof full>[0]) => full(c);

test("a draft with no run, or a run with no seed, differs from nothing", () => {
  const draft = config({ settings: { x: true } });
  expect(measure(schema, draft, undefined).changes).toEqual([]);
  expect(measure(schema, draft, runRow({}, { state: "new" })).changes).toEqual(
    [],
  );
});

test("before its start a run counts its settings and every pane from its seed", () => {
  const view = measure(
    schema,
    config({ settings: { x: true }, place: { 1: "Item_A" } }),
    runRow({}, { state: "ready", seed }),
  );
  expect(view.changes).toHaveLength(1);
  expect(view.panes.map((p) => p.kind)).toEqual(["pin"]);
  expect(view.base).toBe(seed);
  expect(view.from).toBe("this seed");
});

test("a started run counts only its colors and music", () => {
  const view = measure(
    schema,
    config({
      settings: { x: true },
      place: { 1: "Item_A" },
      colors: { hair: { hex: "#112233" } },
    }),
    runRow({}, { state: "started", seed }),
  );
  expect(view.changes).toEqual([]);
  expect(view.panes.map((p) => p.kind)).toEqual(["palette"]);
});

test("the same draft and seed measure once", () => {
  const draft = config({ settings: { x: true } });
  const row = runRow({}, { state: "ready", seed });
  expect(measure(schema, draft, row)).toBe(measure(schema, draft, row));
});

test("two drafts measuring one seed each keep their own measure", () => {
  // A run's menu reads its draft while Home's Continue card reads the
  // global one: one slot per seed had them evict each other forever.
  const row = runRow({}, { state: "ready", seed });
  const mine = config({ settings: { x: true } });
  const global = config({});
  const first = measure(schema, mine, row);
  measure(schema, global, row);
  expect(measure(schema, mine, row)).toBe(first);
});

test("what changed in words: colors, music or both", () => {
  const palette = { kind: "palette", key: "hair" } as const;
  const pool = { kind: "pool", key: "area" } as const;
  expect(paneWords([palette])).toBe("Colors");
  expect(paneWords([pool])).toBe("Music");
  expect(paneWords([pool, palette])).toBe("Colors and Music");
});

test("a run's drift reader redraws when it starts and stops, not on each edit", () => {
  const two = [toggleDef("x"), toggleDef("y")];
  useConfig.setPath("schema", two);
  useRunDrafts.setPath("drafts.r1", fullDraft());
  const row = runRow({ id: "r1" }, { state: "ready", seed });
  useRuns.setState({ rows: [row], loaded: true });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <ScopeContext value={{ Run: "r1" }}>{children}</ScopeContext>
  );
  let draws = 0;
  const { result } = renderHook(
    () => {
      draws++;
      return useDrifting();
    },
    { wrapper },
  );
  expect(draws).toBeGreaterThan(0);
  expect(result.current).toBe(false);
  const edit = (settings: Record<string, boolean>) =>
    act(() => useRunDrafts.setPath("drafts.r1", fullDraft({ settings })));
  edit({ x: true });
  expect(result.current).toBe(true);
  const before = draws;
  edit({ x: true, y: true });
  edit({ y: true });
  expect(draws - before).toBe(0);
  edit({});
  expect(result.current).toBe(false);
});
