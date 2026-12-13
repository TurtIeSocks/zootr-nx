import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { RoomStatus } from "@/routes/play/room-status";
import { useAp } from "@/stores/ap";
import { useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";
import { summary } from "@/test/fixtures";

/** How often the room line drew its action, which it does on each of its
 * own renders. */
const drawn = vi.hoisted(() => ({ buttons: 0 }));
vi.mock("@/components/ui/button", async (original) => {
  const real = await original<typeof import("@/components/ui/button")>();
  return {
    ...real,
    Button: (props: React.ComponentProps<typeof real.Button>) => {
      drawn.buttons++;
      return real.Button(props);
    },
  };
});

afterEach(cleanup);

test("a client line that says nothing of the room does not redraw its line", () => {
  useUi.setPath("ap.rooms", {});
  useLive.setPath("status", { state: "Attaching", reason: "" });
  useAp.setState({ status: "connected", lines: [], error: null });
  const entry = summary({ id: 3, seed: "1", ap_slot: "Fake" });
  render(<RoomStatus entry={entry} onSetUp={() => {}} />);
  const before = drawn.buttons;
  for (const text of ["sent a", "sent b", "received c", "sent d"]) {
    act(() =>
      useAp.setState((s) => ({
        lines: [...s.lines, { time: 1, text }],
      })),
    );
  }
  expect(drawn.buttons - before).toBe(0);
});
