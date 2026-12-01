import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { NameField } from "@/components/name-field";

afterEach(cleanup);

const names = ["Hookshot", "Fairy Bow", "Kokiri Sword"];

const suggested = () =>
  within(screen.getByLabelText("Item suggestions"))
    .getAllByRole("button")
    .map((b) => b.textContent);

test("an empty field shows every name, the starred ones first", () => {
  render(
    <NameField
      label="Item"
      names={names}
      value=""
      onChange={() => {}}
      first={["Kokiri Sword"]}
    />,
  );
  fireEvent.focus(screen.getByLabelText("Item"));
  expect(suggested()).toEqual(["Kokiri Sword", "Hookshot", "Fairy Bow"]);
});

test("clicking the field after a pick opens its list again", () => {
  const onChange = vi.fn();
  render(<NameField label="Item" names={names} value="" onChange={onChange} />);
  const field = screen.getByLabelText("Item");
  fireEvent.focus(field);
  fireEvent.click(screen.getByText("Fairy Bow"));
  expect(onChange).toHaveBeenCalledWith("Fairy Bow");
  expect(screen.queryByLabelText("Item suggestions")).toBeNull();
  fireEvent.click(field);
  expect(suggested()).toEqual(names);
});

test("typing narrows the list to the names holding every word", () => {
  render(
    <NameField label="Item" names={names} value="bow" onChange={() => {}} />,
  );
  fireEvent.focus(screen.getByLabelText("Item"));
  expect(suggested()).toEqual(["Fairy Bow"]);
});

test("a name is found by what else it's known by", () => {
  render(
    <NameField
      label="Item"
      names={["Progressive Hookshot", "Fairy Bow"]}
      value="longshot"
      onChange={() => {}}
      also={(n) => (n === "Progressive Hookshot" ? ["Longshot"] : [])}
    />,
  );
  fireEvent.focus(screen.getByLabelText("Item"));
  expect(suggested()).toEqual(["Progressive Hookshot"]);
});
