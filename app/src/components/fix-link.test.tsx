import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { FixLink } from "@/components/fix-link";
import { NEED_TARGET } from "@/lib/config";
import { useRoute } from "@/stores/route";

afterEach(cleanup);

test("a reason a page fixes links there, and any other is plain text", () => {
  useRoute.setPath("tab", "Play");
  render(<FixLink why={NEED_TARGET} />);
  fireEvent.click(screen.getByRole("button", { name: NEED_TARGET }));
  expect(useRoute.getState().tab).toBe("Settings");
  expect(useRoute.getState().section).toBe("targets");
  cleanup();
  render(<FixLink why="Close the game first" />);
  expect(screen.queryByRole("button")).toBeNull();
  expect(screen.getByText("Close the game first")).toBeTruthy();
});
