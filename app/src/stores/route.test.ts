import { expect, test } from "vitest";
import { ROUTE, upgradeRoute, useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

test("moving the route saves it in the view, and the saved view moves it", () => {
  useRoute.setPath("run", "ganon");
  expect(useUi.getState().route).toEqual({ ...ROUTE, run: "ganon" });
  useUi.setState({ route: { ...ROUTE, tab: "Map", run: "link" } });
  expect(useRoute.getState()).toEqual({ ...ROUTE, tab: "Map", run: "link" });
  useRoute.setState(ROUTE);
  expect(useUi.getState().route).toEqual(ROUTE);
});

test("the old pair moves into the route with no run", () => {
  expect(
    upgradeRoute({ tab: "Map", section: "Shuffles", theme: "dark" }),
  ).toEqual({
    theme: "dark",
    route: { tab: "Map", section: "Shuffles", run: null, boot: null },
  });
  expect(upgradeRoute({}).route).toEqual(ROUTE);
});
