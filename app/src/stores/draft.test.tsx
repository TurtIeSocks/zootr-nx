import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { full } from "@/lib/config";
import { ScopeContext } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import {
  changeDraft,
  draftNow,
  forgetDraft,
  saveDraft,
  useDraft,
} from "@/stores/draft";

const api = vi.hoisted(() => ({
  setConfig: vi.fn(),
  runDraft: vi.fn(),
  runSaveDraft: vi.fn(),
}));

vi.mock("@/bindings", () => ({ commands: api }));

const ok = (data: unknown) => Promise.resolve({ status: "ok", data });

beforeEach(() => {
  vi.clearAllMocks();
  forgetDraft("ganon");
  api.setConfig.mockImplementation(() => ok([]));
  api.runSaveDraft.mockImplementation(() => ok(null));
  api.runDraft.mockImplementation(() =>
    ok({ settings: { a: true }, place: { h: "Bow" } }),
  );
  useConfig.setPath(
    "config",
    full({ settings: { g: true }, place: { x: "Hookshot" } }),
  );
});

const inRun = ({ children }: { children: ReactNode }) => (
  <ScopeContext.Provider value={{ Run: "ganon" }}>
    {children}
  </ScopeContext.Provider>
);

test("Global reads and writes the config's draft", async () => {
  const { result } = renderHook(() => useDraft((s) => s.config.settings));
  expect(result.current).toEqual({ g: true });
  await act(() => changeDraft({ b: true }, "Global"));
  expect(api.setConfig).toHaveBeenCalledOnce();
  expect(api.setConfig.mock.calls[0]?.[0].settings).toEqual({
    g: true,
    b: true,
  });
  expect(api.runSaveDraft).not.toHaveBeenCalled();
  expect(result.current).toEqual({ g: true, b: true });
});

test("a run reads its draft from the run commands", async () => {
  const { result } = renderHook(() => useDraft((s) => s.config.settings), {
    wrapper: inRun,
  });
  await waitFor(() => expect(result.current).toEqual({ a: true }));
  expect(api.runDraft).toHaveBeenCalledWith("ganon");
  expect(draftNow({ Run: "ganon" }).place).toEqual({ h: "Bow" });
  expect(draftNow().place).toEqual({ x: "Hookshot" });
});

test("a run writes its draft through the run commands, not the config", async () => {
  await saveDraft((c) => ({ place: { ...c.place, k: "Boots" } }), {
    Run: "ganon",
  });
  expect(api.runSaveDraft).toHaveBeenCalledOnce();
  const [id, draft] = api.runSaveDraft.mock.calls[0] ?? [];
  expect(id).toBe("ganon");
  expect(draft.place).toEqual({ h: "Bow", k: "Boots" });
  expect(draft.settings).toEqual({ a: true });
  expect(api.setConfig).not.toHaveBeenCalled();
  expect(useConfig.getState().config.place).toEqual({ x: "Hookshot" });
});

test("a settings patch in a run lands on the run's settings", async () => {
  await changeDraft({ b: true }, { Run: "ganon" });
  expect(api.runSaveDraft.mock.calls[0]?.[1].settings).toEqual({
    a: true,
    b: true,
  });
});

test("what a run's draft doesn't keep, a saved set, goes to the config", async () => {
  await saveDraft((c) => ({ plandos: { mine: { ...c.place } } }), {
    Run: "ganon",
  });
  expect(api.runSaveDraft).not.toHaveBeenCalled();
  expect(api.setConfig.mock.calls[0]?.[0].plandos).toEqual({
    mine: { h: "Bow" },
  });
});

test("Global doesn't redraw when a run's draft changes", async () => {
  let renders = 0;
  renderHook(() => {
    renders++;
    return useDraft((s) => s.config.settings);
  });
  const before = renders;
  await act(() => saveDraft({ settings: { z: true } }, { Run: "ganon" }));
  expect(renders).toBe(before);
});
