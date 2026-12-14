import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Segmented } from "./segmented";

afterEach(cleanup);

const options = [
  { id: "a", label: "A" },
  { id: "b", label: "B" },
];

describe("Segmented full", () => {
  it("keeps full off the DOM and stretches the segments", () => {
    // React logs a non-boolean attribute when `full` falls through.
    const logged = vi.spyOn(console, "error").mockImplementation(() => {});
    render(
      <Segmented options={options} value="a" onValueChange={() => {}} full />,
    );
    expect(logged).not.toHaveBeenCalled();
    logged.mockRestore();
    const group = screen.getByRole("group");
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

describe("Segmented className", () => {
  it("reaches the group, alone and with full", () => {
    const { rerender } = render(
      <Segmented
        options={options}
        value="a"
        onValueChange={() => {}}
        className="self-start"
      />,
    );
    expect(screen.getByRole("group").className).toContain("self-start");
    rerender(
      <Segmented
        options={options}
        value="a"
        onValueChange={() => {}}
        className="self-start"
        full
      />,
    );
    const cls = screen.getByRole("group").className;
    expect(cls).toContain("self-start");
    expect(cls).toContain("w-full");
  });
});
