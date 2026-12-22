import { afterEach, expect, test, vi } from "vitest";
import { ROUTE, useRoute } from "@/stores/route";
import { onTracked, trackedSource } from "@/stores/tracked";

vi.mock("@/bindings", () => ({ commands: {} }));

afterEach(() => useRoute.setState(ROUTE));

test("the installed seed, a run's, or the bench while the Dev map shows", () => {
  expect(trackedSource()).toBe("Installed");
  useRoute.setState({ ...ROUTE, tab: "Map", run: "fake-run" });
  expect(trackedSource()).toEqual({ Run: "fake-run" });
  useRoute.setState({ ...ROUTE, tab: "DevMap", run: "fake-run" });
  expect(trackedSource()).toBe("Bench");
});

test("an agent's run is a source of its own, and entering it loads the views", () => {
  const load = vi.fn();
  useRoute.setState({ ...ROUTE, tab: "AgentRuns" });
  const stop = onTracked(load);
  useRoute.setState({ ...ROUTE, tab: "Checks", boot: "fake-boot" });
  expect(trackedSource()).toEqual({ Boot: "fake-boot" });
  expect(load).toHaveBeenCalledTimes(1);
  stop();
});

test("the views load again on the way into the Dev map and out of it", () => {
  const load = vi.fn();
  useRoute.setState({ ...ROUTE, tab: "Map", run: "fake-run" });
  const stop = onTracked(load);
  useRoute.setState({ tab: "Checks" });
  expect(load).not.toHaveBeenCalled();
  useRoute.setState({ tab: "DevMap" });
  expect(load).toHaveBeenCalledTimes(1);
  useRoute.setState({ tab: "Map" });
  expect(load).toHaveBeenCalledTimes(2);
  stop();
});
