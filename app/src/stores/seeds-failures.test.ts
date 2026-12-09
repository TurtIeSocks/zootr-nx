import { expect, test, vi } from "vitest";
import { toasts } from "@/lib/toast";
import { generate, refresh, useSeeds } from "@/stores/seeds";

const answers = vi.hoisted(() => ({
  generate: "generator crashed",
  status: undefined as string | undefined,
}));

vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));
vi.mock("@/bindings", () => ({
  STEPS: [],
  commands: new Proxy(
    {},
    {
      get: (_, name) => async () => {
        if (name === "generate")
          return { status: "error", error: answers.generate };
        if (name === "status" && answers.status)
          return { status: "error", error: answers.status };
        if (name === "status")
          return { status: "ok", data: { game: false, targets: [] } };
        if (name === "history")
          return {
            status: "ok",
            data: { installed: null, entries: [], ap_refresh: false },
          };
        return { status: "ok", data: null };
      },
    },
  ),
}));

test("a failed generate toasts when its step list isn't on screen", async () => {
  await generate(null);
  expect(toasts().map((t) => [t.kind, t.text])).toEqual([
    ["error", "generator crashed"],
  ]);
  expect(useSeeds.getState().steps?.failure).toBe("generator crashed");
});

test("a failed generate stays on its step list when that's on screen", async () => {
  useSeeds.setPath("listed", [""]);
  await generate(null);
  expect(toasts()).toEqual([]);
  expect(useSeeds.getState().steps?.failure).toBe("generator crashed");
  useSeeds.setPath("listed", []);
});

test("a failed poll is a status, not a toast, and clears when one works", async () => {
  answers.status = "No dump";
  await refresh();
  expect(useSeeds.getState().pollError).toBe("No dump");
  expect(toasts()).toEqual([]);
  answers.status = undefined;
  await refresh();
  expect(useSeeds.getState().pollError).toBeUndefined();
});
