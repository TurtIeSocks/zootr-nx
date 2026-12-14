import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Segmented } from "./segmented";

afterEach(cleanup);

const options = [
  { id: "a", label: "A" },
  { id: "b", label: "B" },
];

describe("Segmented full", () => {
  it("keeps full off the DOM and stretches the segments", () => {
    render(
      <Segmented options={options} value="a" onValueChange={() => {}} full />,
    );
    const group = screen.getByRole("group");
    expect(group.hasAttribute("full")).toBe(false);
    expect(group.className).toContain("w-full");
    for (const b of screen.getAllByRole("button")) {
      expect(b.className).toContain("flex-1");
    }
  });

  it("does not stretch without full", () => {
    render(<Segmented options={options} value="a" onValueChange={() => {}} />);
    expect(screen.getByRole("group").className).not.toContain("w-full");
    for (const b of screen.getAllByRole("button")) {
      expect(b.className).not.toContain("flex-1");
    }
  });
});
