import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { NameDialog } from "@/features/generate/name-dialog";
import { useShell } from "@/stores/shell";

beforeEach(() => useShell.setState({}, true));
afterEach(cleanup);

const dialog = (open: boolean, label = { name: "Seed A", note: "first" }) => (
  <NameDialog
    open={open}
    onClose={() => {}}
    heading="Name it"
    description="d"
    formKey={1}
    label={label}
    onSave={async () => {}}
  />
);

const name = () =>
  screen.getByRole("textbox", { name: "Name" }) as HTMLInputElement;
const note = () =>
  screen.getByRole("textbox", { name: "Description" }) as HTMLInputElement;

test("the form starts from the label, and a reopen starts from it again", () => {
  const view = render(dialog(true));
  expect(name().value).toBe("Seed A");
  expect(note().value).toBe("first");
  fireEvent.change(name(), { target: { value: "Draft" } });
  expect(name().value).toBe("Draft");
  view.rerender(dialog(false));
  view.rerender(dialog(true));
  expect(name().value).toBe("Seed A");
  expect(note().value).toBe("first");
});

test("a label that changes while the form is open leaves what's typed", () => {
  const view = render(dialog(true));
  fireEvent.change(name(), { target: { value: "Draft" } });
  view.rerender(dialog(true, { name: "Seed B", note: "second" }));
  expect(name().value).toBe("Draft");
});
