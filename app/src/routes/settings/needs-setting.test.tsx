import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { type FullConfig, full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { NeedsSetting } from "@/routes/settings/needs-setting";
import { useConfig } from "@/stores/config";
import { choice } from "@/test/settings-view";

const setConfig = vi.fn((_c: FullConfig) =>
  Promise.resolve({ status: "ok", data: [] }),
);

vi.mock("@/bindings", () => ({
  commands: { setConfig: (c: FullConfig) => setConfig(c) },
  events: {},
}));

afterEach(() => {
  cleanup();
  setConfig.mockClear();
});

test("a check a choice's pick deals names the pick and sets it", async () => {
  useConfig.setPath("schema", [
    choice("fake-choice", "Fake Choice", ["Off", "All"], "Off"),
  ]);
  useConfig.setPath("config", full({}));
  render(
    <RequestProvider>
      <NeedsSetting setting="fake-choice=all" />
    </RequestProvider>,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Turn on Fake Choice: All" }),
  );
  await waitFor(() =>
    expect(setConfig.mock.lastCall?.[0].settings["fake-choice"]).toBe("all"),
  );
});
