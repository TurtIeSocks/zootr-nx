import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ProgressRing, RunMark } from "@/components/run-mark";

afterEach(cleanup);

test("a started run with progress shows its ring, with the share found", () => {
  render(<RunMark state="started" progress={{ found: 214, total: 1709 }} />);
  const ring = screen.getByRole("img", { name: "214 of 1709 checks" });
  expect(ring.textContent).toBe("13");
});

test("Continue's ring adds a percent sign", () => {
  render(<ProgressRing found={1} total={2} size="lg" percent />);
  expect(screen.getByRole("img").textContent).toBe("50%");
});

test("a run with no seed or no progress has no ring", () => {
  render(
    <>
      <RunMark state="new" />
      <RunMark state="started" />
    </>,
  );
  expect(screen.queryByRole("img")).toBeNull();
});
