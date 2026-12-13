import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { FirstRunBanner } from "@/features/onboarding/first-run-banner";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSetup } from "@/stores/setup";
import { runRow } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  useRoute.setState(ROUTE);
  useRuns.setState({ rows: [] });
  useSetup.setState({ firstRun: null });
});

const WORDS =
  "Choose your settings, then go to Play and Generate. Every setting starts from the Global defaults.";

function show(id: string, state: "new" | "ready") {
  useRuns.setState({ rows: [runRow({ id }, { state })] });
  useSetup.setState({ firstRun: "first" });
  useRoute.setState({ tab: "Settings", section: "General", run: id });
  render(<FirstRunBanner />);
}

test("the first run's pages carry the banner until it has a seed", () => {
  show("first", "new");
  expect(screen.getByText(WORDS)).toBeTruthy();
  act(() =>
    useRuns.setState({ rows: [runRow({ id: "first" }, { state: "ready" })] }),
  );
  expect(screen.queryByText(WORDS)).toBeNull();
});

test("no other run's pages, and no page outside a run, carry it", () => {
  show("other", "new");
  expect(screen.queryByText(WORDS)).toBeNull();
  act(() => useRoute.setState({ run: null }));
  expect(screen.queryByText(WORDS)).toBeNull();
});
