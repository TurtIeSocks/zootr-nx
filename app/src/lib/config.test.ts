import { expect, test } from "vitest";
import {
  alreadyRunning,
  blocked,
  DUMP_GONE,
  full,
  NEED_DUMP,
  NEED_TARGET,
  playBlocked,
} from "@/lib/config";

test("installing waits for a dump, a target and a closed game", () => {
  const config = full({ targets: [{ name: "PC", app: "/a", mod_dir: "/m" }] });
  const target = { name: "PC", app: true, mod_dir: true, running: false };
  const status = { game: true, targets: [target] };
  expect(blocked(status, config)).toBe("");
  expect(blocked({ ...status, game: false }, config)).toBe(NEED_DUMP);
  expect(
    blocked({ ...status, game: false }, { ...config, game: "/gone.nup" }),
  ).toBe(DUMP_GONE);
  expect(blocked(status, full({}))).toBe(NEED_TARGET);
  expect(
    blocked({ ...status, targets: [{ ...target, running: true }] }, config),
  ).toBe("Close the game first");
});

test("play waits for a target that isn't running", () => {
  expect(playBlocked(undefined, false)).toBe(NEED_TARGET);
  expect(playBlocked("PC", true)).toBe(alreadyRunning("PC"));
  expect(alreadyRunning("PC")).toBe("PC is already running");
  expect(playBlocked("PC", false)).toBe("");
});
