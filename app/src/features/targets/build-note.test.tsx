import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Build } from "@/bindings";
import { BuildNote } from "@/features/targets/build-note";
import { useSeeds } from "@/stores/seeds";

/** A rebuild that doesn't finish until the test says. */
const held = vi.hoisted(() => ({ release: () => {} }));
vi.mock("@/stores/seeds", async (original) => {
  const real = await original<typeof import("@/stores/seeds")>();
  return {
    ...real,
    rebuild: () =>
      new Promise<boolean>((done) => {
        held.release = () => done(true);
      }),
  };
});
vi.mock("@/features/generate", () => ({ GenerateSteps: () => null }));

afterEach(cleanup);

const stale: Build = {
  status: { kind: "stale" },
  text: "FakeTarget needs a rebuild",
  command: true,
};

const status = (targets: { build: Build | null }[]) =>
  useSeeds.setPath("status", {
    game: true,
    targets: targets.map((t) => ({
      name: "FakeTarget",
      app: true,
      mod_dir: true,
      running: false,
      ...t,
    })),
  });

test("the build going away and back during a rebuild keeps Rebuild busy", async () => {
  status([{ build: stale }]);
  render(<BuildNote name="FakeTarget" />);
  const rebuild = () =>
    screen.getByRole("button", { name: "Rebuild" }) as HTMLButtonElement;
  expect(rebuild().disabled).toBe(false);
  await act(async () => {
    fireEvent.click(rebuild());
  });
  expect(rebuild().disabled).toBe(true);
  await act(async () => status([]));
  expect(screen.queryByRole("button", { name: "Rebuild" })).toBeNull();
  await act(async () => status([{ build: stale }]));
  expect(rebuild().disabled).toBe(true);
  await act(async () => held.release());
});
