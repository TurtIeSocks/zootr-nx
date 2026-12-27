import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useShell } from "@/stores/shell";
import { card, mock, panel, unfolded } from "@/test/room-card";

const scroll = vi.fn(function (this: Element) {
  return this.textContent;
});

beforeEach(() => {
  unfolded();
  mock();
  Element.prototype.scrollIntoView = scroll;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  scroll.mockClear();
  useShell.setPath("pages", undefined);
});

test("the card brings the link just added into view, once", async () => {
  useShell.setPath("pages.linked", "3:a:walk");
  card(panel(911));
  await waitFor(() => expect(scroll).toHaveBeenCalledTimes(1));
  expect(scroll.mock.results[0]?.value).toContain("to 3 Fake Stair");
  expect(useShell.getState().pages?.linked).toBeUndefined();
});

test("a card opened for anything else stays where it is", async () => {
  card(panel(912));
  await screen.findByText(/to 3 Fake Stair/);
  expect(scroll).not.toHaveBeenCalled();
});
