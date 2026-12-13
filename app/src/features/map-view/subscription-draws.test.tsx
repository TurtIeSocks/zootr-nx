import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { useUi } from "@/stores/ui";

/** How often the settings' frame drew: a draw of MapSettings draws the
 * popover it returns. */
const frame = vi.hoisted(() => ({ draws: 0 }));
vi.mock("@/features/map-view/corner-popover", async (original) => {
  const real =
    await original<typeof import("@/features/map-view/corner-popover")>();
  return {
    ...real,
    CornerPopover: (props: Parameters<typeof real.CornerPopover>[0]) => {
      frame.draws++;
      return real.CornerPopover(props);
    },
  };
});

import { MapSettings } from "@/features/map-view/map-settings";

afterEach(cleanup);

test("a setting the panel shows changing draws the parts that show it, not the settings' frame", async () => {
  const panel = createPanel({});
  render(
    <PanelContext value={panel}>
      <MapSettings />
    </PanelContext>,
  );
  // The counter sees a draw at all.
  expect(frame.draws).toBeGreaterThan(0);
  const before = frame.draws;
  await act(async () => {
    useUi.setPath("mapPinSize", 1.5);
    useUi.setPath("mapReveal", "visited");
    useUi.setPath("mapFound", false);
    panel.setState({ lost: true });
  });
  expect(frame.draws - before).toBe(0);
});
