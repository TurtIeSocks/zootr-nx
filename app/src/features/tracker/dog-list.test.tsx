import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { DogLine } from "@/bindings";
import { DogList } from "@/features/tracker/dog-list";
import { useItems } from "@/stores/items";

const dog = (name: string, found: string | null = null): DogLine => ({
  name,
  coat: "#102030",
  face: "#e0d0c0",
  soul: null,
  found,
});

const dogs = (...lines: DogLine[]) =>
  useItems.setState({
    dogs: Object.fromEntries(lines.map((d) => [d.name, d])),
  });

afterEach(() => {
  cleanup();
  useItems.setState({ dogs: {} });
});

test("a seed that lists no dogs draws nothing", () => {
  const { container } = render(<DogList />);
  expect(container.firstChild).toBeNull();
});

test("a dog's area shows only once it's found", () => {
  dogs(dog("Richard", "Lake Hylia"), dog("Mochi"));
  render(<DogList />);

  expect(screen.getByText("1/2")).toBeTruthy();
  const [richard, mochi] = screen.getAllByRole("listitem");
  expect(richard?.textContent).toBe("RichardLake Hylia");
  expect(within(richard as HTMLElement).getByLabelText("Found")).toBeTruthy();
  expect(mochi?.textContent).toBe("Mochi");
});

test("a dog's soul shows where they're shuffled", () => {
  dogs({ ...dog("Richard"), soul: true }, { ...dog("Mochi"), soul: false });
  render(<DogList />);

  const [richard, mochi] = screen.getAllByRole("listitem");
  expect(
    within(richard as HTMLElement).getByLabelText("Has its soul"),
  ).toBeTruthy();
  expect(
    within(mochi as HTMLElement).getByLabelText("Needs its soul"),
  ).toBeTruthy();
});
