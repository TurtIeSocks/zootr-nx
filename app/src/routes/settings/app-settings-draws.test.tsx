import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { full } from "@/lib/config";
import { AppSettings } from "@/routes/settings/app-settings";
import { useConfig } from "@/stores/config";

/** How often the page's header drew: it draws with the page's own
 * component, which a change to the game dump's path must leave alone. */
const drawn = vi.hoisted(() => ({ headers: 0 }));
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    PageHeader: (props: React.ComponentProps<typeof real.PageHeader>) => {
      drawn.headers++;
      return real.PageHeader(props);
    },
  };
});

afterEach(() => {
  cleanup();
  drawn.headers = 0;
});

test("saving the game dump's path draws the field again, not the page's header", () => {
  useConfig.setPath("config", full({ game: "/oot.nup" }));
  render(<AppSettings />);
  const before = drawn.headers;
  act(() => useConfig.setPath("config.game", "/other.nup"));
  expect(drawn.headers).toBe(before);
});
